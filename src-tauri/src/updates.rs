//! Getting ready for an update: one at a time, with a backup of the settings.
use super::*;

#[tauri::command]
pub(crate) fn quiet_update_supported() -> bool {
    win::quiet_update_supported()
}

pub(crate) static UPDATE_LOCK: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub(crate) fn acquire_update_lock() -> bool {
    UPDATE_LOCK
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
}

#[tauri::command]
pub(crate) fn release_update_lock() {
    UPDATE_LOCK.store(false, Ordering::SeqCst);
}

#[tauri::command]
pub(crate) async fn prepare_update() -> Result<(), String> {
    if !UPDATE_LOCK.load(Ordering::SeqCst) {
        return Err("No update session".into());
    }
    if !win::quiet_update_supported() {
        return Err("Use the original installer type to update this MSI or portable copy".into());
    }
    tauri::async_runtime::spawn_blocking(config::backup_for_update)
        .await
        .map_err(|e| e.to_string())?
}

/// The update of Booki itself, for the Settings that Rust draws. What was
/// found, and its file once it is here.
#[cfg(windows)]
static FOUND: Mutex<Option<(tauri_plugin_updater::Update, Option<Vec<u8>>)>> = Mutex::new(None);

#[cfg(windows)]
pub(crate) async fn look(app: &AppHandle) -> bar::Update {
    use bar::Update;
    use tauri_plugin_updater::UpdaterExt;
    let updater = app
        .updater_builder()
        .timeout(std::time::Duration::from_secs(20))
        .build();
    let found = match updater {
        Ok(updater) => updater.check().await,
        Err(error) => Err(error),
    };
    match found {
        Ok(None) => Update::None,
        Ok(Some(update)) => {
            let version = update.version.clone();
            *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some((update, None));
            Update::There(version, quiet_update_supported())
        }
        Err(error) => {
            log::warn!("Looking for an update of Booki: {error}");
            Update::Failed
        }
    }
}

/// Bring it, saying how much of it there is. Its signature is checked.
#[cfg(windows)]
pub(crate) async fn get(tells: impl Fn(Option<f32>)) -> Result<String, String> {
    let update = {
        let found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
        found.as_ref().map(|(update, _)| update.clone())
    };
    let update = update.ok_or("there is no update")?;
    if !acquire_update_lock() {
        return Err("an update is already going on".into());
    }
    let mut had = 0;
    let mut told = 0;
    let file = update
        .download(
            |more, all| {
                had += more;
                let part = all.map(|all| had as f32 / all.max(1) as f32);
                // Once for each hundredth.
                let now = part.map_or(0, |part| (part * 100.0) as i32);
                if now != told {
                    told = now;
                    tells(part);
                }
            },
            || {},
        )
        .await;
    match file {
        Ok(file) => {
            let version = update.version.clone();
            *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some((update, Some(file)));
            Ok(version)
        }
        Err(error) => {
            release_update_lock();
            Err(error.to_string())
        }
    }
}

/// Put it in place, with a backup of the settings: Booki starts again.
#[cfg(windows)]
pub(crate) async fn put() -> Result<(), String> {
    prepare_update().await?;
    let found = FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some((update, Some(file))) = found else {
        return Err("the update is not here".into());
    };
    update.install(file).map_err(|error| error.to_string())
}
