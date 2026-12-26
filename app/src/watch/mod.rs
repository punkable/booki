//! Background watchers. Each one owns a thread, turns something Windows does
//! not announce into an event the windows can act on, and sleeps as long as it
//! can: longer when its feature is off, longer still while the display is off.
pub(crate) mod screen;

#[cfg(windows)]
mod clipboard;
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

/// Windows said that something is in front, was moved or was minimized.
#[cfg(windows)]
static STIRRED: (std::sync::Mutex<bool>, std::sync::Condvar) =
    (std::sync::Mutex::new(false), std::sync::Condvar::new());

/// Look now, and not at the next turn.
#[cfg(windows)]
pub(crate) fn stir() {
    *STIRRED.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
    STIRRED.1.notify_one();
}

/// Sleep this long, or until something stirs. Whether it did.
#[cfg(windows)]
pub(super) fn rest(long: std::time::Duration) -> bool {
    let stirred = STIRRED.0.lock().unwrap_or_else(|e| e.into_inner());
    let (mut stirred, _) = STIRRED
        .1
        .wait_timeout_while(stirred, long, |stirred| !*stirred)
        .unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *stirred)
}

#[cfg(windows)]
pub(crate) fn start() {
    std::thread::spawn(foreground::run);
    std::thread::spawn(clipboard::run);
    std::thread::spawn(taskbar::run);
}
