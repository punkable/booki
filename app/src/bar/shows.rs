//! What the viewer of Appearance does when the animations are turned on: the dock
//! goes into its notch, comes back and opens something, as long as they take
//! in the dock itself. Here is when; parts.rs paints it.
use super::motion;
use std::cell::Cell;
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

/// Of the last thing that was told at `since`: coming, or going.
fn fold(opens: bool, since: f32) -> [f32; 2] {
    let long = if opens { motion::COMES } else { motion::GOES };
    let from = if opens { [1.0, 0.0] } else { [0.0, 1.0] };
    let [far, seen] = motion::fold(opens, from, since / long.as_secs_f32());
    [far * motion::RISES, seen]
}

/// None when it is over.
pub(super) fn at(t: f32) -> Option<Seen> {
    if t >= ENDS {
        return None;
    }
    let mut seen = WHOLE;
    if (GOES..OPENS).contains(&t) {
        let out = t >= COMES;
        let (since, long) = match out {
            true => (t - COMES, motion::FLOWS_OUT),
            false => (t - GOES, motion::FLOWS_IN),
        };
        let part = motion::spring(since / long.as_secs_f32());
        seen.part = if out { part } else { 1.0 - part };
    }
    if t >= OPENS {
        let shuts = t >= SHUTS;
        seen.panel = fold(!shuts, t - if shuts { SHUTS } else { OPENS });
    }
    Some(seen)
}

thread_local! {
    static SHOWS: Cell<Option<Instant>> = const { Cell::new(None) };
}
/// It is seen from now on.
pub(super) fn begin() {
    SHOWS.set(Some(Instant::now()));
}
pub(super) fn stop() {
    SHOWS.set(None);
}
/// How it is at this moment. It forgets the one that is over.
pub(super) fn now() -> Option<Seen> {
    let seen = at(SHOWS.get()?.elapsed().as_secs_f32());
    if seen.is_none() {
        stop();
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_and_ends_as_the_dock_is() {
        assert_eq!(at(0.0), Some(WHOLE));
        let half = at(COMES + 0.05).unwrap().part;
        assert!(half > 0.0 && half < 1.0, "out of the notch");
        assert_eq!(at(COMES - 0.05).unwrap().part, 0.0);
        let whole = at(OPENS - 0.05).unwrap();
        assert!(whole.dock[1] == 1.0 && whole.part == 1.0, "{whole:?}");
        assert_eq!(at(SHUTS - 0.1).unwrap().panel, [0.0, 1.0]);
        assert_eq!(at(ENDS - 0.01).unwrap().panel[1], 0.0);
        assert_eq!(at(ENDS), None);
    }
}
