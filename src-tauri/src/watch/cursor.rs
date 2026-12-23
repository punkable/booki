//! Flips the dock and the notch between interactive and click-through against
//! the hit rects the frontend reports, and tells the dock when the pointer
//! enters or leaves its live regions (DOM enter/leave cannot see that once a
//! window ignores the mouse). One thread serves both windows and sleeps for
//! whichever wants the shortest interval.
use super::{display_on, DISPLAY_OFF_MS};
use crate::{win, HitRegions, CURSOR_RESYNC, HIT_RECTS, NOTCH_HIT_RECTS};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

struct Target {
    window: WebviewWindow,
    hwnd: isize,
    rects: &'static HitRegions,
    /// Only the dock reports enter/leave to the frontend.
    emits_inside: bool,
    last: Option<bool>,
}

impl Target {
    fn new(window: WebviewWindow, rects: &'static HitRegions, emits_inside: bool) -> Option<Self> {
        let hwnd = window.hwnd().map(|h| h.0 as isize).ok()?;
        (hwnd != 0).then_some(Self {
            window,
            hwnd,
            rects,
            emits_inside,
            last: None,
        })
    }

    /// Bring the window in line with the pointer; returns how soon to look again.
    fn look(&mut self, handle: &AppHandle) -> Option<u64> {
        let (rects, all) = self.rects.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(inside) = win::cursor_in_rects(self.hwnd, &rects, all) else {
            // Hidden: leave it interactive so the next reveal is usable
            // straight away, and let this one idle slowly.
            if self.last != Some(true) {
                let _ = self.window.set_ignore_cursor_events(false);
                self.last = Some(true);
            }
            return None;
        };
        if self.last != Some(inside) {
            // Tauri's own path applies the style with the proper frame refresh
            // on the window's thread; a raw SetWindowLongPtr left the window
            // half-applied and it could stop painting.
            let _ = self.window.set_ignore_cursor_events(!inside);
            self.last = Some(inside);
            if self.emits_inside {
                let _ = handle.emit("booki://cursor-inside", inside);
            }
        }
        // Snappy while the pointer is over Booki, lighter while the window is
        // click-through, and lighter still while it is nowhere near: it cannot
        // reach a hit area before the next look.
        Some(if inside {
            30
        } else if win::cursor_near_window(self.hwnd, 96) {
            80
        } else {
            180
        })
    }
}

fn targets(app: &AppHandle) -> Vec<Target> {
    let mut targets = Vec::new();
    if let Some(dock) = app.get_webview_window("dock") {
        targets.extend(Target::new(dock, &HIT_RECTS, true));
    }
    if let Some(notch) = app.get_webview_window("notch") {
        // Click-through until the frontend reports a pill rect, so its
        // transparent padding never steals a click from the app underneath.
        let _ = notch.set_ignore_cursor_events(true);
        targets.extend(Target::new(notch, &NOTCH_HIT_RECTS, false));
    }
    targets
}

pub(super) fn start(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut seen = crate::page::changes();
        let mut targets = targets(&handle);
        loop {
            // A page came or went, and its window with it.
            let changes = crate::page::changes();
            if changes != seen {
                seen = changes;
                targets = self::targets(&handle);
            }
            // A hidden dock or notch must never leave its material behind,
            // whichever path hid it.
            win::material::sync();
            if CURSOR_RESYNC.swap(false, Ordering::AcqRel) {
                targets.iter_mut().for_each(|t| t.last = None);
            }
            let next = targets.iter_mut().filter_map(|t| t.look(&handle)).min();
            std::thread::sleep(Duration::from_millis(match next {
                _ if !display_on() => DISPLAY_OFF_MS,
                Some(next) => next,
                // Nothing to look at: a page that comes waits this at most.
                None => 180,
            }));
        }
    });
}
