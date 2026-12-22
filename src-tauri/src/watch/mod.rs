//! Background watchers. Each one owns a thread, turns something Windows does
//! not announce into an event the windows can act on, and sleeps as long as it
//! can: longer when its feature is off, longer still while the display is off.
pub(crate) mod screen;

#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod cursor;
#[cfg(windows)]
mod foreground;
#[cfg(windows)]
mod taskbar;

/// Nothing Booki draws can be seen while the display is off.
#[cfg(windows)]
pub(super) const DISPLAY_OFF_MS: u64 = 1000;

#[cfg(windows)]
pub(super) fn display_on() -> bool {
    crate::win::system_events::DISPLAY_ON.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(windows)]
pub(crate) fn start(app: &tauri::AppHandle, dock: &tauri::WebviewWindow) {
    let (handle, window) = (app.clone(), dock.clone());
    std::thread::spawn(move || foreground::run(handle, window));
    std::thread::spawn(clipboard::run);
    cursor::start(app, dock);
    let handle = app.clone();
    std::thread::spawn(move || taskbar::run(handle));
}
