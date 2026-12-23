//! Room for the small windows other programs put where Booki lives: a
//! dictation pill, a recorder, a floating player. The notch slides along its
//! edge until neither covers the other, the dock steps inward, and both go
//! back when the other one leaves. Any program counts; none is known by name.
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

/// left, top, right, bottom in physical pixels.
pub(crate) type Rect = (i32, i32, i32, i32);

/// How far the notch is from its own place, and the dock, inward, from its.
static NOTCH_STEP: Mutex<(i32, i32)> = Mutex::new((0, 0));
static DOCK_STEP: AtomicI32 = AtomicI32::new(0);

pub(crate) fn notch_step() -> (i32, i32) {
    *NOTCH_STEP.lock().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn dock_step() -> i32 {
    DOCK_STEP.load(Ordering::Relaxed)
}
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn set_notch_step(step: (i32, i32)) {
    *NOTCH_STEP.lock().unwrap_or_else(|e| e.into_inner()) = step;
}
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn set_dock_step(step: i32) {
    DOCK_STEP.store(step, Ordering::Relaxed);
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// A box moved inward from `edge`.
fn inward(edge: &str, step: i32) -> (i32, i32) {
    match edge {
        "top" => (0, step),
        "left" => (step, 0),
        "right" => (-step, 0),
        _ => (0, -step),
    }
}
fn moved(r: Rect, (dx, dy): (i32, i32)) -> Rect {
    (r.0 + dx, r.1 + dy, r.2 + dx, r.3 + dy)
}

/// The shortest way along the edge that leaves `pill` clear of every window
/// and inside `screen`. (0, 0) when it is already clear, or nothing would do.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn beside(
    pill: Rect,
    screen: Rect,
    others: &[Rect],
    edge: &str,
    gap: i32,
) -> (i32, i32) {
    if !others.iter().any(|&other| overlaps(pill, other)) {
        return (0, 0);
    }
    let vertical = edge == "left" || edge == "right";
    let step = |by: i32| if vertical { (0, by) } else { (by, 0) };
    others
        .iter()
        .flat_map(|other| {
            if vertical {
                [other.1 - gap - pill.3, other.3 + gap - pill.1]
            } else {
                [other.0 - gap - pill.2, other.2 + gap - pill.0]
            }
        })
        .filter(|&by| {
            let there = moved(pill, step(by));
            there.0 >= screen.0
                && there.1 >= screen.1
                && there.2 <= screen.2
                && there.3 <= screen.3
                && !others.iter().any(|&other| overlaps(there, other))
        })
        .min_by_key(|by| by.abs())
        .map_or((0, 0), step)
}

/// How far inward the dock goes to clear those windows. Past `most` it stays:
/// a dock in the middle of the screen would be worse than the overlap.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn above(bar: Rect, others: &[Rect], edge: &str, gap: i32, most: i32) -> i32 {
    let mut step = 0;
    // Clearing one can run into the next one up.
    for _ in 0..=others.len() {
        let there = moved(bar, inward(edge, step));
        let Some(other) = others.iter().find(|&&other| overlaps(there, other)) else {
            return if step <= most { step } else { 0 };
        };
        step = match edge {
            "top" => other.3 + gap - bar.1,
            "left" => other.2 + gap - bar.0,
            "right" => bar.2 - other.0 + gap,
            _ => bar.3 - other.1 + gap,
        };
    }
    0
}

/// The place of the painted pill inside the notch's window, which is larger
/// than what it paints: 160 px along the edge and 44 px from it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn pill_in(window: Rect, edge: &str, scale: f64) -> Rect {
    let px = |css: f64| (css * scale).round() as i32;
    let (cx, cy) = ((window.0 + window.2) / 2, (window.1 + window.3) / 2);
    let (half, deep) = (px(80.0), px(44.0));
    match edge {
        "top" => (cx - half, window.1, cx + half, window.1 + deep),
        "left" => (window.0, cy - half, window.0 + deep, cy + half),
        "right" => (window.2 - deep, cy - half, window.2, cy + half),
        _ => (cx - half, window.3 - deep, cx + half, window.3),
    }
}

#[cfg(windows)]
pub(crate) use watching::Neighbours;

#[cfg(windows)]
mod watching {
    use super::*;
    use crate::watch::screen::Settled;
    use crate::{win, DOCK_HOME_RECT, HIT_RECTS};

    const GAP: f64 = 10.0;
    const MOST: f64 = 220.0;

    /// Looks for those windows and moves what is in their way.
    #[derive(Default)]
    pub(crate) struct Neighbours {
        notch: Settled<(i32, i32)>,
        dock: Settled<i32>,
    }

