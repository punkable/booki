//! Non-Windows fallbacks. These let the crate compile and its tests run
//! elsewhere; the dock itself is Windows only.
//!
//! Every function here exists to mirror the Windows modules one-for-one,
//! so `win::foo` resolves on both platforms. Most are therefore never called in
//! a Linux build — that is the point, not an oversight, and `cargo clippy
//! -D warnings` on Linux would otherwise fail on all of them.
#![allow(dead_code)]

use super::WindowInfo;

pub fn app_icon_png(_path: &str) -> Option<Vec<u8>> {
    None
}

pub fn kind_from_name(_name: &str) -> &'static str {
    "other"
}
pub fn device_batteries() -> crate::device_battery::Look {
    crate::device_battery::Look::default()
}

pub fn send_with_blip(_paths: &[String], _choice: Option<&str>) -> crate::partners::Sent {
    crate::partners::Sent::Missing
}

pub fn let_menu_finish() {}

pub fn audio_devices() -> Vec<crate::connectivity::AudioDevice> {
    Vec::new()
}

pub fn audio_connect(_address: &str, _connect: bool) -> bool {
    false
}

pub fn list_windows() -> Vec<WindowInfo> {
    Vec::new()
}

pub fn focus_window(_hwnd: isize) -> bool {
    false
}

pub fn toggle_window(_hwnd: isize) -> bool {
    false
}

pub fn close_window(_hwnd: isize) -> bool {
    false
}

pub fn set_capture_visible(_hwnd: isize, _visible: bool) {}
pub fn foreground_is_capture() -> bool {
    false
}

pub fn take_off_clipboard(_secret: &str) {}
pub fn chance<const MANY: usize>() -> Result<[u8; MANY], String> {
    let mut all = [0_u8; MANY];
    let read = std::fs::File::open("/dev/urandom")
        .and_then(|mut from| std::io::Read::read_exact(&mut from, &mut all));
    read.map(|()| all).map_err(|error| error.to_string())
}
pub fn protect_data(data: &[u8]) -> Option<Vec<u8>> {
    Some(data.to_vec())
}

pub fn unprotect_data(data: &[u8]) -> Option<Vec<u8>> {
    Some(data.to_vec())
}

/// Work area (excluding the taskbar) of the monitor under a point.
/// No native info off-Windows → caller falls back to the full monitor.
pub fn work_area(_x: i32, _y: i32) -> Option<(i32, i32, i32, i32)> {
    None
}

pub fn work_area_ex(_x: i32, _y: i32, _follow_visible_tray: bool) -> Option<(i32, i32, i32, i32)> {
    None
}

/// Auto-hide taskbar state — always false off-Windows.
pub fn taskbar_autohide() -> bool {
    false
}

pub fn foreground_occludes(_dl: i32, _dt: i32, _dr: i32, _db: i32, _self_hwnd: isize) -> bool {
    false
}

pub fn is_fullscreen_on(_dock: isize) -> bool {
    false
}

pub fn set_autostart(_enabled: bool, _exe: &str) -> Result<(), String> {
    Err("autostart is only available on Windows".into())
}

pub fn repair_autostart(_exe: &str) -> Result<(), String> {
    Err("autostart is only available on Windows".into())
}

pub fn get_autostart() -> bool {
    false
}

pub fn move_new(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    if to.symlink_metadata().is_ok() {
        return Err("there is one there already".into());
    }
    std::fs::rename(from, to).map_err(|error| error.to_string())
}

pub fn trash_paths(_paths: &[String]) -> Result<(), String> {
    Err("recycle bin is only available on Windows".into())
}

pub fn trash_count() -> Option<u64> {
    None
}

pub fn empty_trash() -> Result<(), String> {
    Err("recycle bin is only available on Windows".into())
}

pub fn desktop(_area: Option<(i32, i32, i32, i32)>) -> Option<crate::wallpaper::Desktop> {
    None
}

pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub thumb: Option<String>,
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub can_seek: bool,
    pub video: bool,
    /// App that owns the session (AppUserModelID, lowercased), to match a pinned app.
    pub source: String,
}

pub fn media_now_playing(_want_cover: &dyn Fn(&str, &str) -> bool) -> Option<MediaSnapshot> {
    None
}

pub fn notice_access(_ask: bool) -> &'static str {
    "unavailable"
}

pub fn notice_list() -> Option<Vec<crate::app_notices::Notice>> {
    None
}

