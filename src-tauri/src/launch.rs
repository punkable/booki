//! Starting apps, and pinning what Explorer sends.
use super::*;

/// Moving into Booki is explicit and limited to the user's desktop.
/// Copy first, commit the new pin path, then remove the old shortcut.
#[tauri::command]
pub(crate) async fn relocate_shortcut(
    app: AppHandle,
    id: String,
    to_desktop: bool,
) -> Result<String, String> {
    util::blocking(move || relocate_now(&app, id, to_desktop)).await?
}

fn relocate_now(app: &AppHandle, id: String, to_desktop: bool) -> Result<String, String> {
    fn find(items: &mut [config::PinnedApp], id: &str) -> Option<String> {
        for pin in items {
            if pin.id == id && pin.kind == "app" {
                return Some(pin.path.clone());
            }
            if let Some(path) = find(&mut pin.children, id) {
                return Some(path);
            }
        }
        None
    }
    fn update(items: &mut [config::PinnedApp], original: &str, path: &str) {
        for pin in items {
            if pin.path == original {
                pin.path = path.into();
            }
            update(&mut pin.children, original, path);
        }
    }
    let mut cfg = config::load();
    let original = find(&mut cfg.pinned, &id).ok_or("Shortcut pin not found")?;
    let source = std::path::Path::new(&original);
    let desktop = win::known_folders()
        .into_iter()
        .find(|(key, _)| key == "desktop")
        .map(|(_, path)| std::path::PathBuf::from(path))
        .ok_or("Desktop folder unavailable")?;
    let managed = config::config_dir().join("shortcuts");
    let parent = source
        .parent()
        .and_then(|p| p.canonicalize().ok())
        .ok_or("Shortcut folder unavailable")?;
    let on_desktop = desktop.canonicalize().ok().as_ref() == Some(&parent);
    let in_booki = managed.canonicalize().ok().as_ref() == Some(&parent);
    if to_desktop && on_desktop {
        return Ok(original);
    }
    if !to_desktop && in_booki {
        return Ok(original);
    }
    if !to_desktop && !on_desktop {
        return Err("Only desktop shortcuts can be moved into Booki".into());
    }
    let copied = shortcuts::copy_unique(source, if to_desktop { &desktop } else { &managed })?;
    let next = copied.to_string_lossy().to_string();
    if let Err(err) = config::update(|current| {
        if find(&mut current.pinned, &id).as_deref() != Some(original.as_str()) {
            return Err("Shortcut pin changed during transfer".into());
        }
        update(&mut current.pinned, &original, &next);
        Ok(())
    }) {
        let _ = fs::remove_file(&copied);
        return Err(err);
    }
    // Installed Start Menu shortcuts are copied, never removed. Failure to
    // remove an original leaves two valid shortcuts rather than a broken pin.
    if on_desktop || in_booki {
        if let Err(err) = fs::remove_file(source) {
            log::warn!("Shortcut original retained: {err}");
        }
    }
    let _ = app.emit("booki://config-changed", ());
    Ok(next)
}

/// Off the UI thread: a pin on an offline network share or a permission prompt
/// can take many seconds, and the dock, the tray and the hotkeys share it.
#[tauri::command]
pub(crate) async fn launch_app(
    path: String,
    args: Option<Vec<String>>,
    verb: Option<String>,
) -> Result<(), String> {
    util::blocking(move || {
        let args = args.unwrap_or_default();
        match verb.as_deref() {
            None | Some("") | Some("open") => apps::launch(&path, &args)?,
            // Nobody waits for the prompt's answer. Cancelling it is a normal
            // one, so a failure is only logged.
            Some("runas") => {
                let elevated = path.clone();
                std::thread::spawn(move || {
                    if let Err(error) = apps::launch_elevated(&elevated, &args) {
                        log::warn!("Run as administrator did not start: {error}");
                    }
                });
            }
            Some(other) => return Err(format!("unsupported launch verb: {other}")),
        }
        if config::load().usage_recommendations_enabled {
            usage::record_launch(&path);
        }
        Ok(())
    })
    .await?
}

