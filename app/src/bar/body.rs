//! The dock comes out of the notch and goes back into it as one body: the pill
//! swells, runs along the edge with a neck behind, and settles as the bar. Here
//! is what it looks like at each moment; liquid.rs has Windows move it.
use std::f32::consts::{FRAC_PI_2, PI};

/// Points at each round corner, and along each side.
const CORNER: usize = 7;
const SIDE: usize = 21;

pub(super) fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}
fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}
/// It goes a little too far and comes back.
fn springs(part: f32, much: f32) -> f32 {
    let left = part.clamp(0.0, 1.0) - 1.0;
    1.0 + (much + 1.0) * left.powi(3) + much * left.powi(2)
}

/// The two bodies it is between, along the edge and away from it. The bar goes
/// from 0 to `long` and from 0 to `deep`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Body {
    pub long: f32,
    pub deep: f32,
    pub round: f32,
    /// The pill: where it begins and ends along, and away from the edge.
    pub pill: [f32; 4],
}

impl Body {
    /// Its outline when this much of it is the bar (0 the pill, 1 the bar), a
    /// little larger all around by `rim`. Always the same number of points.
    pub(super) fn outline(&self, part: f32, rim: f32) -> Vec<[f32; 2]> {
        let part = part.clamp(0.0, 1.0);
        let [a0, a1, b0, b1] = self.pill;
        let deep = self.deep;
        // It swells first, then runs, and its ends fill at last.
        let runs = springs((part - 0.14) / 0.86, 0.55);
        let (left, right) = (mix(a0, 0.0, runs) - rim, mix(a1, self.long, runs) + rim);
        // Never deeper than the bar: past it there is nothing to see, and its
        // back would be cut flat.
        let middle = mix(b1, deep, springs(part / 0.5, 0.0)) + rim;
        let ends = mix(b1, deep, smooth((part - 0.2) / 0.62)) + rim;
        let foot = mix(b0, 0.0, smooth(part / 0.55)) - rim;
        let neck = ((part - 0.12) * PI / 0.68)
            .clamp(0.0, PI)
            .sin()
            .max(0.0)
            .powf(1.4)
            * deep
            * 0.27;
        let half = (right - left) / 2.0;
        let centre = left + half;
        let across = |x: f32| -> [f32; 2] {
            let away = ((x - centre) / half).abs().min(1.0);
            let thin = neck * (-((away - 0.56) / 0.21).powi(2)).exp();
            [
                foot + thin * 0.42,
                mix(middle, ends, smooth(away.powf(mix(2.2, 1.0, part)))) - thin,
            ]
        };
        let [low, high] = across(left);
        let round = (mix((b1 - b0) / 2.0, self.round, smooth(part)) + rim)
            .min((high - low) / 2.0)
            .min(half);
        // From one end to the other on the inner side, and back on the outer one.
        let mut there: Vec<[f32; 2]> = Vec::with_capacity(4 * CORNER + 2 * SIDE);
        let mut back = Vec::with_capacity(2 * CORNER + SIDE);
        let mut put = |x: f32, cut: f32| {
            let [low, high] = across(x);
            there.push([x, high - cut]);
            back.push([x, low + cut]);
        };
        for step in 0..CORNER {
            let turn = FRAC_PI_2 * step as f32 / CORNER as f32;
            put(
                left + round * (1.0 - turn.cos()),
                round * (1.0 - turn.sin()),
            );
        }
        for step in 0..SIDE {
            let along = step as f32 / (SIDE - 1) as f32;
            put(mix(left + round, right - round, along), 0.0);
        }
        for step in (0..CORNER).rev() {
            let turn = FRAC_PI_2 * step as f32 / CORNER as f32;
            put(
                right - round * (1.0 - turn.cos()),
                round * (1.0 - turn.sin()),
            );
        }
        there.extend(back.into_iter().rev());
        there
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Body = Body {
        long: 1000.0,
        deep: 66.0,
        round: 24.0,
        pill: [460.0, 540.0, 0.0, 24.0],
    };

    fn box_of(points: &[[f32; 2]]) -> [f32; 4] {
        let of = |side: usize| points.iter().map(move |point| point[side]);
        let least = |side| of(side).fold(f32::MAX, f32::min);
        let most = |side| of(side).fold(f32::MIN, f32::max);
        [least(0), most(0), least(1), most(1)]
    }

    #[test]
    fn it_begins_as_the_pill_and_ends_as_the_bar() {
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.6);
        let begins = box_of(&BODY.outline(0.0, 0.0));
        assert!(near(begins, BODY.pill), "{begins:?}");
        let ends = box_of(&BODY.outline(1.0, 0.0));
        assert!(near(ends, [0.0, 1000.0, 0.0, 66.0]), "{ends:?}");
        // The corners of the bar are those it is painted with.
        for [x, y] in BODY.outline(1.0, 0.0) {
            let (dx, dy) = ((24.0 - x).max(x - 976.0), (24.0 - y).max(y - 42.0));
            if dx > 0.0 && dy > 0.0 {
                assert!((dx.hypot(dy) - 24.0).abs() < 0.6, "{x},{y}");
            }
        }
        let rim = box_of(&BODY.outline(1.0, 30.0));
        assert!(near(rim, [-30.0, 1030.0, -30.0, 96.0]), "{rim:?}");
    }

    #[test]
    fn its_back_is_never_cut_by_the_end_of_the_bar() {
        for step in 0..=50 {
            let [.., deep] = box_of(&BODY.outline(step as f32 / 50.0, 0.0));
            assert!(deep <= BODY.deep + 0.01, "{step}: {deep}");
        }
    }

    #[test]
    fn at_every_moment_it_is_one_body_without_a_cut() {
        for pill in [
            BODY.pill,
            [100.0, 118.0, -4.0, 14.0],
            [900.0, 1012.0, 0.0, 12.0],
        ] {
            let body = Body { pill, ..BODY };
            let many = body.outline(0.0, 0.0).len();
            for step in 0..=50 {
                let points = body.outline(step as f32 / 50.0, 0.0);
                assert_eq!(points.len(), many, "Windows needs the same points in each");
                assert!(points.iter().flatten().all(|side| side.is_finite()));
                let half = many / 2;
                for nth in 0..half {
                    let (inner, outer) = (points[nth], points[many - 1 - nth]);
                    assert!((inner[0] - outer[0]).abs() < 0.01);
                    assert!(inner[1] - outer[1] > -0.01, "{step}: {inner:?} {outer:?}");
                    let end = nth < CORNER || nth >= half - CORNER;
                    assert!(end || inner[1] - outer[1] > 6.0, "{step}: the neck is cut");
                }
                assert!(points[..half].windows(2).all(|two| two[1][0] >= two[0][0]));
            }
        }
    }

    /// To look at it: BOOKI_BODY=file cargo test --lib bar::body
    #[test]
    fn it_can_be_drawn() {
        let Ok(file) = std::env::var("BOOKI_BODY") else {
            return;
        };
        let all: Vec<_> = (0..=20)
            .map(|step| BODY.outline(step as f32 / 20.0, 0.0))
            .collect();
        std::fs::write(file, serde_json::to_string(&all).unwrap()).unwrap();
    }
}
