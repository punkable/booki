//! What is in front, looked at every 300 ms: the desktop, a window over the
//! dock's place, a maximized or fullscreen app, a capture tool, and the
//! pointer reaching for a tucked dock. The windows decide what to do with it.
use super::screen::{Scene, Screen, Settled, SCENE};
use super::{display_on, DISPLAY_OFF_MS};
use crate::{approach::Approach, config, win, DOCK_HOME_RECT, FULLSCREEN_BLACKOUT};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const LOOK_MS: u64 = 300;

fn note(change: impl FnOnce(&mut Scene)) {
    change(&mut SCENE.lock().unwrap_or_else(|e| e.into_inner()));
}

fn hwnd_of(window: &WebviewWindow) -> isize {
    window.hwnd().map(|h| h.0 as isize).unwrap_or(0)
}

/// Some apps create their own topmost window after Booki and can slide above
/// the dock or the notch. Only a window that is on screen is lifted, so a
/// hidden one never wakes DWM.
fn keep_on_top(handle: &AppHandle, dock: &WebviewWindow, include_dock: bool) {
    if include_dock && dock.is_visible().unwrap_or(false) {
        win::raise_topmost(hwnd_of(dock));
    }
    if let Some(notch) = handle.get_webview_window("notch") {
        if notch.is_visible().unwrap_or(false) {
            win::raise_topmost(hwnd_of(&notch));
        }
    }
}

pub(super) fn run(handle: AppHandle, dock: WebviewWindow) {
    let dock_hwnd = hwnd_of(&dock);
    let mut occluded = Settled::<bool>::default();
    let mut fullscreen = Settled::<bool>::default();
    let mut desktop = Settled::<bool>::default();
    let mut screen = Settled::<Screen>::default();
    // Raw, so the notch answers an approach within one look.
    let mut near_last = false;
    let mut place_last = "";
    let mut approach = Approach::default();
    let mut capture_last = false;
    // The config is re-read every ~3 s, not on every look.
    let mut cfg = config::snapshot();
    let mut tick: u32 = 0;
    // Two looks at the edge, so a fast swipe-by can't trigger it, and a
    // cooldown so it fires once per push.
    let mut edge_streak: u8 = 0;
    let mut edge_cooldown: u8 = 0;
    loop {
        if !display_on() {
            std::thread::sleep(Duration::from_millis(DISPLAY_OFF_MS));
            continue;
        }
        std::thread::sleep(Duration::from_millis(LOOK_MS));
        tick = tick.wrapping_add(1);
        let capturing = cfg.capture_visible && win::foreground_is_capture();
        if capturing != capture_last {
            capture_last = capturing;
            let _ = handle.emit("booki://capture-session", capturing);
        }
        if tick % 10 == 0 {
            cfg = config::snapshot();
            // Never lift Booki over a fullscreen game or movie.
            if !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed)
                && !capturing
                && !win::is_fullscreen_on(dock_hwnd)
            {
                keep_on_top(&handle, &dock, cfg.always_on_top);
            }
        }
        if let Some(v) = desktop.update(win::desktop_foreground()) {
            note(|s| s.desktop = v);
            let _ = handle.emit("booki://desktop", v);
        }
        // "The user is in an app over the dock": smart auto-hide.
        if cfg.auto_hide_mode == "smart" && !capturing {
            let (l, t, r, b) = *DOCK_HOME_RECT.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(v) = occluded.update(win::foreground_occludes(l, t, r, b, dock_hwnd)) {
                note(|s| s.occluded = v);
                let _ = handle.emit("booki://occlusion", v);
            }
        }
        // A fullscreen game, movie or presentation: get out of the way. Only
        // hide-in-fullscreen acts on it, so with that off the window scan is
        // skipped. Feeding `false` still sends the "ended" edge, so turning the
        // option off mid-game can't leave the dock blacked out.
        let full = cfg.hide_in_fullscreen && !capturing && win::is_fullscreen_on(dock_hwnd);
        if let Some(v) = fullscreen.update(full) {
            note(|s| s.fullscreen = v);
            let _ = handle.emit("booki://fullscreen", v);
        }
        let notch = handle
            .get_webview_window("notch")
            .filter(|n| n.is_visible().unwrap_or(false));
        // A video, a game or an editor in front: the title changes with every
        // page, so it is looked at once a second.
        match &notch {
            Some(notch) if tick % 3 == 0 => {
                let place = win::foreground_place(hwnd_of(notch));
                if place != place_last {
                    place_last = place;
                    let _ = handle.emit("booki://place-changed", place);
                }
            }
            Some(_) => {}
            None => place_last = "",
        }
        // The notch steps back while an app owns its screen and returns when
        // the pointer nears it. Only measured while the notch is on duty.
        if cfg.notch_visibility != "always" {
            if let Some(notch) = notch {
                let hwnd = hwnd_of(&notch);
                if let Some(v) = screen.update(Screen::on(hwnd)) {
                    let _ = handle.emit("booki://screen", v);
                }
                let predict = cfg
                    .notch_live
                    .get("predict")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let pad = (40.0 * notch.scale_factor().unwrap_or(1.0)).round() as i32;
                let near = win::cursor_distance(hwnd)
                    .is_some_and(|d| approach.near(d, pad, predict, Instant::now()))
                    || win::cursor_at_edge(&cfg.edge, hwnd);
                if near != near_last {
                    near_last = near;
                    let _ = handle.emit("booki://notch-near", near);
                }
            } else {
                // The notch forgets the pointer when it hides.
                near_last = false;
            }
        }
        // The pointer pressed against the dock's edge reveals a tucked dock.
        if cfg.notch_trigger == "hover" {
            edge_cooldown = edge_cooldown.saturating_sub(1);
            if win::cursor_at_edge(&cfg.edge, dock_hwnd) {
                edge_streak = edge_streak.saturating_add(1);
            } else {
                edge_streak = 0;
            }
            if edge_streak >= 2 && edge_cooldown == 0 {
                edge_cooldown = 6; // ≈1.8 s between triggers
                let _ = handle.emit("booki://hot-edge", ());
            }
        }
    }
}
