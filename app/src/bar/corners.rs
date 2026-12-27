//! Every corner on the dock comes from one number: how round the dock is.
//!
//! A shape inside another looks right when both corners turn around the same
//! point, so the inner one is as round as the outer less what there is between
//! them. The one number changes, and all of them with it.
use super::layout::PAD;

/// From the edge of the dock to a tile: its air, and its own outline.
const APART: f32 = PAD + 1.0;
/// Far from the corner of what holds it nothing would be left of it, and it
/// would look cut with scissors: it keeps this part of its side.
const LEAST: f32 = 0.28;
/// But it is never rounder than this next to what holds it.
const HELD: f32 = 0.7;
/// Nor a circle, which is for other things.
const MOST: f32 = 0.4;

/// The corner of something `side` tall that is `gap` inside a corner of
/// `outer`.
pub(crate) fn inside(outer: f32, gap: f32, side: f32) -> f32 {
    let least = (side * LEAST).min(outer * HELD);
    (outer - gap).max(least).min(side * MOST).max(0.0)
}

/// The corner of something `side` tall in the place of an icon of `size`, on a
/// dock of that radius: a widget, a group, what an icon stands on.
pub(crate) fn on_dock(radius: f32, size: f32, side: f32) -> f32 {
    // Of a thin dock the corner is half of it, whatever was asked for.
    let outer = radius.min(size / 2.0 + PAD);
    inside(outer, APART + (size - side).max(0.0) / 2.0, side)
}

/// The curve that eases into its sides, for a corner that is seen as round as
/// a circle of `radius`: how far it begins from the corner, and the power of
/// its curve. As round as `radius` is where it turns: one that only had that
/// size and eased in was seen half as round, next to a circle.
pub(crate) fn eased(radius: f32, half: f32) -> [f32; 2] {
    /// What Apple's begin before a circle would.
    const EARLIER: f32 = 1.528;
    let radius = radius.min(half);
    let begins = (radius * EARLIER).min(half);
    // At its middle it is as far from the corner as the circle is.
    let cut = 1.0 - std::f32::consts::FRAC_1_SQRT_2;
    let power = -1.0 / (1.0 - cut * radius / begins).log2();
    [begins, power]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widget_turns_around_the_same_point_as_the_dock() {
        assert_eq!(on_dock(25.0, 48.0, 48.0), 16.0);
        assert_eq!(on_dock(28.0, 56.0, 56.0), 19.0);
        // What is smaller in its place is further in, and turns there too.
        assert_eq!(on_dock(25.0, 48.0, 44.0), 14.0);
    }

    #[test]
    fn whatever_the_dock_is_like_nothing_is_cut_nor_a_circle() {
        for size in [20.0, 28.0, 40.0, 48.0, 64.0, 80.0] {
            let mut last = 0.0;
            for radius in 8..=32 {
                let radius = radius as f32;
                let own = on_dock(radius, size, size);
                assert!(own <= size * MOST + 0.01, "{radius} {size}: a circle");
                assert!(own < radius, "{radius} {size}: rounder than the dock");
                let least = (radius * 0.55).min(size * 0.2);
                assert!(own >= least, "{radius} {size}: {own} is cut");
                assert!(own >= last, "{radius} {size}: it goes back");
                last = own;
            }
        }
    }

    #[test]
    fn an_eased_corner_is_seen_as_round_as_a_circle() {
        for (radius, half) in [
            (16.0, 24.0),
            (8.0, 24.0),
            (20.0, 24.0),
            (24.0, 24.0),
            (30.0, 24.0),
        ] {
            let [begins, power] = eased(radius, half);
            assert!(begins <= half + 0.001);
            // The middle of the curve, from the corner, along one side.
            let middle = begins * (1.0 - 0.5_f32.powf(1.0 / power));
            let circle = radius.min(half) * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
            assert!((middle - circle).abs() < 0.01, "{middle} {circle}");
        }
        // With room for no more it is a circle.
        assert!((eased(24.0, 24.0)[1] - 2.0).abs() < 0.01);
    }
}
