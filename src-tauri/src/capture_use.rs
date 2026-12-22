//! Which apps are using the microphone or the camera right now, for the notch.
//! Windows keeps that in its privacy settings and says when it changes, so
//! nothing is polled. Only names are read, never sound or image.
use serde::Serialize;
#[cfg(windows)]
use std::sync::Mutex;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub(crate) struct CaptureUse {
    pub microphone: Vec<String>,
    pub camera: Vec<String>,
}

/// Times are Windows FILETIMEs. An app cut off by a shutdown never gets its
/// end time written, so a use that began before this start of Windows is over.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn in_use(started: u64, ended: u64, booted: u64) -> bool {
    started != 0 && ended == 0 && started >= booted
}

/// Windows writes a program's path as a registry key name with `#` for `\`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn path_of_key(key: &str) -> String {
    key.replace('#', "\\")
}

#[cfg(windows)]
static NOW: Mutex<CaptureUse> = Mutex::new(CaptureUse {
    microphone: Vec::new(),
    camera: Vec::new(),
});

#[cfg(windows)]
pub(crate) fn start(app: &tauri::AppHandle) {
    use crate::{config, win};
    use tauri::Emitter;
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(watch) = win::capture::Watch::open() else {
            log::warn!("Microphone and camera use cannot be read on this PC");
            return;
        };
        loop {
            let wanted = config::snapshot()
                .notch_live
                .get("capture")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let now = if wanted {
                watch.read()
            } else {
                CaptureUse::default()
            };
            let changed = {
                let mut last = NOW.lock().unwrap_or_else(|e| e.into_inner());
                let changed = *last != now;
                *last = now.clone();
                changed
            };
            if changed {
                let _ = app.emit("booki://capture-use-changed", now);
            }
            // Several values change per use; one look covers them.
            watch.wait();
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    });
}

#[tauri::command]
pub(crate) fn capture_use() -> CaptureUse {
    #[cfg(windows)]
    {
        NOW.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    #[cfg(not(windows))]
    {
        CaptureUse::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_use_lasts_until_its_end_is_written_or_windows_restarts() {
        assert!(in_use(200, 0, 100));
        assert!(!in_use(200, 300, 100));
        assert!(!in_use(50, 0, 100), "left over from before the restart");
        assert!(!in_use(0, 0, 0), "never used");
    }

    #[test]
    fn keys_turn_back_into_paths() {
        assert_eq!(
            path_of_key("C:#Program Files#App#app.exe"),
            "C:\\Program Files\\App\\app.exe"
        );
    }
}