pub fn notice_remove(_id: u32) {}

pub fn media_seek(_position_ms: u64) -> bool {
    false
}

pub fn media_toggle() -> bool {
    false
}

pub fn media_next() -> bool {
    false
}

pub fn media_prev() -> bool {
    false
}

pub fn copy_paths(_paths: &[String], _dest: &str) -> Result<(), String> {
    Err("copying files is only available on Windows".into())
}
pub fn clipboard_files() -> Option<(Vec<String>, bool)> {
    Some((Vec::new(), false))
}
pub fn forget_cut_files() {}
pub fn ready_to_copy() {}

pub fn move_paths(_paths: &[String], _dest: &str) -> Result<(), String> {
    Err("moving files is only available on Windows".into())
}

pub fn volume_get() -> Result<(u32, bool), String> {
    Err("system volume is only available on Windows".into())
}

pub fn volume_set(_pct: u32) -> Result<(), String> {
    Err("system volume is only available on Windows".into())
}

pub fn known_folders() -> Vec<(String, String)> {
    Vec::new()
}

pub fn move_window(_hwnd: isize, _x: i32, _y: i32, _w: i32, _h: i32) {}
pub fn raise_topmost(_hwnd: isize) {}
pub fn set_background_priority(_on: bool) {}

pub fn file_thumbnail(_path: &str, _size: i32) -> Option<(u32, u32, Vec<u8>)> {
    None
}

pub fn set_clipboard_text(_text: &str) -> bool {
    false
}

pub fn set_clipboard_secret(_text: &str) -> bool {
    false
}

pub fn clipboard_paste() -> Option<String> {
    None
}
pub fn clipboard_get_text() -> Option<String> {
    None
}

pub fn shortcut(_path: &str) -> Option<super::Shortcut> {
    None
}

pub fn shell_name(_path: &str) -> Option<String> {
    None
}

pub fn on_fixed_disk(_path: &str) -> bool {
    true
}

pub fn file_description(_path: &str) -> Option<String> {
    None
}

pub fn assoc_executable(_ext: &str) -> Option<String> {
    None
}

pub fn cursor_in_rects(_hwnd: isize, _rects: &[(f64, f64, f64, f64)], _all: bool) -> Option<bool> {
    None
}

pub fn sync_context_menu(
    _enabled: bool,
    _exe: &str,
    _label_pin: &str,
    _group_entries: &[(String, String)],
) -> Result<(), String> {
    Ok(())
}

pub fn cursor_at_edge(_edge: &str, _window: isize) -> bool {
    false
}

pub fn bluetooth_radio(_set: Option<bool>) -> Option<bool> {
    None
}

pub fn foreground_exe() -> String {
    String::new()
}

pub fn foreground_place(_notch: isize) -> &'static str {
    "desk"
}

pub fn desktop_foreground() -> bool {
    false
}

pub fn foreground_maximized_on(_notch: isize) -> bool {
    false
}

pub fn cursor_near_window(_hwnd: isize, _pad: i32) -> bool {
    false
}

pub fn packaged_apps() -> Vec<(String, String)> {
    Vec::new()
}

pub fn quiet_update_supported() -> bool {
    false
}

pub fn set_app_user_model_id(_id: &str) -> bool {
    false
}

pub fn show_toast(_app_id: &str, _xml: &str, _popup: bool) -> Result<(), String> {
    Err("toasts are unavailable: Windows only".into())
}

pub fn app_id_known_folders() -> Vec<(String, String)> {
    Vec::new()
}

pub fn jump_list_recent(_app_id: &str, _cap: usize) -> Vec<(String, String)> {
    Vec::new()
}

pub fn clipboard_get_image() -> Option<crate::clipboard_images::Copied> {
    None
}

pub fn set_clipboard_image(_png: &[u8]) -> bool {
    false
}

pub fn index_rows(_statement: &str) -> Result<Vec<(String, String)>, String> {
    Err("Windows Search is Windows only".into())
}

pub fn lock_screen() -> Result<(), String> {
    Err("Windows only".into())
}

pub fn sleep() -> Result<(), String> {
    Err("Windows only".into())
}

pub fn wifi_status() -> crate::connectivity::WifiStatus {
    Default::default()
}

pub fn watch_wifi(_changed: fn()) {}

pub fn private_memory(_process: u32) -> Option<u64> {
    None
}
