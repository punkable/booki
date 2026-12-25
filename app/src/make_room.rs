//! Room for the small windows other programs put where Booki lives: a
//! dictation pill, a recorder, a floating player. The notch rises over them
//! and stays in line with its place; one that went to a side seemed to be
//! broken. It goes back when the other one leaves, or is not used any more:
//! many leave their window there, with nothing to be seen in it. The dock
//! never moves: it is only there while somebody uses it.
use std::sync::Mutex;

/// left, top, right, bottom in physical pixels.
pub(crate) type Rect = (i32, i32, i32, i32);

/// How far the notch is from its own place.
static NOTCH_STEP: Mutex<(i32, i32)> = Mutex::new((0, 0));

pub(crate) fn notch_step() -> (i32, i32) {
    *NOTCH_STEP.lock().unwrap_or_else(|e| e.into_inner())
}
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn set_notch_step(step: (i32, i32)) {
    *NOTCH_STEP.lock().unwrap_or_else(|e| e.into_inner()) = step;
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

/// Another program's window: its box, and whether it may be empty for the eye.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Other {
    pub at: Rect,
    /// It has no frame nor ground of its own: a pill somewhere in it, with air
    /// around that nobody sees.
    pub airy: bool,
}

/// Where the notch goes: over what is in its way, and along the edge only when
/// that would leave it too far inside the screen. Over an airy one it rises no
/// more than a pill needs, whatever its window measures.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn clear(
    pill: Rect,
    screen: Rect,
    others: &[Other],
    edge: &str,
    (gap, little, most): (i32, i32, i32),
) -> (i32, i32) {
    let of = |airy: bool| -> Vec<Rect> {
        let some = others.iter().filter(|other| other.airy == airy);
        some.map(|other| other.at).collect()
    };
    let (solid, airy) = (of(false), of(true));
    if solid.iter().any(|&other| overlaps(pill, other)) {
        return match above(pill, &solid, edge, gap, most) {
            0 => beside(pill, screen, &solid, edge, gap),
            step => inward(edge, step),
        };
    }
    let needs = above(pill, &airy, edge, gap, i32::MAX);
    inward(edge, needs.min(little))
}

/// How far inward it goes to clear those windows; 0 past `most`.
fn above(bar: Rect, others: &[Rect], edge: &str, gap: i32, most: i32) -> i32 {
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
    use crate::win;

    const GAP: f64 = 10.0;
    /// What a dictation pill takes from the edge, and the most it may rise.
    const LITTLE: f64 = 56.0;
    const MOST: f64 = 150.0;

    /// Looks for those windows and moves what is in their way.
    #[derive(Default)]
    pub(crate) struct Neighbours {
        notch: Settled<(i32, i32)>,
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
            let px = |css: f64| (css * scale).round() as i32;
            let want = clear(
                pill,
                win::screen_rect(hwnd),
                &win::small_windows_over(widened(pill), hwnd),
                edge,
                (px(GAP), px(LITTLE), px(MOST)),
            );
            if let Some(next) = self.notch.update(want) {
                set_notch_step(next);
                crate::bar::place_again();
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
    fn the_notch_stays_in_line_over_a_dictation_pill() {
        let goes = |others: &[Other], edge: &str| {
            let sizes = (10, 56, 150);
            clear(PILL, SCREEN, others, edge, sizes)
        };
        let solid = |at: Rect| Other { at, airy: false };
        let airy = |at: Rect| Other { at, airy: true };
        let pill = (874, 1000, 1046, 1030);
        assert_eq!(goes(&[solid(pill)], "bottom"), (0, -50), "in the middle");
        assert_eq!(goes(&[airy(pill)], "bottom"), (0, -50));
        assert_eq!(goes(&[], "bottom"), (0, 0), "and back");
        // The window of a pill may be far larger than what is seen of it.
        let large = (700, 640, 1220, 1040);
        assert_eq!(goes(&[airy(large)], "bottom"), (0, -56));
        assert_eq!(goes(&[airy((700, 0, 1220, 200))], "bottom"), (0, 0));
        // One that is seen whole and is tall: to a side.
        assert_eq!(goes(&[solid((874, 700, 1046, 1026))], "bottom"), (-176, 0));
    }
}
