//! Reading, saving, resetting, importing and exporting the settings, and
//! putting them into effect.
use super::*;

/// What was changed in Settings, by its names. It is so from this moment, in the
/// order it was asked for, and is written in a moment by another thread.
pub(crate) fn change_settings(patch: serde_json::Value) -> Result<(), String> {
    let before = config::snapshot();
    config::patch_soon(patch)?;
    let now = config::snapshot();
    if before.capture_visible != now.capture_visible {
        apply_capture_policy(now.capture_visible);
    }
    let clip = |c: &Config| {
        (
            c.clipboard_persist,
            c.clipboard_retention_days,
            c.clipboard_history_limit,
            c.clipboard_sensitive_guard,
        )
    };
    if clip(&before) != clip(&now) {
        // It rewrites a file. The last one to do it finds the last settings.
        std::thread::spawn(|| clip_apply_config(&config::snapshot()));
    }
    Ok(())
}
pub(crate) fn acknowledge_config_recovery() -> Result<(), String> {
    if config::recovery_status().blocked {
        return Err("BOOKI_RECOVERY_REQUIRED".into());
    }
    config::acknowledge_recovery();
    Ok(())
}
pub(crate) fn start_fresh_config() -> Result<Config, String> {
    if !config::recovery_status().blocked {
        return Err("BOOKI_RECOVERY_NOT_REQUIRED".into());
    }
    apply_config_snapshot(Config::default())
}

/// Reset appearance/behavior to defaults, keeping the user's pinned items.
pub(crate) fn reset_config() -> Result<Config, String> {
    *BEFORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(config::snapshot());
    let c = config::update(|current| {
        *current = Config {
            pinned: std::mem::take(&mut current.pinned),
            // Start with Windows mirrors the Run key, which a reset leaves alone.
            autostart: current.autostart,
            always_on_top: true,
            // Already current: a reset must not re-run the migrations on the
            // next launch and undo the choices made after it.
            settings_rev: config::SETTINGS_REV,
            ..Default::default()
        };
        Ok(())
    })?;
    // The assistant's key is not in the settings, and goes with them.
    assistant::forget();
    apply_capture_policy(c.capture_visible);
    Ok(c)
}

/// How it all was before the last reset, until Booki ends.
static BEFORE: std::sync::Mutex<Option<std::sync::Arc<Config>>> = std::sync::Mutex::new(None);

/// Put it back, with what is on the dock now. The assistant has to be
/// connected again: its key is gone.
pub(crate) fn undo_reset() -> Result<(), String> {
    let before = BEFORE.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some(before) = before else {
        return Ok(());
    };
    let now = config::update(|current| {
        *current = Config {
            pinned: std::mem::take(&mut current.pinned),
            autostart: current.autostart,
            ..Config::clone(&before)
        };
        Ok(())
    })?;
    apply_capture_policy(now.capture_visible);
    Ok(())
}

/// The folders everybody has, wherever they are on each PC.
type Finds = fn() -> Option<std::path::PathBuf>;
const FOLDERS: [(&str, Finds); 6] = [
    ("desktop", dirs::desktop_dir),
    ("documents", dirs::document_dir),
    ("downloads", dirs::download_dir),
    ("music", dirs::audio_dir),
    ("pictures", dirs::picture_dir),
    ("videos", dirs::video_dir),
];

