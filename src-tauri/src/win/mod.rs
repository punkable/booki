//! Platform integration layer.
//!
//! The real implementation lives in [`windows_impl`] and is compiled only on
//! Windows. On other platforms (e.g. local frontend development on Linux/macOS)
//! the [`stub`] module provides no-op fallbacks so the rest of the crate builds.

use serde::Serialize;

/// A top-level window discovered on the desktop.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct WindowInfo {
    /// Native window handle, passed back to [`focus_window`].
    pub hwnd: isize,
    pub title: String,
    /// Full path of the process that owns the window (lowercased), for reliably
    /// matching a pinned app to its live window. Empty if it couldn't be read.
    #[serde(default)]
    pub exe: String,
}

#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
pub mod devices;
#[cfg(windows)]
pub mod link_drop;
#[cfg(windows)]
mod logitech;
#[cfg(windows)]
pub mod material;
#[cfg(windows)]
pub mod platform;
#[cfg(windows)]
mod shell_notify;
#[cfg(windows)]
pub use shell_notify::{
    app_id_known_folders, jump_list_recent, set_app_user_model_id, shortcut_app_id, show_toast,
};
#[cfg(windows)]
pub mod system_events;
#[cfg(windows)]
mod windows_impl;
#[cfg(windows)]
pub use windows_impl::{
    agent_windows, app_icon_data_uri, app_identity, assoc_executable, bluetooth_radio,
    clipboard_get_image, clipboard_get_text, clipboard_sequence, close_window, cursor_at_edge,
    cursor_distance, cursor_in_rects, cursor_near_window, desktop_foreground, empty_trash,
    file_thumbnail, focus_window, foreground_exe, foreground_is_capture, foreground_is_code,
    foreground_is_video, foreground_maximized_on, foreground_occludes, foreground_place,
    get_autostart, is_fullscreen_on, known_folders, list_windows, media_next, media_now_playing,
    media_prev, media_seek, media_toggle, move_paths, move_window, notice_access, notice_list,
    notice_remove, packaged_apps, protect_data, quiet_update_supported, raise_topmost,
    repair_autostart, set_autostart, set_background_priority, set_capture_visible,
    set_clipboard_image, set_clipboard_text, shortcut_target, sync_context_menu, taskbar_autohide,
    toggle_window, trash_count, trash_is_empty, trash_paths, unprotect_data, volume_get,
    volume_mute_toggle, volume_set, wallpaper_accent, work_area, work_area_ex,
};

#[cfg(not(windows))]
mod stub;

#[cfg(not(windows))]
pub fn agent_windows() -> Vec<(&'static str, isize)> {
    Vec::new()
}
// The Linux build only calls a handful of these — the rest are re-exported so
// `win::foo` type-checks in code that is itself cfg'd to Windows.
#[cfg(not(windows))]
#[allow(unused_imports)]
pub use stub::{
    app_icon_data_uri, app_identity, assoc_executable, bluetooth_radio, clipboard_get_image,
    clipboard_get_text, close_window, cursor_at_edge, cursor_in_rects, cursor_near_window,
    desktop_foreground, empty_trash, file_thumbnail, focus_window, foreground_exe,
    foreground_is_capture, foreground_is_code, foreground_is_video, foreground_maximized_on,
    foreground_occludes, foreground_place, get_autostart, is_fullscreen_on, known_folders,
    list_windows, media_next, media_now_playing, media_prev, media_seek, media_toggle, move_paths,
    move_window, notice_access, notice_list, notice_remove, packaged_apps, protect_data,
    quiet_update_supported, raise_topmost, repair_autostart, set_autostart,
    set_background_priority, set_capture_visible, set_clipboard_image, set_clipboard_text,
    shortcut_target, sync_context_menu, taskbar_autohide, toggle_window, trash_count,
    trash_is_empty, trash_paths, unprotect_data, volume_get, volume_mute_toggle, volume_set,
    wallpaper_accent, work_area, work_area_ex,
};
#[cfg(not(windows))]
#[allow(unused_imports)]
pub use stub::{
    app_id_known_folders, jump_list_recent, set_app_user_model_id, shortcut_app_id, show_toast,
};

#[derive(serde::Serialize)]
pub struct AppVolume {
    pub id: String,
    pub name: String,
    /// Program path, for its icon (empty for the system sounds session).
    #[serde(default)]
    pub path: String,
    pub percent: u32,
    pub muted: bool,
}
#[cfg(windows)]
pub use windows_impl::{app_volume_set, app_volumes, volume_set_state};
