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
