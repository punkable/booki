//! What the pages need to know to look like the rest of Windows, and the blur
//! drawn behind them.
use super::*;

/// Native blurred material behind the calling window, clipped to `shapes`
/// (`[x, y, w, h, tl, tr, br, bl]`, window-relative CSS px). `tint` is `#RRGGBBAA`.
/// Returns false where there is no native material (the page keeps its CSS
/// fallback then). An empty list hides it.
#[tauri::command]
pub(crate) fn platform_capabilities() -> serde_json::Value {
    #[cfg(windows)]
    {
        serde_json::to_value(win::platform::capabilities()).unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        serde_json::json!({ "build":0,"systemBackdrop":false,"highContrast":false,"animations":true,"transparency":true,"accent":null,"accentOnTaskbar":false,"systemLight":false,"textScale":100 })
    }
}

#[tauri::command]
pub(crate) async fn set_material(
    app: AppHandle,
    window: tauri::WebviewWindow,
    shapes: Vec<surface_geometry::MaterialShape>,
    tint: String,
    effect: Option<String>,
    dark: Option<bool>,
) -> bool {
    // The frontend still sends its tint, but the native surface is a pure
    // blur and the tint is painted in CSS, so it is accepted and ignored.
    let _ = tint;
    #[cfg(windows)]
    {
        let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
        if owner == 0 {
            return false;
        }
        let key = window.label().to_string();
        let dpr = window.scale_factor().unwrap_or(1.0);
        let (tx, rx) = std::sync::mpsc::channel();
        if app
            .run_on_main_thread(move || {
                let _ = tx.send(win::material::apply(
                    owner,
                    &key,
                    &shapes,
                    dpr,
                    effect.as_deref().unwrap_or("glass"),
                    dark.unwrap_or(true),
                ));
            })
            .is_err()
        {
            return false;
        }
        tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(false))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, window, shapes, tint, effect, dark);
        false
    }
}

/// The Windows accent/colorization color as a `#rrggbb` hex string, so the user
/// can match the dock to their system accent. None off-Windows / on failure.
#[tauri::command]
pub(crate) fn system_accent() -> Option<String> {
    #[cfg(windows)]
    {
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmGetColorizationColor(pcrcolorization: *mut u32, pfopaqueblend: *mut i32) -> i32;
        }
        let mut color: u32 = 0;
        let mut opaque: i32 = 0;
        let hr = unsafe { DwmGetColorizationColor(&mut color, &mut opaque) };
        if hr == 0 {
            let r = (color >> 16) & 0xff;
            let g = (color >> 8) & 0xff;
            let b = color & 0xff;
            return Some(format!("#{:02x}{:02x}{:02x}", r, g, b));
        }
    }
    None
}

/// Accent color derived from the desktop wallpaper (decodes an image, so it
/// runs on the blocking pool).
#[tauri::command]
pub(crate) async fn wallpaper_accent() -> Option<String> {
    util::blocking(win::wallpaper_accent)
        .await
        .unwrap_or_default()
}

/// Display power and Energy Saver as last reported by Windows. The dock reads
/// this once at start; changes arrive as display-off/display-on and
/// energy-saver signals.
#[tauri::command]
pub(crate) fn power_status() -> serde_json::Value {
    #[cfg(windows)]
    {
        use win::system_events;
        serde_json::json!({ "displayOn": system_events::DISPLAY_ON.load(Ordering::Relaxed), "energySaver": system_events::energy_saver() })
    }
    #[cfg(not(windows))]
    {
        serde_json::json!({ "displayOn": true, "energySaver": false })
    }
}
