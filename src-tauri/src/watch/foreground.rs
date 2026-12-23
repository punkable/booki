//! What is in front, looked at every 300 ms: the desktop, a window over the
//! dock's place, a maximized or fullscreen app, a capture tool, and the
//! pointer reaching for a tucked dock. The windows decide what to do with it.
use super::screen::{away_from, Scene, Screen, Settled, SCENE};
use super::{display_on, DISPLAY_OFF_MS};
use crate::{approach::Approach, config, win, DOCK_HOME_RECT, FULLSCREEN_BLACKOUT};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const LOOK_MS: u64 = 300;

fn hwnd_of(window: &WebviewWindow) -> isize {
    window.hwnd().map(|h| h.0 as isize).unwrap_or(0)
}

/// Some apps create their own topmost window after Booki and can slide above
/// the dock or the notch. Only a window that is on screen is lifted, so a
/// hidden one never wakes DWM.
fn keep_on_top(windows: &[isize]) {
    for &hwnd in windows.iter().filter(|&&hwnd| win::window_visible(hwnd)) {
        win::raise_topmost(hwnd);
    }
}

pub(super) fn run(handle: AppHandle, dock: WebviewWindow) {
    // From here on only Windows is asked about them, never the UI thread.
    let page_hwnd = hwnd_of(&dock);
    let notch_hwnd = handle
        .get_webview_window("notch")
        .map_or(0, |notch| hwnd_of(&notch));
    let mut occluded = Settled::<bool>::default();
    let mut fullscreen = Settled::<bool>::default();
    let mut desktop = Settled::<bool>::default();
    let mut away = Settled::<bool>::default();
    let mut scene = Scene::default();
    let mut screen = Settled::<Screen>::default();
    // Raw, so the notch answers an approach within one look.
    let mut near_last = false;
    let mut place_last = "";
    let mut approach = Approach::default();
    let mut capture_last = false;
    let (mut desk_last, mut desk_here) = (false, false);
    let mut neighbours = crate::make_room::Neighbours::default();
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
        let dock_hwnd = match crate::bar::window() {
            0 => page_hwnd,
            bar => bar,
        };
        // Shared, not copied: a change in Settings counts at the next look.
        let cfg = config::snapshot();
        let capturing = cfg.capture_visible && win::foreground_is_capture();
        if capturing != capture_last {
            capture_last = capturing;
            let _ = handle.emit("booki://capture-session", capturing);
        }
        // Never lift Booki over a fullscreen game or movie.
        if tick.is_multiple_of(10)
            && !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed)
            && !capturing
            && !win::is_fullscreen_on(dock_hwnd)
        {
            if crate::bar::here() {
                crate::bar::raise();
                keep_on_top(&[notch_hwnd]);
            } else {
                keep_on_top(&[if cfg.always_on_top { dock_hwnd } else { 0 }, notch_hwnd]);
            }
        }
        let before = scene;
        // The desktop clicked on another monitor is not this one's: whatever is
        // open here still is.
        let desk = win::desktop_foreground();
        if desk && !desk_last {
            desk_here = win::pointer_beside(dock_hwnd);
        }
        desk_last = desk;
        let desk = desk && desk_here;
        if let Some(v) = desktop.update(desk) {
            scene.desktop = v;
        }
        // "The user is in an app over the dock": smart auto-hide.
        if cfg.auto_hide_mode == "smart" && !capturing {
            let (l, t, r, b) = *DOCK_HOME_RECT.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(v) =
                occluded.update(!desk && win::foreground_occludes(l, t, r, b, dock_hwnd))
            {
                scene.occluded = v;
            }
        }
        // A fullscreen game, movie or presentation: get out of the way. Only
        // hide-in-fullscreen acts on it, so with that off the window scan is
        // skipped. Feeding `false` still sends the "ended" edge, so turning the
        // option off mid-game can't leave the dock blacked out.
        let full = cfg.hide_in_fullscreen && !capturing && win::is_fullscreen_on(dock_hwnd);
        if let Some(v) = fullscreen.update(full) {
            scene.fullscreen = v;
        }
        if let Some(v) = away.update(away_from(
            &cfg.hide_for_apps,
            win::foreground_exe,
            scene.away,
        )) {
            scene.away = v;
        }
        if scene != before {
            *SCENE.lock().unwrap_or_else(|e| e.into_inner()) = scene;
            let _ = handle.emit("booki://scene", scene);
        }
        let notch = win::window_visible(notch_hwnd);
        if !capturing && !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
            if notch {
                neighbours.notch(notch_hwnd, &cfg.edge, near_last);
            }
            if win::window_visible(dock_hwnd) {
                neighbours.dock(dock_hwnd, &cfg.edge);
            }
        }
        // A video, a game or an editor in front: the title changes with every
        // page, so it is looked at once a second.
        if !notch {
            place_last = "";
        } else if tick.is_multiple_of(3) {
            let place = win::foreground_place(notch_hwnd);
            if place != place_last {
                place_last = place;
                let _ = handle.emit("booki://place-changed", place);
            }
        }
        // The notch steps back while an app owns its screen and returns when
        // the pointer nears it. Only measured while the notch is on duty.
        if cfg.notch_visibility != "always" {
            if notch {
                if let Some(v) = screen.update(Screen::on(notch_hwnd)) {
                    let _ = handle.emit("booki://screen", v);
                }
                let predict = cfg
                    .notch_live
                    .get("predict")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                // From the tab one sees, not from its window, which is as wide
                // as the open card.
                let scale = win::window_scale(notch_hwnd);
                let pad = (28.0 * scale).round() as i32;
                let near = win::window_rect(notch_hwnd)
                    .map(|window| crate::make_room::pill_in(window, &cfg.edge, scale))
                    .and_then(win::cursor_from)
                    .is_some_and(|d| approach.near(d, pad, predict, Instant::now()))
                    || win::cursor_at_edge(&cfg.edge, notch_hwnd);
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
