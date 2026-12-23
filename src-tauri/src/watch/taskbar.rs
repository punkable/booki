//! Work-area self-heal: some setups change the usable screen space
//! without any window-resize/monitor-change event reaching us — the
//! big ones being Windows' "Automatically hide the taskbar" toggle
//! (grows/shrinks rcWork) and the temporary reveal of an auto-hidden
//! bar (rcWork stays full-screen; only the tray HWND moves). Re-
//! checking here means the dock and notch always sit at the CURRENT
//! edge — above a revealed taskbar, flush to the screen when it
//! hides again. Purely position (never size), so it can't fight the
//! stage window's fixed-size contract.
//!
//! Drop settle: rising with a revealed bar is immediate (so Booki
//! never sits under it), but dropping back to the screen edge waits
//! `taskbar_settle_ms` and holds while the cursor is over the dock
//! or notch — otherwise the bar vanishes before you can use it.
use crate::dock_window::{pick_monitor, position_dock};
use crate::notch_window::position_notch;
use crate::{config, win, DISPLAYS, FULLSCREEN_BLACKOUT};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};

pub(super) fn run(handle: AppHandle) {
    let mut last_seen: Option<(i32, i32, i32, i32)> = None;
    let mut last_applied: Option<(i32, i32, i32, i32)> = None;
    // When Some, waiting to apply a "drop" (taskbar hid again).
    let mut pending_drop: Option<(std::time::Instant, (i32, i32, i32, i32))> = None;
    let mut cfg = config::snapshot();
    let mut cfg_tick: u8 = 0;

    /// True when `next` means the dock must move inward
    /// (taskbar revealed on this edge).
    fn is_rise(prev: (i32, i32, i32, i32), next: (i32, i32, i32, i32), edge: &str) -> bool {
        match edge {
            "top" => next.1 > prev.1,
            "left" => next.0 > prev.0,
            "right" => next.0 + next.2 < prev.0 + prev.2,
            _ => next.1 + next.3 < prev.1 + prev.3,
        }
    }

    let hwnd_of = |label: &str| {
        handle
            .get_webview_window(label)
            .and_then(|window| window.hwnd().ok())
            .map_or(0, |hwnd| hwnd.0 as isize)
    };
    let windows = [hwnd_of("dock"), hwnd_of("notch")];
    let cursor_over = |hwnd: isize| win::cursor_near_window(hwnd, 0);
    // The dock's display, asked again only when it can be another: Tauri
    // answers from the UI thread, and this can look 12 times a second.
    let mut middle: Option<(i32, i32)> = None;
    let mut middle_for: Option<(u32, std::sync::Arc<config::Config>)> = None;

    loop {
        // The 80ms cadence exists to catch an auto-hiding
        // taskbar sliding in and out without rcWork ever
        // changing. That only matters when the user actually
        // asked the dock to follow it: with taskbar_follow
        // off there is nothing to react to quickly, yet this
        // still woke up 12.5 times a second forever. Checking
        // the setting first drops those users to the 1200ms
        // idle cadence — and while blacked out for a
        // fullscreen app, nothing needs repositioning at all.
        let blackout = FULLSCREEN_BLACKOUT.load(Ordering::Relaxed);
        let watching_taskbar = !blackout && cfg.taskbar_follow && win::taskbar_autohide();
        std::thread::sleep(std::time::Duration::from_millis(
            if watching_taskbar || pending_drop.is_some() {
                80
            } else {
                1200
            },
        ));
        let Some(dock) = handle.get_webview_window("dock") else {
            continue;
        };
        cfg_tick = cfg_tick.wrapping_add(1);
        let cfg_every = if watching_taskbar || pending_drop.is_some() {
            8
        } else {
            5
        };
        if cfg_tick.is_multiple_of(cfg_every) {
            cfg = config::snapshot();
        }
        if blackout {
            // A fullscreen game/video owns the screen; both
            // windows are hidden, so skip the monitor and
            // work-area queries entirely this tick.
            continue;
        }
        let displays = DISPLAYS.load(Ordering::Relaxed);
        let known = middle_for
            .as_ref()
            .is_some_and(|(seen, by)| *seen == displays && std::sync::Arc::ptr_eq(by, &cfg));
        if !known {
            middle = pick_monitor(&dock).map(|monitor| {
                let (at, size) = (monitor.position(), monitor.size());
                (at.x + size.width as i32 / 2, at.y + size.height as i32 / 2)
            });
            middle_for = Some((displays, cfg.clone()));
        }
        let Some(area) = middle.and_then(|(x, y)| win::work_area_ex(x, y, cfg.taskbar_follow))
        else {
            middle_for = None;
            continue;
        };

        let notch = handle.get_webview_window("notch");
        let apply = |dock: &tauri::WebviewWindow, edge: &str| {
            let _ = position_dock(dock, edge);
            if let Some(ref n) = notch {
                let _ = position_notch(n, edge);
            }
        };

        // First observation: establish baseline, don't jump.
        if last_seen.is_none() {
            last_seen = Some(area);
            last_applied = Some(area);
            continue;
        }

        let edge = cfg.edge.as_str();
        let hovering = cfg.taskbar_hold_while_hover && windows.into_iter().any(cursor_over);

        if last_seen != Some(area) {
            let prev = last_seen.unwrap_or(area);
            last_seen = Some(area);

            if !cfg.taskbar_follow {
                pending_drop = None;
                if last_applied != Some(area) {
                    apply(&dock, edge);
                    last_applied = Some(area);
                }
                continue;
            }

            let rising = is_rise(prev, area, edge)
                || last_applied
                    .map(|a| is_rise(a, area, edge))
                    .unwrap_or(false);
            if rising {
                // Taskbar revealed → climb immediately.
                pending_drop = None;
                apply(&dock, edge);
                last_applied = Some(area);
                continue;
            }

            if last_applied != Some(area) {
                // Taskbar tucked (or other shrink of inset):
                // delay the drop so the notch stays reachable.
                let settle = cfg.taskbar_settle_ms.clamp(0, 5000);
                if settle == 0 {
                    pending_drop = None;
                    apply(&dock, edge);
                    last_applied = Some(area);
                } else {
                    pending_drop = Some((
                        std::time::Instant::now() + std::time::Duration::from_millis(settle as u64),
                        area,
                    ));
                }
            }
        }

        // Hold while hovering Booki: keep the raised seat and
        // push the settle deadline out so the user can click.
        if hovering {
            if let Some((_, pending_area)) = pending_drop {
                let settle = cfg.taskbar_settle_ms.clamp(0, 5000);
                pending_drop = Some((
                    std::time::Instant::now() + std::time::Duration::from_millis(settle as u64),
                    pending_area,
                ));
            }
            continue;
        }

        if let Some((deadline, pending_area)) = pending_drop {
            if std::time::Instant::now() >= deadline {
                apply(&dock, edge);
                last_applied = Some(pending_area);
                last_seen = Some(pending_area);
                pending_drop = None;
            }
        }
    }
}
