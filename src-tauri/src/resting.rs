//! A window nobody sees gives its memory back. The dock spends most of its
//! life tucked away, and its page keeps caches for a next frame that is hours
//! off. Its scripts go on running: only what can be made again is let go.
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Hidden for less than this, it is about to come back.
const SETTLED: Duration = Duration::from_secs(30);
const WINDOWS: [&str; 2] = ["dock", "notch"];

static WAKE: Mutex<Option<Sender<()>>> = Mutex::new(None);

/// A window was shown or hidden.
pub(crate) fn changed() {
    if let Some(wake) = &*WAKE.lock().unwrap_or_else(|e| e.into_inner()) {
        let _ = wake.send(());
    }
}

#[derive(Default)]
struct Rest {
    hidden_since: Option<Instant>,
    resting: bool,
}

impl Rest {
    /// What to tell the window now: Some(true) to rest, Some(false) to wake.
    fn look(&mut self, visible: bool, now: Instant) -> Option<bool> {
        if visible {
            self.hidden_since = None;
            return std::mem::take(&mut self.resting).then_some(false);
        }
        let since = *self.hidden_since.get_or_insert(now);
        if self.resting || now.duration_since(since) < SETTLED {
            return None;
        }
        self.resting = true;
        Some(true)
    }

    /// When to look again by itself.
    fn due(&self, now: Instant) -> Option<Duration> {
        let since = self.hidden_since.filter(|_| !self.resting)?;
        Some((since + SETTLED).saturating_duration_since(now))
    }
}

pub(crate) fn start(app: &AppHandle) {
    let (wake, woken) = channel();
    *WAKE.lock().unwrap_or_else(|e| e.into_inner()) = Some(wake);
    let app = app.clone();
    std::thread::spawn(move || {
        let mut rests: HashMap<&str, Rest> = HashMap::new();
        loop {
            let now = Instant::now();
            for label in WINDOWS {
                let Some(window) = app.get_webview_window(label) else {
                    continue;
                };
                let visible = window.is_visible().unwrap_or(true);
                if label == "dock" {
                    crate::bar::shown(visible);
                }
                if let Some(rest) = rests.entry(label).or_default().look(visible, now) {
                    #[cfg(windows)]
                    crate::win::rest_webview(&window, rest);
                    #[cfg(not(windows))]
                    let _ = rest;
                }
            }
            let due = rests.values().filter_map(|rest| rest.due(now)).min();
            let gone = match due {
                Some(due) => {
                    woken.recv_timeout(due + Duration::from_millis(50))
                        == Err(RecvTimeoutError::Disconnected)
                }
                None => woken.recv().is_err(),
            };
            if gone {
                return;
            }
            while woken.try_recv().is_ok() {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_rests_after_a_while_hidden_and_wakes_when_shown() {
        let start = Instant::now();
        let after = |secs| start + Duration::from_secs(secs);
        let mut dock = Rest::default();
        assert_eq!(dock.look(true, start), None);
        assert_eq!(dock.due(start), None, "nothing to wait for while seen");
        assert_eq!(dock.look(false, after(1)), None);
        assert_eq!(dock.due(after(11)), Some(Duration::from_secs(20)));
        // A peek starts the count again.
        assert_eq!(dock.look(true, after(20)), None);
        assert_eq!(dock.look(false, after(21)), None);
        assert_eq!(dock.look(false, after(40)), None);
        assert_eq!(dock.look(false, after(51)), Some(true));
        assert_eq!(dock.look(false, after(90)), None);
        assert_eq!(dock.due(after(90)), None);
        assert_eq!(dock.look(true, after(100)), Some(false));
        assert_eq!(dock.look(true, after(101)), None);
    }

    #[test]
    fn every_window_starts_the_browser_the_same_way() {
        // One that asks for something else fails to open.
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let windows = conf["app"]["windows"].as_array().unwrap();
        assert_eq!(windows.len(), 2);
        for window in windows {
            assert_eq!(
                window["additionalBrowserArgs"],
                crate::settings_window::BROWSER_ARGS
            );
        }
    }
}
