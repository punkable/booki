//! What is in front: the desktop, a window over the dock's place, a maximized
//! or fullscreen app, a capture tool. Looked at when Windows says that it
//! changed, and a few times a second for what it does not say: a film that
//! takes the screen in the same window, the pointer that reaches for a tucked
//! dock. The windows decide what to do with it.
use super::screen::{away_from, Scene, Screen, Settled, SCENE};
use super::{display_on, rest, DISPLAY_OFF_MS};
use crate::bar::{self, News};
use crate::{approach::Approach, config, win, DOCK_HOME_RECT, FULLSCREEN_BLACKOUT};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(300);
/// With nobody at the PC for this long there is little to see, and Windows says
/// when a hand is back: it is only looked at now and then.
const STILL: Duration = Duration::from_secs(4);
const SELDOM: Duration = Duration::from_secs(2);
/// What was just seen is looked at once more before it counts.
const SURE: Duration = Duration::from_millis(100);
/// The pointer is looked at this often while pushing the edge brings the dock,
/// and only then.
const EDGE: Duration = Duration::from_millis(90);

/// Some apps create their own topmost window after Booki and can slide above
/// the dock or the notch. Only a window that is on screen is lifted, so a
/// hidden one never wakes DWM.
fn keep_on_top(windows: &[isize]) {
    for &hwnd in windows.iter().filter(|&&hwnd| win::window_visible(hwnd)) {
        win::raise_topmost(hwnd);
    }
}

pub(super) fn run() {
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
    // Two looks at the edge, so a fast swipe-by can't trigger it, and once per
    // push.
    let mut edge_streak: u8 = 0;
    let mut pushed_at: Option<Instant> = None;
    let mut looked = Instant::now();
    loop {
        if !display_on() {
            std::thread::sleep(Duration::from_millis(DISPLAY_OFF_MS));
            continue;
        }
        let unsure = occluded.doubts() || fullscreen.doubts() || desktop.doubts() || away.doubts();
        let asleep = !crate::dock_window::is_out() && !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed);
        let edge = (asleep && config::snapshot().notch_trigger == "hover")
            .then(crate::dock_window::anchor);
        if !unsure && win::idle_for() > STILL && win::system_events::tell_when_touched() {
            edge_streak = 0;
            rest(SELDOM);
        }
        let wait = if unsure { SURE } else { LOOK }.saturating_sub(looked.elapsed());
        // The pointer pressed against the dock's edge reveals a tucked dock.
        if let Some(dock) = edge {
            if win::cursor_at_edge(&config::snapshot().edge, dock) {
                edge_streak = edge_streak.saturating_add(1);
            } else {
                edge_streak = 0;
            }
            let again = pushed_at.is_none_or(|at| at.elapsed() > Duration::from_millis(1800));
            if edge_streak >= 2 && again {
                pushed_at = Some(Instant::now());
                crate::bar::call(crate::bar::Call::Beckon { pushed: true });
            }
            if !rest(wait.min(EDGE)) && wait > EDGE {
                continue;
            }
        } else {
            edge_streak = 0;
            rest(wait);
        }
        looked = Instant::now();
        tick = tick.wrapping_add(1);
        // From here on only Windows is asked about them, never the UI thread.
        let dock_hwnd = crate::dock_window::anchor();
        let notch_hwnd = crate::bar::notch_window();
        // Shared, not copied: a change in Settings counts at the next look.
        let cfg = config::snapshot();
        let capturing = cfg.capture_visible && win::foreground_is_capture();
        if capturing != capture_last {
            capture_last = capturing;
            bar::hear(News::Still(capturing));
        }
        // Never lift Booki over a fullscreen game or movie.
        if tick.is_multiple_of(10)
            && !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed)
            && !capturing
            && !win::is_fullscreen_on(dock_hwnd)
        {
            // Nor over who listens: a pill in the notch's place is seen whole.
            if crate::make_room::lift() == 0 {
                crate::bar::raise();
                keep_on_top(&[notch_hwnd]);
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
            bar::hear(News::Scene(scene));
        }
        let notch = win::window_visible(notch_hwnd);
        if !capturing && !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
            neighbours.look(dock_hwnd, &cfg.edge);
        }
        // A video, a game or an editor in front: the title changes with every
        // page, so it is looked at once a second.
        if !notch {
            place_last = "";
        } else if tick.is_multiple_of(3) {
            let place = win::foreground_place(notch_hwnd);
            if place != place_last {
                place_last = place;
                bar::hear(News::Place(place));
            }
        }
        // The notch steps back while an app owns its screen and returns when
        // the pointer nears it. Only measured while the notch is on duty.
        if cfg.notch_visibility != "always" {
            if notch {
                if let Some(v) = screen.update(Screen::on(notch_hwnd)) {
                    bar::hear(News::Screen(v));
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
                    bar::hear(News::Near(near));
                }
            } else {
                // The notch forgets the pointer when it hides.
                near_last = false;
            }
        }
    }
}
