//! What the pages need to know to look like the rest of Windows, and the blur
//! drawn behind them.
use super::*;

/// Everything the colours depend on outside Booki: Windows' own settings and the
/// desktop picture under the dock.
fn surroundings(app: &AppHandle) -> serde_json::Value {
    #[cfg(windows)]
    let mut seen = serde_json::to_value(win::platform::capabilities()).unwrap_or_default();
    #[cfg(not(windows))]
    let mut seen = serde_json::json!({ "build":0,"systemBackdrop":false,"highContrast":false,"animations":true,"transparency":true,"accent":null,"accentOnTaskbar":false,"systemLight":false,"appsLight":false,"textScale":100 });
    let monitor = app
        .get_webview_window("dock")
        .and_then(|window| pick_monitor(&window));
    let area = monitor.map(|m| {
        let (at, size) = (m.position(), m.size());
        (
            at.x,
            at.y,
            at.x + size.width as i32,
            at.y + size.height as i32,
        )
    });
    seen["wallpaper"] = serde_json::to_value(win::wallpaper(area)).unwrap_or_default();
    seen
}

#[cfg(windows)]
static ANNOUNCED: Mutex<Option<serde_json::Value>> = Mutex::new(None);

/// Windows said that some setting changed. It says so for a great many things,
/// so the windows only hear of it, once and with the answer, when what they
/// paint with is different.
#[cfg(windows)]
pub(crate) fn settings_moved(app: &AppHandle) {
    let now = surroundings(app);
    let mut last = ANNOUNCED.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref() != Some(&now) {
        let _ = app.emit("booki://preferences-changed", now.clone());
        *last = Some(now);
    }
}

#[tauri::command]
pub(crate) async fn platform_capabilities(app: AppHandle) -> serde_json::Value {
    util::blocking(move || surroundings(&app))
        .await
        .unwrap_or_default()
}

/// Native blurred material behind the calling window, clipped to `shapes`
/// (`[x, y, w, h, tl, tr, br, bl]`, window-relative CSS px). `tint` is `#RRGGBBAA`.
/// Returns false where there is no native material (the page keeps its CSS
/// fallback then). An empty list hides it.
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
