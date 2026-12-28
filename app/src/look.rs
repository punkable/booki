//! What Booki needs to know to look like the rest of Windows.
use super::*;
use crate::bar::World;
use wallpaper::Wallpaper;

/// What Windows answers at once: light or dark, its accent, how big the text is.
pub(crate) fn plain() -> World {
    #[cfg(not(windows))]
    return World::default();
    #[cfg(windows)]
    let now = win::platform::capabilities();
    #[cfg(windows)]
    World {
        accent: now.accent,
        apps_light: now.apps_light,
        transparency: now.transparency,
        host_blur: win::platform::host_blur(),
        animations: now.animations,
        high_contrast: now.high_contrast,
        text_scale: now.text_scale as f32,
        ..Default::default()
    }
}

/// Everything the colours depend on outside Booki: Windows' own settings and the
/// desktop picture under the dock.
pub(crate) fn surroundings() -> World {
    let mut seen = plain();
    let desktop = desktop();
    // Its file and when it was written: Windows keeps the name for another one.
    if let Some(wallpaper::Desktop::Picture(path)) = &desktop {
        let when = std::fs::metadata(path)
            .and_then(|file| file.modified())
            .ok();
        let when = when.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
        let when = when.map_or(0, |at| at.as_secs());
        seen.desktop = Some(format!("{path}|{when}"));
    }
    seen.wallpaper = match (&desktop, &seen.desktop) {
        (Some(desktop), Some(of)) => remembered(of, || wallpaper::seen(desktop)),
        (Some(desktop), None) => wallpaper::seen(desktop),
        _ => None,
    };
    seen
}

/// The colours of a picture are looked for once, not at each start nor each
/// time Windows says that something changed: opening it takes far longer than
/// all the rest.
fn remembered(of: &str, look: impl FnOnce() -> Option<Wallpaper>) -> Option<Wallpaper> {
    static LAST: Mutex<Option<(String, Option<Wallpaper>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let file = config::config_dir().join("wallpaper.json");
    if last.is_none() {
        let kept = std::fs::read(&file).ok();
        *last = kept.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    }
    if let Some((_, known)) = last.as_ref().filter(|(one, _)| one == of) {
        return known.clone();
    }
    let kept = (of.to_string(), look());
    if kept.1.is_some() {
        if let Ok(bytes) = serde_json::to_vec(&kept) {
            let _ = snapshot::write_bytes(&file, &bytes);
        }
    }
    let now = kept.1.clone();
    *last = Some(kept);
    now
}

/// What is on the desktop of the dock's monitor.
fn desktop() -> Option<wallpaper::Desktop> {
    let monitor = pick_monitor();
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

/// Windows said that some setting changed. It says so for a great many things,
/// so the bar only hears of it, once and with the answer, when what it is
/// painted with is different.
#[cfg(windows)]
pub(crate) fn settings_moved() {
    static ANNOUNCED: Mutex<Option<World>> = Mutex::new(None);
    let now = surroundings();
    let mut last = ANNOUNCED.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref() != Some(&now) {
        bar::hear(bar::News::World(Box::new(now.clone())));
        *last = Some(now);
    }
}
