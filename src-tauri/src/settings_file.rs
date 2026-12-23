//! Reading, saving, resetting, importing and exporting the settings, and
//! putting them into effect.
use super::*;

// Async: answered from a worker, so Settings still opens while the UI
// thread is busy with something else.
#[tauri::command]
pub(crate) async fn get_config() -> Result<Config, String> {
    // Never a default stand-in: Settings would save it over the real file.
    util::blocking(config::load).await
}

// Async so the fsync'd write never stalls the dock's UI thread (Settings
// saves on every slider step).
#[tauri::command]
pub(crate) async fn save_config(
    app: AppHandle,
    config: Option<Config>,
    patch: Option<serde_json::Value>,
    base: Option<serde_json::Value>,
    expected_revision: Option<u64>,
) -> Result<Config, String> {
    // What the dock holds or may suggest is changing.
    let rethink = patch.as_ref().is_some_and(|patch| {
        ["pinned", "suggestNext", "usageRecommendationsEnabled"]
            .iter()
            .any(|key| patch.get(key).is_some())
    });
    let (before, config) = util::blocking(move || {
        let before = config::load();
        let after = if let Some(patch) = patch {
            config::patch_checked(patch, base.as_ref(), expected_revision)
        } else if let Some(config) = config {
            config::save(&config).map(|_| config::load())
        } else {
            Err("missing config or patch".into())
        };
        after.map(|after| (before, after))
    })
    .await??;
    if rethink {
        crate::foresight::front(None);
    }
    // Settings saves on every toggle and slider step. Touch the windows and the
    // clipboard file only when a setting they depend on changed: each of these
    // runs on the UI thread or rewrites a file, and doing all of them on every
    // save made Settings and the dock stall.
    let clip = |c: &Config| {
        (
            c.clipboard_persist,
            c.clipboard_retention_days,
            c.clipboard_history_limit,
            c.clipboard_sensitive_guard,
        )
    };
    if clip(&before) != clip(&config) {
        clip_apply_config(&config);
    }
    if before.always_on_top != config.always_on_top {
        apply_always_on_top(&app);
    }
    if before.capture_visible != config.capture_visible {
        apply_capture_policy(&app, config.capture_visible);
    }
    let place = |c: &Config| {
        (
            c.edge.clone(),
            c.monitor,
            c.monitor_name.clone(),
            c.edge_gap,
            c.taskbar_follow,
            c.notch_position.clone(),
            c.notch_mode.clone(),
            c.legacy.notch_edge.clone(),
            c.legacy.notch_style.clone(),
        )
    };
    if place(&before) != place(&config) {
        // Keep notch window geometry + visibility in sync with settings.
        if let Some(notch) = app.get_webview_window("notch") {
            let _ = position_notch(&notch, &config.edge);
            let dock_visible = app
                .get_webview_window("dock")
                .map(|d| d.is_visible().unwrap_or(true))
                .unwrap_or(true);
            if dock_visible {
                // Dock is out → the notch is off duty.
                let _ = notch.hide();
            }
        }
    }
    Ok(config)
}

#[tauri::command]
pub(crate) fn config_recovery_status() -> recovery::RecoveryReport {
    config::recovery_status()
}

#[tauri::command]
pub(crate) fn acknowledge_config_recovery() -> Result<(), String> {
    if config::recovery_status().blocked {
        return Err("BOOKI_RECOVERY_REQUIRED".into());
    }
    config::acknowledge_recovery();
    Ok(())
}

#[tauri::command]
pub(crate) fn start_fresh_config(app: AppHandle) -> Result<Config, String> {
    if !config::recovery_status().blocked {
        return Err("BOOKI_RECOVERY_NOT_REQUIRED".into());
    }
    apply_config_snapshot(&app, Config::default())
}

/// Reset appearance/behavior to defaults, keeping the user's pinned items.
#[tauri::command]
pub(crate) fn reset_config(app: AppHandle) -> Result<Config, String> {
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
    apply_always_on_top(&app);
    apply_capture_policy(&app, c.capture_visible);
    Ok(c)
}

