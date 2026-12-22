//! The open windows and what is in front, for the pages.
use super::*;

#[tauri::command]
pub(crate) fn capture_session_active() -> bool {
    config::load().capture_visible && win::foreground_is_capture()
}

#[tauri::command]
pub(crate) async fn list_windows() -> Vec<win::WindowInfo> {
    tauri::async_runtime::spawn_blocking(win::list_windows)
        .await
        .unwrap_or_default()
}

// Return handles and provider IDs only. Window titles never cross this bridge.
#[tauri::command]
pub(crate) async fn agent_windows() -> Vec<(&'static str, isize)> {
    tauri::async_runtime::spawn_blocking(win::agent_windows)
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub(crate) fn focus_window(hwnd: i64) -> bool {
    win::focus_window(hwnd as isize)
}

/// Focus an app's window, or minimize it when it is already in front.
#[tauri::command]
pub(crate) fn toggle_window(hwnd: i64) -> bool {
    win::toggle_window(hwnd as isize)
}

#[tauri::command]
pub(crate) fn close_window(hwnd: i64) -> bool {
    win::close_window(hwnd as isize)
}

/// Program file name of the foreground window, for per-app auto-hide.
#[tauri::command]
pub(crate) fn foreground_exe() -> String {
    win::foreground_exe()
}

/// video, creative, code, game, or desk, for the asking window's monitor.
/// One look, so the notch does not ask four times.
#[tauri::command]
pub(crate) fn foreground_place(window: tauri::WebviewWindow) -> &'static str {
    #[cfg(windows)]
    let caller = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(windows))]
    let caller = {
        let _ = window;
        0
    };
    win::foreground_place(caller)
}

/// Windows currently flashing for attention (taskbar HSHELL_FLASH).
#[tauri::command]
pub(crate) fn attention_windows() -> Vec<i64> {
    #[cfg(windows)]
    {
        win::system_events::attention_windows()
            .into_iter()
            .map(|hwnd| hwnd as i64)
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// The user clicked the tile of these windows: stop showing them as waiting.
#[tauri::command]
pub(crate) fn dismiss_attention(hwnds: Vec<i64>) {
    #[cfg(windows)]
    {
        let hwnds: Vec<isize> = hwnds.into_iter().map(|hwnd| hwnd as isize).collect();
        win::system_events::dismiss_attention(&hwnds);
    }
    #[cfg(not(windows))]
    {
        let _ = hwnds;
    }
}

#[tauri::command]
pub(crate) fn system_events_support() -> serde_json::Value {
    #[cfg(windows)]
    {
        use win::system_events;
        serde_json::json!({ "media": system_events::MEDIA.load(Ordering::Relaxed), "volume": system_events::VOLUME.load(Ordering::Relaxed), "windows": system_events::WINDOWS.load(Ordering::Relaxed), "foreground": system_events::FOREGROUND.load(Ordering::Relaxed), "catalog": system_events::CATALOG.load(Ordering::Relaxed), "clipboard": system_events::CLIPBOARD.load(Ordering::Relaxed) })
    }
    #[cfg(not(windows))]
    {
        serde_json::json!({ "media": false, "volume": false, "windows": false, "foreground": false, "catalog": false, "clipboard": false })
    }
}
