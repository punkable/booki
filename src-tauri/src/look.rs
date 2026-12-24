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
    let desktop = desktop(app);
    // Its file and when it was written: Windows keeps the name for another one.
    if let Some(wallpaper::Desktop::Picture(path)) = &desktop {
        let when = std::fs::metadata(path)
            .and_then(|file| file.modified())
            .ok();
        let when = when.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
        seen["desktop"] = format!("{path}|{}", when.map_or(0, |at| at.as_secs())).into();
    }
    let look = desktop.and_then(|desktop| wallpaper::seen(&desktop));
    seen["wallpaper"] = serde_json::to_value(look).unwrap_or_default();
    seen
}

/// What is on the desktop of the dock's monitor.
fn desktop(app: &AppHandle) -> Option<wallpaper::Desktop> {
    let monitor = pick_monitor(app);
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
pub(crate) async fn platform_capabilities(app: AppHandle) -> serde_json::Value {
    util::blocking(move || surroundings(&app))
        .await
        .unwrap_or_default()
}
