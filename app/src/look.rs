//! What Booki needs to know to look like the rest of Windows.
use super::*;
use serde_json::{json, Value};

/// What Windows answers at once: light or dark, its accent, how big the text is.
pub(crate) fn plain_surroundings() -> Value {
    #[cfg(windows)]
    return json!(win::platform::capabilities());
    #[cfg(not(windows))]
    json!({ "animations": true, "transparency": true, "textScale": 100 })
}

/// Everything the colours depend on outside Booki: Windows' own settings and the
/// desktop picture under the dock.
fn surroundings(app: &AppHandle) -> Value {
    let mut seen = plain_surroundings();
    let desktop = desktop(app);
    // Its file and when it was written: Windows keeps the name for another one.
    if let Some(wallpaper::Desktop::Picture(path)) = &desktop {
        let when = std::fs::metadata(path)
            .and_then(|file| file.modified())
            .ok();
        let when = when.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
        seen["desktop"] = format!("{path}|{}", when.map_or(0, |at| at.as_secs())).into();
    }
    let of = seen["desktop"].as_str().map(str::to_string);
    seen["wallpaper"] = match (&desktop, of) {
        (Some(desktop), Some(of)) => remembered(&of, || wallpaper::seen(desktop)),
        (Some(desktop), None) => wallpaper::seen(desktop).map_or(Value::Null, |look| json!(look)),
        _ => Value::Null,
    };
    seen
}

/// The colours of a picture are looked for once, not at each start nor each
/// time Windows says that something changed: opening it takes far longer than
/// all the rest.
fn remembered(of: &str, look: impl FnOnce() -> Option<wallpaper::Wallpaper>) -> Value {
    static LAST: Mutex<Option<(String, Value)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let file = config::config_dir().join("wallpaper.json");
    if last.is_none() {
        let kept = std::fs::read(&file).ok();
        *last = kept.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    }
    if let Some((_, known)) = last.as_ref().filter(|(one, _)| one == of) {
        return known.clone();
    }
    let now = look().map_or(Value::Null, |look| json!(look));
    let kept = (of.to_string(), now.clone());
    if !now.is_null() {
        if let Ok(bytes) = serde_json::to_vec(&kept) {
            let _ = snapshot::write_bytes(&file, &bytes);
        }
    }
    *last = Some(kept);
    now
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
static ANNOUNCED: Mutex<Option<Value>> = Mutex::new(None);

/// Windows said that some setting changed. It says so for a great many things,
/// so the bar only hears of it, once and with the answer, when what it is
/// painted with is different.
#[cfg(windows)]
pub(crate) fn settings_moved(app: &AppHandle) {
    let now = surroundings(app);
    let mut last = ANNOUNCED.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref() != Some(&now) {
        let _ = app.emit("booki://preferences-changed", now.clone());
        *last = Some(now);
    }
}
pub(crate) async fn platform_capabilities(app: AppHandle) -> Value {
    util::blocking(move || surroundings(&app))
        .await
        .unwrap_or_default()
}