/// Export the current config to a JSON file the user picked.
#[tauri::command]
pub(crate) async fn export_config(path: String) -> Result<(), String> {
    util::blocking(move || {
        let cfg = config::load();
        let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
        snapshot::write(std::path::Path::new(&path), &text)
    })
    .await?
}

pub(crate) fn read_import(path: &str) -> Result<Config, String> {
    config_document::read(std::path::Path::new(path))
}

#[tauri::command]
pub(crate) async fn preview_config_import(path: String) -> Result<Config, String> {
    util::blocking(move || read_import(&path)).await?
}

/// Apply only the snapshot the user reviewed; files may change while a dialog is open.
#[tauri::command]
pub(crate) async fn import_config(
    app: AppHandle,
    path: String,
    expected: Option<Config>,
) -> Result<Config, String> {
    util::blocking(move || import_now(&app, &path, expected.as_ref())).await?
}

fn import_now(app: &AppHandle, path: &str, expected: Option<&Config>) -> Result<Config, String> {
    let mut cfg = read_reviewed_import(path, expected)?;
    cfg.monitor = -1;
    cfg.monitor_name.clear();
    // Automatic profile rules belong to this PC, as with profile_apply; an
    // old backup must not silently replace or disable them.
    let live = config::load();
    cfg.profile_rules = live.profile_rules;
    cfg.app_notices = live.app_notices;
    cfg.last_profile = live.last_profile;
    cfg.backup_folder = live.backup_folder;
    apply_config_snapshot(app, cfg)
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
    cfg.assistant_model.clone_from(&live.assistant_model);
    cfg.plugin_terms = live.plugin_terms;
}

pub(crate) fn apply_config_snapshot(app: &AppHandle, cfg: Config) -> Result<Config, String> {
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
    apply_always_on_top(app);
    apply_capture_policy(app, cfg.capture_visible);
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = position_dock(&dock, &cfg.edge);
    }
    if let Some(notch) = app.get_webview_window("notch") {
        let _ = position_notch(&notch, &cfg.edge);
    }
    let _ = app.emit("booki://config-changed", ());
    // Same as import: always hand Settings a load()-migrated snapshot, so the
    // cache save() just populated has to be dropped first (see import_config).
    config::invalidate_cache();
    Ok(config::load())
}

#[tauri::command]
pub(crate) async fn set_autostart(enabled: bool) -> Result<(), String> {
    util::blocking(move || apply_autostart(enabled)).await?
}

pub(crate) fn apply_autostart(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let result = win::set_autostart(enabled, &exe.to_string_lossy());
    if let Err(e) = &result {
        log::error!("set_autostart({enabled}) failed: {e}");
    }
    result
}

#[tauri::command]
pub(crate) fn get_autostart() -> bool {
    win::get_autostart()
}

/// Open Booki's data folder (config, backups, logs, crash.log) in the file
/// manager — a one-click way to grab diagnostics when something goes wrong.
#[tauri::command]
pub(crate) async fn open_data_dir() -> Result<(), String> {
    util::blocking(|| {
        let dir = config::config_dir();
        let _ = std::fs::create_dir_all(&dir);
        apps::launch(&dir.to_string_lossy(), &[])
    })
    .await?
}

/// Export an allowlist, never the user's config, paths, logs or widget contents.
#[tauri::command]
pub(crate) async fn export_diagnostics(window: WebviewWindow, path: String) -> Result<(), String> {
    let cfg = config::load();
    let displays: Vec<_> = window
        .available_monitors()
        .unwrap_or_default()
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
            assistant_model: "deepseek-v4-pro".into(),
            plugin_terms: 9,
            icon_size: 64,
            ..Default::default()
        };
        keep_consents(&mut file, &Config::default());
        assert!(!file.assistant_global && file.assistant_model.is_empty());
        assert_eq!((file.plugin_terms, file.icon_size), (0, 64));
    }
}
