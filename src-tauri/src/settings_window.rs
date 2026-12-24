//! Opening Settings, at a page, at a pin or at what the last version brought.
//! `bar/prefs_stage.rs` draws them.
use crate::bar;

pub(crate) async fn open_settings(_app: tauri::AppHandle) {
    open_settings_window();
}
pub(crate) async fn open_settings_tab(_app: tauri::AppHandle, tab: String) {
    bar::open_prefs(Some(tab));
}
pub(crate) fn open_settings_window() {
    bar::open_prefs(None);
}