#[tauri::command]
pub(crate) async fn app_identities(
    paths: Vec<String>,
) -> std::collections::HashMap<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .take(2048)
            .map(|path| {
                let identity = serde_json::json!(programs::launched(&path)).to_string();
                (path, identity)
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub(crate) async fn clear_app_usage() -> Result<(), String> {
    crate::bar::forget_picks();
    habits::forget();
    crate::foresight::forget();
    tauri::async_runtime::spawn_blocking(usage::clear_local)
        .await
        .map_err(|e| e.to_string())?
}

/// The apps this user runs most, from Windows' local usage record.
#[tauri::command]
pub(crate) async fn frequent_apps(limit: Option<usize>) -> Vec<usage::UsedApp> {
    let limit = limit.unwrap_or(12).min(50);
    tauri::async_runtime::spawn_blocking(move || usage::suggestions(limit))
        .await
        .unwrap_or_default()
}

/// The user's important shell folders for the Settings search ((key, path)).
#[tauri::command]
pub(crate) async fn known_folders() -> Vec<(String, String)> {
    util::blocking(win::known_folders).await.unwrap_or_default()
}

/// Install/refresh (or remove) the Explorer "Booki" right-click menu. The
/// frontend sends the already-localized labels (`label_group` is a template
/// with `{name}`); the group list comes from the current config, so removed
/// groups drop off the menu on the next sync.
#[tauri::command]
pub(crate) async fn sync_context_menu(
    enabled: bool,
    label_pin: String,
    label_group: String,
) -> Result<(), String> {
    util::blocking(move || write_context_menu(enabled, label_pin, label_group)).await?
}

fn write_context_menu(enabled: bool, label_pin: String, label_group: String) -> Result<(), String> {
    // One at a time; the groups are read inside, so the last one is right.
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    {
        let cfg = config::load();
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe = exe.to_string_lossy().to_string();
        let groups: Vec<(String, String)> = cfg
            .pinned
            .iter()
            // Ids go into a registry command line: only plain ids qualify.
            .filter(|p| {
                p.kind == "group"
                    && !p.id.is_empty()
                    && p.id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            })
            .map(|p| (p.id.clone(), label_group.replace("{name}", &p.name)))
            .collect();
        win::sync_context_menu(enabled, &exe, &label_pin, &groups)
    }
    #[cfg(not(windows))]
    {
        let _ = (enabled, label_pin, label_group);
        Ok(())
    }
}

/// Handle `--pin <path>` / `--pin-group <id> <path>` from the Explorer context
/// menu: add the item to the config (top-level or inside the group), save, and
/// tell every window to re-read. Works both when Booki is already running (via
/// the single-instance callback) and on a cold start (argv of this process).
/// Returns true when a pin argument was actually handled.
pub(crate) fn handle_pin_argv(app: &AppHandle, argv: &[String]) -> bool {
    let mut path: Option<String> = None;
    let mut group: Option<String> = None;
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--pin" => {
                path = argv.get(i + 1).cloned();
                i += 2;
            }
            "--pin-group" => {
                group = argv.get(i + 1).cloned();
                path = argv.get(i + 2).cloned();
                i += 3;
            }
            _ => i += 1,
        }
    }
    let Some(path) = path else { return false };
    if path.is_empty() {
        return false;
    }
    #[cfg(windows)]
    {
        let app = app.clone();
        std::thread::spawn(move || crate::bar::pin_from_menu(&app, path, group));
        true
    }
    #[cfg(not(windows))]
    pin_plain(app, path, group)
}

#[cfg(not(windows))]
fn pin_plain(app: &AppHandle, path: String, group: Option<String>) -> bool {
    let p = std::path::Path::new(&path);
    let name = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.clone());
    let kind = if p.is_dir() { "folder" } else { "app" };
    let item = config::PinnedApp {
        action: None,
        // Explorer starts one process per selected file and they arrive back to
        // back, so the clock alone can repeat within a millisecond.
        id: {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            format!(
                "cm{}-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0),
                SEQ.fetch_add(1, Ordering::Relaxed)
            )
        },
        name,
        path,
        args: vec![],
        kind: kind.into(),
        widget: None,
        style: None,
        icon: None,
        hotkey: None,
        children: vec![],
        recents: vec![],
        keep: false,
    };
    if config::update(|cfg| {
        match group.and_then(|gid| {
            cfg.pinned
                .iter_mut()
                .find(|g| g.kind == "group" && g.id == gid)
        }) {
            Some(g) => g.children.push(item),
            None => cfg.pinned.push(item),
        }
        Ok(())
    })
    .is_err()
    {
        return false;
    }
    let _ = app.emit("booki://config-changed", ());
    true
}
