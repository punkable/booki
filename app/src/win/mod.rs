//! Platform integration layer.
//!
//! The real implementation lives in the modules below and is compiled only on
//! Windows. On other platforms (e.g. to run the tests on Linux)
//! the [`stub`] module provides no-op fallbacks so the rest of the crate builds.

/// A top-level window discovered on the desktop.
#[derive(serde::Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct WindowInfo {
    /// Native window handle, passed back to [`focus_window`].
    pub hwnd: isize,
    pub title: String,
    /// Full path of the process that owns the window (lowercased), for reliably
    /// matching a pinned app to its live window. Empty if it couldn't be read.
    pub exe: String,
    /// The program's own name ("Microsoft Edge", not "msedge").
    pub app: String,
    /// The AppUserModelID it declares: how the taskbar tells apps apart.
    pub id: String,
}

/// What a shortcut (.lnk) opens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shortcut {
    pub target: String,
    pub args: String,
    /// Where it starts it.
    pub folder: String,
    /// The AppUserModelID it declares, if any.
    pub app_id: String,
}

pub(crate) fn shortcut_target(path: &str) -> Option<String> {
    let target = shortcut(path)?.target;
    (!target.is_empty()).then_some(target)
}

#[cfg(windows)]
mod airpods;
#[cfg(windows)]
mod beat;
#[cfg(windows)]
mod bt_audio;
#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
mod devices;
#[cfg(windows)]
pub(crate) mod displays;
#[cfg(windows)]
pub(crate) use devices::{device_batteries, kind_from_name};
#[cfg(windows)]
pub(crate) mod give;
#[cfg(windows)]
pub mod link_drop;
#[cfg(windows)]
mod logitech;
#[cfg(windows)]
pub mod platform;
#[cfg(windows)]
mod shell_notify;
#[cfg(windows)]
pub use shell_notify::{app_id_known_folders, jump_list_recent, set_app_user_model_id, show_toast};
#[cfg(windows)]
mod app_windows;
#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod foreground;
#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod index;
#[cfg(windows)]
mod media;
#[cfg(windows)]
mod notices;
#[cfg(windows)]
pub(crate) mod secret;
#[cfg(windows)]
pub(crate) mod shut;
#[cfg(windows)]
pub(crate) use secret::chance;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod shell_menu;
#[cfg(windows)]
pub(crate) mod shortcut;
#[cfg(windows)]
pub(crate) mod sqlite;
#[cfg(windows)]
mod startup;
#[cfg(windows)]
pub mod system_events;
#[cfg(windows)]
mod taskbar;
#[cfg(windows)]
mod wifi;
#[cfg(windows)]
pub(crate) use {
    app_windows::*, apps::*, audio::*, beat::*, bt_audio::*, clipboard::*, foreground::*, icons::*,
    index::*, media::*, notices::*, shell::*, shell_menu::*, startup::*, taskbar::*, wifi::*,
};

#[cfg(not(windows))]
mod stub;

#[cfg(not(windows))]
pub fn opencode_windows() -> Vec<isize> {
    Vec::new()
}
// The Linux build only calls a handful of these — the rest are re-exported so
// `win::foo` type-checks in code that is itself cfg'd to Windows.
#[cfg(not(windows))]
#[allow(unused_imports)]
pub use stub::{
    app_icon_png, assoc_executable, audio_connect, audio_devices, bluetooth_radio, clipboard_files,
    clipboard_get_image, clipboard_get_text, clipboard_paste, close_window, copy_paths,
    cursor_at_edge, cursor_in_rects, cursor_near_window, desktop, desktop_foreground,
    device_batteries, empty_trash, file_description, file_thumbnail, focus_window, foreground_exe,
    foreground_is_capture, foreground_maximized_on, foreground_occludes, foreground_place,
    forget_cut_files, get_autostart, index_rows, is_fullscreen_on, kind_from_name, known_folders,
    let_menu_finish, list_windows, lock_screen, media_next, media_now_playing, media_prev,
    media_seek, media_toggle, move_new, move_paths, move_window, notice_access, notice_list,
    notice_remove, on_fixed_disk, packaged_apps, private_memory, protect_data,
    quiet_update_supported, raise_topmost, ready_to_copy, repair_autostart, send_with_blip,
    set_autostart, set_background_priority, set_capture_visible, set_clipboard_image,
    set_clipboard_text, shell_name, shortcut, sleep, sync_context_menu, take_off_clipboard,
    taskbar_autohide, toggle_window, trash_count, trash_paths, unprotect_data, volume_get,
    volume_set, watch_wifi, wifi_status, work_area, work_area_ex,
};
#[cfg(not(windows))]
#[allow(unused_imports)]
pub use stub::{app_id_known_folders, chance, jump_list_recent, set_app_user_model_id, show_toast};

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
