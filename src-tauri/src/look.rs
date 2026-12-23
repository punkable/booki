//! What the pages need to know to look like the rest of Windows, and the blur
//! drawn behind them.
use super::*;
use base64::Engine;

/// Everything the colours depend on outside Booki: Windows' own settings and the
/// desktop picture under the dock.
fn surroundings(app: &AppHandle) -> serde_json::Value {
    #[cfg(windows)]
    let mut seen = serde_json::to_value(win::platform::capabilities()).unwrap_or_default();
    #[cfg(not(windows))]
    let mut seen = serde_json::json!({ "build":0,"systemBackdrop":false,"highContrast":false,"animations":true,"transparency":true,"accent":null,"accentOnTaskbar":false,"systemLight":false,"appsLight":false,"textScale":100 });
    let look = desktop(app).and_then(|desktop| wallpaper::seen(&desktop));
    seen["wallpaper"] = serde_json::to_value(look).unwrap_or_default();
    seen
}

/// What is on the desktop of the dock's monitor.
fn desktop(app: &AppHandle) -> Option<wallpaper::Desktop> {
    let monitor = app
        .get_webview_window("dock")
        .and_then(|window| pick_monitor(&window));
    win::desktop(monitor.map(|m| {
        let (at, size) = (m.position(), m.size());
        (
            at.x,
            at.y,
            at.x + size.width as i32,
            at.y + size.height as i32,
        )
    }))
}

/// The desktop behind the preview in Settings: a small copy of the picture, or
/// its plain colour. It is only shown there; it never leaves the PC.
#[tauri::command]
pub(crate) async fn desktop_picture(app: AppHandle) -> Option<String> {
    util::blocking(move || match desktop(&app)? {
        wallpaper::Desktop::Picture(path) => {
            let copy = wallpaper::copy(&path)?;
            let copy = base64::engine::general_purpose::STANDARD.encode(copy);
            Some(format!("url(data:image/jpeg;base64,{copy})"))
        }
        wallpaper::Desktop::Plain([r, g, b]) => Some(format!(
            "linear-gradient(rgb({r} {g} {b}), rgb({r} {g} {b}))"
        )),
    })
    .await
    .ok()
    .flatten()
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

/// Whether the display is on, as last reported by Windows. The dock reads this
/// once at start; changes arrive as display-off and display-on.
#[tauri::command]
pub(crate) fn display_on() -> bool {
    #[cfg(windows)]
    {
        win::system_events::DISPLAY_ON.load(Ordering::Relaxed)
    }
    #[cfg(not(windows))]
    {
        true
    }
}
