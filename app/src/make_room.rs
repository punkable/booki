//! Room for who listens. A dictation pill lives where Booki does: at the
//! middle of an edge, above everything. The notch has one place and does not
//! leave it. The dock, when it is called while somebody dictates, comes out
//! over that pill, and goes back to its own place once nobody listens. A
//! window that is only there is not made room for: many leave theirs, with
//! nothing to be seen in it.
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

/// left, top, right, bottom in physical pixels.
pub(crate) type Rect = (i32, i32, i32, i32);

/// Where the dock is when nobody listens; none while there is no dock.
static HOME: Mutex<Option<Rect>> = Mutex::new(None);
/// How far from its place it has to be now, towards the middle.
static LIFT: AtomicI32 = AtomicI32::new(0);

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn set_home(home: Rect) {
    *HOME.lock().unwrap_or_else(|e| e.into_inner()) = Some(home);
}
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn lift() -> i32 {
    LIFT.load(Ordering::Relaxed)
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// A step inward from `edge`.
pub(crate) fn inward(edge: &str, step: i32) -> (i32, i32) {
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

/// How far inward the dock goes to be over those windows. What is seen of a
/// pill is far less than its window, and nobody tells how much: it never goes
/// further than a pill needs.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn over(bar: Rect, others: &[Rect], edge: &str, gap: i32, most: i32) -> i32 {
    let mut step = 0;
    // Clearing one can run into the next one up.
    for _ in 0..=others.len() {
        let there = moved(bar, inward(edge, step));
        let Some(other) = others.iter().find(|&&other| overlaps(there, other)) else {
            break;
        };
        step = match edge {
            "top" => other.3 + gap - bar.1,
            "left" => other.2 + gap - bar.0,
            "right" => bar.2 - other.0 + gap,
            _ => bar.3 - other.1 + gap,
        };
    }
    step.clamp(0, most)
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
    use crate::win;

    const GAP: f64 = 10.0;
    /// What a dictation pill takes from the edge, with the air under it.
    const PILL: f64 = 64.0;

    /// Looks for who listens where the dock is.
    #[derive(Default)]
    pub(crate) struct Neighbours {
        lift: Settled<i32>,
    }

    impl Neighbours {
        pub fn look(&mut self, dock: isize, edge: &str) {
            let home = *HOME.lock().unwrap_or_else(|e| e.into_inner());
            let Some(home) = home else { return };
            let scale = win::window_scale(dock);
            let px = |css: f64| (css * scale).round() as i32;
            let others = win::listening_over(home, dock);
            let want = over(home, &others, edge, px(GAP), px(PILL));
            if let Some(next) = self.lift.update(want) {
                LIFT.store(next, Ordering::Relaxed);
                crate::bar::place_again();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BAR: Rect = (500, 960, 1420, 1026);

    #[test]
    fn the_dock_comes_out_over_who_listens_and_no_further() {
        let goes = |others: &[Rect]| over(BAR, others, "bottom", 10, 64);
        assert_eq!(goes(&[]), 0, "and back");
        assert_eq!(goes(&[(874, 1000, 1046, 1030)]), 36);
        // The window of a pill may be far larger than what is seen of it.
        assert_eq!(goes(&[(700, 640, 1220, 1040)]), 64);
        assert_eq!(goes(&[(700, 0, 1220, 200)]), 0, "it is not in its way");
        // Over the first one there is another.
        assert_eq!(goes(&[(874, 1010, 1046, 1030), (900, 930, 1000, 999)]), 64);
        assert_eq!(inward("bottom", 36), (0, -36));
        assert_eq!(
            over((0, 300, 66, 900), &[(20, 500, 40, 560)], "left", 10, 64),
            50
        );
    }

    #[test]
    fn the_pill_is_found_in_its_larger_window() {
        assert_eq!(pill_in((0, 440, 40, 596), "left", 1.0), (0, 438, 44, 598));
        assert_eq!(
            pill_in((800, 900, 1120, 1040), "bottom", 1.0),
            (880, 996, 1040, 1040)
        );
    }
}