    impl Neighbours {
        /// `busy`: the pointer is on the notch; it must not run from it.
        pub fn notch(&mut self, hwnd: isize, edge: &str, busy: bool) {
            let step = notch_step();
            let Some(now) = win::window_rect(hwnd) else {
                return;
            };
            if busy {
                return;
            }
            let scale = win::window_scale(hwnd);
            let pill = pill_in(moved(now, (-step.0, -step.1)), edge, scale);
            let want = beside(
                pill,
                win::screen_rect(hwnd),
                &win::small_windows_over(widened(pill), hwnd),
                edge,
                (GAP * scale).round() as i32,
            );
            if let Some(next) = self.notch.update(want) {
                set_notch_step(next);
                if crate::bar::here() {
                    crate::bar::place_again();
                } else {
                    win::slide_window(hwnd, next.0 - step.0, next.1 - step.1);
                }
            }
        }

        pub fn dock(&mut self, hwnd: isize, edge: &str) {
            let step = dock_step();
            if crate::bar::here() {
                // Not under someone's hand.
                if win::cursor_near_window(hwnd, 0) {
                    return;
                }
            } else {
                let (rects, all) = &*HIT_RECTS.lock().unwrap_or_else(|e| e.into_inner());
                if win::cursor_in_rects(hwnd, rects, *all) != Some(false) {
                    return;
                }
            }
            let home = *DOCK_HOME_RECT.lock().unwrap_or_else(|e| e.into_inner());
            let scale = win::window_scale(hwnd);
            // The recorded place carries the step it already took.
            let back = inward(edge, step);
            let bar = moved(home, (-back.0, -back.1));
            let most = (MOST * scale).round() as i32;
            let around = (bar.0 - most, bar.1 - most, bar.2 + most, bar.3 + most);
            let want = above(
                bar,
                &win::small_windows_over(around, hwnd),
                edge,
                (GAP * scale).round() as i32,
                most,
            );
            if let Some(next) = self.dock.update(want) {
                set_dock_step(next);
                let by = inward(edge, next - step);
                *DOCK_HOME_RECT.lock().unwrap_or_else(|e| e.into_inner()) = moved(home, by);
                if crate::bar::here() {
                    crate::bar::place_again();
                } else {
                    win::slide_window(hwnd, by.0, by.1);
                }
            }
        }
    }

    /// Two small windows can sit side by side: the free place beside the first
    /// one may be the second one's.
    fn widened(pill: Rect) -> Rect {
        let (w, h) = (pill.2 - pill.0, pill.3 - pill.1);
        (
            pill.0 - 4 * w,
            pill.1 - 4 * h,
            pill.2 + 4 * w,
            pill.3 + 4 * h,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: Rect = (0, 0, 1920, 1040);
    const PILL: Rect = (880, 996, 1040, 1040);

    #[test]
    fn the_notch_slides_to_the_nearest_free_side_and_comes_back() {
        // A dictation pill in the middle, just above the taskbar.
        let pill = (874, 990, 1046, 1026);
        assert_eq!(beside(PILL, SCREEN, &[pill], "bottom", 10), (-176, 0));
        assert_eq!(
            beside(PILL, SCREEN, &[(900, 990, 1100, 1026)], "bottom", 10),
            (-150, 0)
        );
        assert_eq!(beside(PILL, SCREEN, &[], "bottom", 10), (0, 0));
        assert_eq!(
            beside(PILL, SCREEN, &[(100, 100, 300, 200)], "bottom", 10),
            (0, 0)
        );
        // The near side is taken by another one.
        let second = (700, 990, 860, 1026);
        assert_eq!(
            beside(PILL, SCREEN, &[pill, second], "bottom", 10),
            (176, 0)
        );
        // Nowhere to go: it stays instead of leaving the screen.
        assert_eq!(
            beside(PILL, SCREEN, &[(0, 980, 1920, 1040)], "bottom", 10),
            (0, 0)
        );
        // On a side edge it moves up or down.
        let side = pill_in((0, 440, 40, 596), "left", 1.0);
        assert_eq!(beside(side, SCREEN, &[(0, 500, 60, 560)], "left", 10).0, 0);
        assert_ne!(beside(side, SCREEN, &[(0, 500, 60, 560)], "left", 10).1, 0);
    }

    #[test]
    fn the_dock_steps_inward_past_everything_in_its_way() {
        let bar = (600, 960, 1320, 1030);
        assert_eq!(above(bar, &[(874, 990, 1046, 1026)], "bottom", 10, 220), 50);
        // Stepping over the first one meets a second one.
        assert_eq!(
            above(
                bar,
                &[(874, 990, 1046, 1026), (700, 900, 800, 940)],
                "bottom",
                10,
                220
            ),
            140
        );
        assert_eq!(above(bar, &[(874, 700, 1046, 1026)], "bottom", 10, 220), 0);
        assert_eq!(above(bar, &[], "bottom", 10, 220), 0);
        assert_eq!(
            above((600, 10, 1320, 80), &[(900, 0, 1000, 30)], "top", 10, 220),
            30
        );
    }
}