/// A file with what the person chose, to have it on another PC.
pub(crate) fn carry_out(
    path: &std::path::Path,
    parts: carry::Parts,
    word: &str,
) -> Result<(), String> {
    let plain = |path: &str| {
        path.replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    let known = |path: &str| {
        let same = |find: &Finds| {
            find().is_some_and(|there| plain(&there.to_string_lossy()) == plain(path))
        };
        let found = FOLDERS.iter().find(|(_, find)| same(find));
        found.map(|(name, _)| *name)
    };
    let target = |path: &str| programs::launched(path)[0].clone();
    let memory = assistant::memory::read();
    let body = carry::pack(
        &config::snapshot(),
        &memory,
        parts,
        !word.is_empty(),
        &target,
        &known,
    );
    let file = carry::write(&body, word, win::chance()?)?;
    snapshot::write_bytes(path, &file)
}

/// What a file has: some of it, as it would be with the programs of this PC,
/// or a whole copy.
pub(crate) enum Arrived {
    Some(Box<carry::Came>),
    Whole(Box<Config>),
}
pub(crate) async fn carry_read(path: String, word: String) -> Result<Arrived, carry::Why> {
    let shelf = app_shelf::app_shelf(None).await.unwrap_or_default();
    let read = util::blocking(move || {
        let bytes = config_document::read_bytes(std::path::Path::new(&path));
        let bytes = bytes.map_err(|_| carry::Why::NotOurs)?;
        let mut body = match keeper::open(&bytes) {
            Some(body) => body,
            None => carry::read(&bytes, &word)?,
        };
        if body["copy"].is_object() {
            let whole = config_document::take(body["copy"].take());
            let whole = whole.map_err(|_| carry::Why::NotOurs)?;
            return Ok(Arrived::Whole(Box::new(whole)));
        }
        let here: Vec<carry::Here> = shelf
            .apps
            .into_iter()
            .map(|app| carry::Here {
                file: programs::file_name(&programs::launched(&app.path)[0]).to_string(),
                name: app.name,
                path: app.path,
            })
            .collect();
        let folder = |name: &str| {
            let (_, find) = FOLDERS.iter().find(|(known, _)| *known == name)?;
            Some(find()?.to_string_lossy().into_owned())
        };
        let came = carry::unpack(&body, &here, &folder);
        Ok(Arrived::Some(Box::new(came)))
    });
    read.await.unwrap_or(Err(carry::Why::NotOurs))
}

/// What was taken of it, put on. What is of this PC stays as it is.
pub(crate) fn carry_in(came: &carry::Came, parts: carry::Parts) -> Result<(), String> {
    let next = carry::wear(&config::load(), came, parts)?;
    apply_config_snapshot(next)?;
    if let Some(memory) = came.memory.as_ref().filter(|_| parts.memory) {
        assistant::memory::take(memory, &came.missing);
    }
    Ok(())
}

pub(crate) fn read_import(path: &str) -> Result<Config, String> {
    config_document::read(std::path::Path::new(path))
}
pub(crate) async fn preview_config_import(path: String) -> Result<Config, String> {
    util::blocking(move || read_import(&path)).await?
}

/// Apply only the snapshot the user reviewed; files may change while a dialog is open.
pub(crate) async fn import_config(
    path: String,
    expected: Option<Config>,
) -> Result<Config, String> {
    util::blocking(move || import_now(&path, expected.as_ref())).await?
}

fn import_now(path: &str, expected: Option<&Config>) -> Result<Config, String> {
    put_on(read_reviewed_import(path, expected)?)
}

/// Settings that were seen take the place of these.
pub(crate) fn put_on(mut cfg: Config) -> Result<Config, String> {
    cfg.monitor = -1;
    cfg.monitor_name.clear();
    // Automatic profile rules belong to this PC, as with profile_apply; an
    // old backup must not silently replace or disable them.
    let live = config::load();
    cfg.profile_rules = live.profile_rules;
    cfg.app_notices = live.app_notices;
    // One that somebody else wrote could open programs here.
    cfg.rules = live.rules;
    cfg.last_profile = live.last_profile;
    cfg.backup_folder = live.backup_folder;
    apply_config_snapshot(cfg)
}

pub(crate) fn read_reviewed_import(
    path: &str,
    expected: Option<&Config>,
) -> Result<Config, String> {
    let cfg = read_import(path)?;
    if expected.is_some_and(|snapshot| {
        serde_json::to_value(snapshot).ok() != serde_json::to_value(&cfg).ok()
    }) {
        return Err("BOOKI_IMPORT_CHANGED".into());
    }
    Ok(cfg)
}

/// What someone agreed to on this PC is not for a file to say: a profile or
/// a backup, maybe from another person, neither gives nor takes it back.
fn keep_consents(cfg: &mut Config, live: &Config) {
    cfg.assistant_global = live.assistant_global;
    cfg.assistant_ai = live.assistant_ai;
    cfg.assistant_weekly = live.assistant_weekly;
    cfg.assistant_model.clone_from(&live.assistant_model);
    cfg.plugin_terms = live.plugin_terms;
    cfg.ai_help.clone_from(&live.ai_help);
}

pub(crate) fn apply_config_snapshot(cfg: Config) -> Result<Config, String> {
    // Profiles and backups from older builds use the current schema too.
    let mut cfg = cfg;
    config::migrate(&mut cfg);
    // Apply general preferences as well as the visual layout. A failed OS
    // operation leaves the previous persisted profile active. (The save keeps
    // config.bak.json; update-backups/ is only written before an update, so
    // frequent automatic profile switches never push those out.)
    let previous = config::load();
    keep_consents(&mut cfg, &previous);
    let previous_autostart = get_autostart();
    // Only a profile that changes the choice touches the registry. Applying
    // one that agrees with the current config must not re-enable an entry
    // the user turned off in Task Manager (automatic profiles apply often).
    let touch_autostart = cfg.autostart != previous.autostart;
    let autostart_result = if touch_autostart {
        apply_autostart(cfg.autostart)
    } else {
        Ok(())
    };
    autostart_result?;
    if let Err(error) = config::save_replacement(&cfg) {
        if touch_autostart {
            let _ = apply_autostart(previous_autostart);
        }
        return Err(error);
    }
    clip_apply_config(&cfg);
    apply_capture_policy(cfg.capture_visible);
    crate::bar::look_again();
    Ok(config::load())
}
pub(crate) fn apply_autostart(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let result = win::set_autostart(enabled, &exe.to_string_lossy());
    if let Err(e) = &result {
        log::error!("set_autostart({enabled}) failed: {e}");
    }
    result
}
pub(crate) fn get_autostart() -> bool {
    win::get_autostart()
}

/// Open Booki's data folder (config, backups, logs, crash.log) in the file
/// manager — a one-click way to grab diagnostics when something goes wrong.
pub(crate) async fn open_data_dir() -> Result<(), String> {
    util::blocking(|| {
        let dir = config::config_dir();
        let _ = std::fs::create_dir_all(&dir);
        apps::launch(&dir.to_string_lossy(), &[])
    })
    .await?
}

/// Export an allowlist, never the user's config, paths, logs or widget contents.
pub(crate) async fn export_diagnostics(path: String) -> Result<(), String> {
    let cfg = config::load();
    let displays: Vec<_> = displays()
        .iter()
        .map(|monitor| {
            serde_json::json!({
                "width": monitor.size().width, "height": monitor.size().height,
                "x": monitor.position().x, "y": monitor.position().y,
                "scale": monitor.scale_factor()
            })
        })
        .collect();
    let payload = serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"), "os": std::env::consts::OS,
        "architecture": std::env::consts::ARCH, "displays": displays,
        "configRevision": cfg.revision, "clipboardStorageFailed": CLIP_STORAGE_FAILED.load(Ordering::Relaxed),
        "dock": { "edge": cfg.edge, "autoHideMode": cfg.auto_hide_mode,
            "hideInFullscreen": cfg.hide_in_fullscreen, "notchTrigger": cfg.notch_trigger,
            "iconSize": cfg.icon_size, "overflowMode": cfg.overflow_mode,
            "surfaceStyle": cfg.surface_style, "glassEffect": cfg.glass_effect, "reduceTransparency": cfg.reduce_transparency,
            "pinCount": cfg.pinned.len() }
    });
    let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
    util::blocking(move || snapshot::write_bytes(std::path::Path::new(&path), &bytes)).await?
}

