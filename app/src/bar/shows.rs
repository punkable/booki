//! What the viewer of Appearance does when a way to move is chosen: the dock
//! goes into its notch, comes back and opens something, as long as they take
//! in the dock itself. Here is when; parts.rs paints it.
use super::body::spring;
use super::grow::{self, Pace};
use std::cell::RefCell;
use std::time::Instant;

const GOES: f32 = 0.3;
const COMES: f32 = 1.0;
const OPENS: f32 = 1.7;
const SHUTS: f32 = 2.7;
const ENDS: f32 = 3.2;

/// What is seen at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Seen {
    /// How far from its place, in units, and how much is seen.
    pub dock: [f32; 2],
    /// How much of the way from the notch to the dock it is, when it is one
    /// body with it.
    pub part: f32,
    pub panel: [f32; 2],
}
const WHOLE: Seen = Seen {
    dock: [0.0, 1.0],
    part: 1.0,
    panel: [0.0, 0.0],
};

fn pace(how: &str) -> Pace {
    match how {
        "none" => Pace {
            comes: 0.0,
            goes: 0.0,
            rises: 0.0,
        },
        _ => grow::pace(how != "fluid"),
    }
}

/// Of the last thing that was told at `at`: coming, or going.
fn fold(opens: bool, since: f32, pace: Pace) -> [f32; 2] {
    let long = if opens { pace.comes } else { pace.goes };
    let time = if long > 0.0 { since / long } else { 1.0 };
    let from = if opens { [1.0, 0.0] } else { [0.0, 1.0] };
    let [far, seen] = grow::fold(opens, from, time);
    [far * pace.rises, seen]
}

/// None when it is over.
pub(super) fn at(how: &str, t: f32) -> Option<Seen> {
    if t >= ENDS {
        return None;
    }
    let pace = pace(how);
    let mut seen = WHOLE;
    if (GOES..OPENS).contains(&t) {
        let out = t >= COMES;
        let since = t - if out { COMES } else { GOES };
        if how == "fluid" {
            // As long as liquid.rs takes.
            let part = spring(since / if out { 0.3 } else { 0.22 });
            seen.part = if out { part } else { 1.0 - part };
        } else {
            seen.dock = fold(out, since, pace);
        }
    }
    if t >= OPENS {
        let shuts = t >= SHUTS;
        let since = t - if shuts { SHUTS } else { OPENS };
        seen.panel = fold(!shuts, since, pace);
    }
    Some(seen)
}

thread_local! {
    static SHOWS: RefCell<Option<(String, Instant)>> = const { RefCell::new(None) };
}
/// It is seen from now on.
pub(super) fn begin(how: &str) {
    SHOWS.set(Some((how.into(), Instant::now())));
}
pub(super) fn stop() {
    SHOWS.set(None);
}
/// How it is at this moment. It forgets the one that is over.
pub(super) fn now() -> Option<Seen> {
    SHOWS.with_borrow_mut(|shows| {
        let (how, since) = shows.as_ref()?;
        let seen = at(how, since.elapsed().as_secs_f32());
        if seen.is_none() {
            *shows = None;
        }
        seen
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_way_to_move_is_told_from_the_others() {
        let just = |how: &str| {
            let one = |t: f32| at(how, t).unwrap();
            [one(GOES + 0.03), one(COMES + 0.05), one(OPENS + 0.05)]
        };
        let [none, swift, fluid] = ["none", "swift", "fluid"].map(just);
        assert_eq!(none[0].dock[1], 0.0, "it is not there");
        assert_eq!((none[1].dock, none[2].panel), ([0.0, 1.0], [0.0, 1.0]));
        assert!(swift[1].dock[1] > 0.3 && swift[1].dock[1] < 1.0);
        assert!(swift[2].panel[1] > fluid[2].panel[1], "and it is quicker");
        assert!(
            fluid[1].part > 0.0 && fluid[1].part < 1.0,
            "out of the notch"
        );
    }

    #[test]
    fn it_begins_and_ends_as_the_dock_is() {
        for how in ["none", "swift", "fluid"] {
            assert_eq!(at(how, 0.0), Some(WHOLE));
            assert_eq!(at(how, COMES - 0.05).unwrap().panel, [0.0, 0.0]);
            let whole = at(how, OPENS - 0.05).unwrap();
            assert!(
                whole.dock[1] == 1.0 && whole.part > 0.999,
                "{how}: {whole:?}"
            );
            assert_eq!(at(how, SHUTS - 0.1).unwrap().panel, [0.0, 1.0]);
            assert_eq!(at(how, ENDS - 0.01).unwrap().panel[1], 0.0);
            assert_eq!(at(how, ENDS), None);
        }
    }
}
