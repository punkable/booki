//! What is seen while the Assistant puts the dock right, in numbers (magic.rs
//! draws it). A light goes over it
//! while she prepares it; then every icon takes off in its turn, crosses to its
//! new place and lands, what is new grows out of nothing, and some sparks are
//! left where the light has been. It lasts a second at most, however many
//! there are, and nothing of it is seen with Windows' animations off.

/// From the first one that takes off to the last, and what each one takes.
pub(super) const WAVE: f32 = 0.42;
pub(super) const FLIGHT: f32 = 0.46;
/// Once across the dock and back, while it is being prepared.
const SWEEP: f32 = 1.5;

/// How a tile is for an instant, over how it would be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Cast {
    pub shift: f32,
    /// Off the dock, in parts of an icon.
    pub lift: f32,
    pub scale: f32,
    pub alpha: f32,
    /// In degrees.
    pub turn: f32,
}
const STILL: Cast = Cast {
    shift: 0.0,
    lift: 0.0,
    scale: 1.0,
    alpha: 1.0,
    turn: 0.0,
};

/// One of the tiles: where it comes from, and its turn.
#[derive(Clone, Copy, Debug)]
pub(super) struct Part {
    pub from: f32,
    pub turn: f32,
    pub born: bool,
}

fn soft(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}
/// It goes a little past its end, and comes back.
fn springy(part: f32) -> f32 {
    let left = part.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * left * left * left + 1.7 * left * left
}

/// How a tile is `t` seconds into it.
pub(super) fn cast(part: Part, t: f32) -> Cast {
    let u = ((t - part.turn * WAVE) / FLIGHT).clamp(0.0, 1.0);
    let hop = (u * std::f32::consts::PI).sin();
    if part.born {
        return Cast {
            shift: 0.0,
            lift: hop * 0.1,
            scale: 0.3 + 0.7 * springy(u),
            alpha: (u * 3.0).min(1.0),
            ..STILL
        };
    }
    // The further it goes, the higher.
    let far = part.from.abs().min(200.0) / 200.0;
    let goes = part.from.abs() > 1.0;
    Cast {
        shift: part.from * (1.0 - soft(u)),
        lift: hop * if goes { 0.2 + 0.18 * far } else { 0.1 },
        scale: 1.0 - hop * if goes { 0.1 } else { -0.04 },
        alpha: 1.0,
        turn: if goes {
            (u * std::f32::consts::TAU).sin() * -6.0 * part.from.signum()
        } else {
            0.0
        },
    }
}

/// Somebody took one off, or put one: no light and no turns, they all go to
/// their place at once, and the bar with them.
pub(super) const MOVES: f32 = 0.25;
pub(super) fn step_aside(part: Part, t: f32) -> Cast {
    let far = super::motion::spring(t / MOVES);
    if part.born {
        return Cast {
            scale: 0.4 + 0.6 * far,
            alpha: soft(t / (MOVES * 0.5)),
            ..STILL
        };
    }
    Cast {
        shift: part.from * (1.0 - far),
        ..STILL
    }
}

/// How much of its way to its new size the ground of the dock has gone.
pub(super) fn ground(t: f32) -> f32 {
    soft((t - 0.12) / (WAVE + FLIGHT - 0.24))
}

/// How far along the dock the light is, from 0 to 1, and how strong.
pub(super) fn light(t: f32, loops: bool) -> (f32, f32) {
    if loops {
        let round = (t % SWEEP) / SWEEP;
        let goes = if round < 0.5 { round } else { 1.0 - round } * 2.0;
        return (soft(goes), 0.55 * (t / 0.25).min(1.0));
    }
    let part = t / (WAVE + FLIGHT * 0.6);
    let fades = ((1.0 - part) / 0.25).clamp(0.0, 1.0);
    (part.clamp(0.0, 1.0), 0.9 * fades * (t / 0.08).min(1.0))
}

/// A spark: along the dock from 0 to 1, off it in parts of an icon, its size
/// and its turn. None while it is not there.
pub(super) fn spark(nth: usize, many: usize, t: f32) -> Option<[f32; 4]> {
    // Always the same ones, and none beside another.
    let chance = |salt: usize| ((nth * 73 + salt * 151 + 17) % 101) as f32 / 101.0;
    let along = (nth as f32 + 0.2 + chance(1) * 0.6) / many.max(1) as f32;
    let begins = along * WAVE + chance(2) * 0.16;
    let u = (t - begins) / 0.5;
    if !(0.0..1.0).contains(&u) {
        return None;
    }
    let size = (u * std::f32::consts::PI).sin() * (0.55 + chance(3) * 0.45);
    let up = 0.35 + chance(4) * 0.55 + u * 0.35;
    Some([along, up, size, u * 90.0 + chance(5) * 45.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    const END: f32 = WAVE + FLIGHT;

    #[test]
    fn by_hand_they_go_to_their_place_and_never_past_it() {
        let goes = Part {
            from: 60.0,
            turn: 0.7,
            born: false,
        };
        assert_eq!(step_aside(goes, 0.0).shift, 60.0);
        let mut before = 60.0;
        for nth in 1..=24 {
            let now = step_aside(goes, nth as f32 / 60.0);
            assert!(now.shift <= before && now.shift >= -0.01, "{now:?}");
            assert_eq!((now.lift, now.turn), (0.0, 0.0));
            before = now.shift;
        }
        assert!(before.abs() < 0.01);
        let new = Part { born: true, ..goes };
        assert_eq!(step_aside(new, 0.0).alpha, 0.0);
        assert_eq!(step_aside(new, MOVES), STILL);
    }

    #[test]
    fn every_tile_begins_where_it_was_and_ends_in_its_place() {
        for from in [-340.0_f32, -40.0, 0.0, 12.0, 900.0] {
            for turn in [0.0_f32, 0.4, 1.0] {
                let part = Part {
                    from,
                    turn,
                    born: false,
                };
                assert!((cast(part, 0.0).shift - from).abs() < 0.01);
                let end = cast(part, END + 0.01);
                assert!(end.shift.abs() < 0.01 && end.lift.abs() < 0.01, "{end:?}");
                assert!((end.scale - 1.0).abs() < 0.01 && end.turn.abs() < 0.01);
                let mut last = from.abs() + 0.01;
                for step in 0..100 {
                    let now = cast(part, step as f32 / 100.0 * END);
                    assert!(now.shift.abs() <= last, "it never goes back");
                    assert!(now.lift < 0.5 && now.alpha == 1.0);
                    last = now.shift.abs() + 0.01;
                }
            }
        }
        let new = Part {
            from: 0.0,
            turn: 1.0,
            born: true,
        };
        assert_eq!(cast(new, 0.0).alpha, 0.0);
        let end = cast(new, END + 0.01);
        assert!((end.scale - 1.0).abs() < 0.01 && end.alpha == 1.0);
    }

    #[test]
    fn the_light_and_its_sparks_stay_on_the_dock_and_end() {
        for step in 0..400 {
            let t = step as f32 / 100.0;
            for loops in [true, false] {
                let (along, strong) = light(t, loops);
                assert!((0.0..=1.0).contains(&along) && (0.0..=1.0).contains(&strong));
            }
            for nth in 0..28 {
                if let Some([along, up, size, _]) = spark(nth, 28, t) {
                    assert!((0.0..=1.0).contains(&along) && up < 1.6 && size <= 1.0);
                    assert!(t < END + 0.25, "none is left behind");
                }
            }
        }
        assert_eq!(light(END, false).1, 0.0);
        assert_eq!([ground(0.0), ground(END)], [0.0, 1.0]);
    }
}
