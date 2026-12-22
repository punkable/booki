//! The open windows, for the running dots and the window pickers. Windows
//! announces every window and title change on the PC; this looks once per burst
//! and tells the dock only when the list is another.
use crate::win::{self, WindowInfo};
use serde::Serialize;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

static WAKE: OnceLock<Mutex<Sender<()>>> = OnceLock::new();
/// At most one look per this long: a terminal can change its title many times
/// a second.
const BURST: Duration = Duration::from_millis(900);

#[derive(Serialize, Clone)]
struct Windows {
    windows: Vec<WindowInfo>,
}

pub(crate) fn refresh() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.lock().map(|tx| tx.send(()));
    }
}

pub(crate) fn start(app: &AppHandle) {
    let (tx, rx) = channel();
    if WAKE.set(Mutex::new(tx)).is_err() {
        return;
    }
    let app = app.clone();
    #[cfg(windows)]
    let dock = app
        .get_webview_window("dock")
        .and_then(|dock| dock.hwnd().ok())
        .map_or(0, |hwnd| hwnd.0 as isize);
    std::thread::spawn(move || {
        let mut last: Option<Vec<WindowInfo>> = None;
        loop {
            #[cfg(windows)]
            let announced = win::system_events::WINDOWS.load(std::sync::atomic::Ordering::Relaxed);
            #[cfg(not(windows))]
            let announced = false;
            let recovery = Duration::from_secs(if announced { 30 } else { 5 });
            if rx.recv_timeout(recovery) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            // A tucked dock shows no dots; it asks for the list as it comes out.
            #[cfg(windows)]
            let shown = win::window_visible(dock);
            #[cfg(not(windows))]
            let shown = app
                .get_webview_window("dock")
                .is_some_and(|dock| dock.is_visible().unwrap_or(false));
            if shown {
                let windows = win::list_windows();
                if last.as_ref() != Some(&windows) {
                    let _ = app.emit(
                        "booki://windows-changed",
                        Windows {
                            windows: windows.clone(),
                        },
                    );
                    last = Some(windows);
                }
            } else {
                last = None;
            }
            std::thread::sleep(BURST);
            // Everything announced meanwhile is one more look, not many.
            let more = rx.try_iter().count() > 0;
            if more {
                refresh();
            }
        }
    });
}