#[cfg(test)]
mod import_tests {
    use super::*;
    #[test]
    fn reviewed_import_rejects_changed_invalid_and_oversized_files() {
        let root = std::env::temp_dir().join(format!("booki-import-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("config.json");
        let name = path.to_string_lossy().to_string();
        let mut source = Config::default();
        fs::write(&path, serde_json::to_vec(&source).unwrap()).unwrap();
        let reviewed = read_import(&name).unwrap();
        assert!(read_reviewed_import(&name, Some(&reviewed)).is_ok());
        source.theme = "light".into();
        if source.theme == reviewed.theme {
            source.theme = "dark".into();
        }
        fs::write(&path, serde_json::to_vec(&source).unwrap()).unwrap();
        assert!(
            matches!(read_reviewed_import(&name, Some(&reviewed)), Err(error) if error == "BOOKI_IMPORT_CHANGED")
        );
        fs::write(&path, "{}").unwrap();
        assert!(matches!(read_import(&name), Err(error) if error == "BOOKI_IMPORT_INVALID"));
        fs::File::create(&path)
            .unwrap()
            .set_len(16 * 1024 * 1024 + 1)
            .unwrap();
        assert!(matches!(read_import(&name), Err(error) if error == "BOOKI_IMPORT_TOO_LARGE"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_file_from_elsewhere_gives_no_consent() {
        let mut file = Config {
            assistant_global: true,
            assistant_weekly: true,
            assistant_model: "deepseek-v4-pro".into(),
            plugin_terms: 9,
            icon_size: 64,
            ..Default::default()
        };
        keep_consents(&mut file, &Config::default());
        assert!(
            !file.assistant_weekly && !file.assistant_global && file.assistant_model.is_empty()
        );
        assert_eq!((file.plugin_terms, file.icon_size), (0, 64));
    }
}
