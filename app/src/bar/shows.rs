//! What the viewer of Appearance does when something that moves is changed: the
//! dock goes into its notch, comes back and opens something; or the pointer
//! goes over the icons, and they do what they do in the dock itself, by the
//! same sums. Here is when and how; parts.rs paints it.
use super::motion;
use super::wave::{Item, Manner, Pose, Wave};
use std::cell::{Cell, RefCell};
use std::time::Instant;

const GOES: f32 = 0.3;
const COMES: f32 = 1.0;
const OPENS: f32 = 1.7;
const SHUTS: f32 = 2.7;
const ENDS: f32 = 3.2;
/// The pointer: it is there, it goes from one end to the other, and leaves.
const ENTERS: f32 = 0.2;
const LEAVES: f32 = 2.8;
const RESTS: f32 = 3.4;

/// What there is to be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Show {
    /// How the dock comes and goes, and something opens.
    Flows,
    /// The same with no way between: things are there or they are not.
    Cuts,
    /// The pointer over the icons.
    Passes,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Seen {
    Way(Way),
    /// Where the pointer is, as a part of the bar, and how much it is seen.
    Pointer([f32; 2]),
}

/// What is seen at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Way {
    /// How far from its place, in units, and how much is seen.
    pub dock: [f32; 2],
    /// How much of the way from the notch to the dock it is, when it is one
    /// body with it.
    pub part: f32,
    /// How far it is from being whole (1: the bud it unfolds from).
    pub panel: [f32; 2],
}
const WHOLE: Way = Way {
    dock: [0.0, 1.0],
    part: 1.0,
    panel: [0.0, 0.0],
};

/// Of the last thing that was told at `since`: coming, or going.
fn fold(opens: bool, since: f32) -> [f32; 2] {
    let long = if opens { motion::comes() } else { motion::GOES };
    let from = if opens { [1.0, 0.0] } else { [0.0, 1.0] };
    motion::fold(opens, from, since / long.as_secs_f32())
}

/// None when it is over.
fn way(t: f32) -> Option<Way> {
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
fn cut(t: f32) -> Option<Way> {
    let there = |yes: bool| f32::from(u8::from(yes));
    (t < ENDS).then(|| Way {
        part: there(!(GOES..COMES).contains(&t)),
        panel: [0.0, there((OPENS..SHUTS).contains(&t))],
        ..WHOLE
    })
}
fn pointer(t: f32) -> Option<[f32; 2]> {
    let part = ((t - ENTERS) / (LEAVES - ENTERS)).clamp(0.0, 1.0);
    // As a hand does it: it starts and ends slowly.
    let along = part * part * (3.0 - 2.0 * part);
    let seen = (t / ENTERS).min((RESTS - 0.3 - t) / 0.2).clamp(0.0, 1.0);
    (t < RESTS).then_some([along, seen])
}

fn at(show: Show, t: f32) -> Option<Seen> {
    match show {
        Show::Flows => way(t).map(Seen::Way),
        Show::Cuts => cut(t).map(Seen::Way),
        Show::Passes => pointer(t).map(Seen::Pointer),
    }
}

/// The icons as they are moved now, which ones they are, and since when.
type Moved = (Wave, Vec<Item>, Instant);
thread_local! {
    static SHOWS: Cell<Option<(Show, Instant)>> = const { Cell::new(None) };
    static ICONS: RefCell<Option<Moved>> = const { RefCell::new(None) };
}
/// It is seen from now on; what is being seen already goes on.
pub(super) fn begin(show: Show) {
    if show == Show::Passes && SHOWS.get().is_some_and(|(now, _)| now == show) {
        let (_, since) = SHOWS.get().unwrap_or((show, Instant::now()));
        if since.elapsed().as_secs_f32() < LEAVES * 0.6 {
            return;
        }
    }
    SHOWS.set(Some((show, Instant::now())));
}
pub(super) fn stop() {
    SHOWS.set(None);
    ICONS.take();
}
/// How it is at this moment. It forgets the one that is over.
pub(super) fn now() -> Option<Seen> {
    let (show, since) = SHOWS.get()?;
    let seen = at(show, since.elapsed().as_secs_f32());
    if seen.is_none() {
        stop();
    }
    seen
}

/// How each icon is with the pointer there: one step on from the last time.
pub(super) fn poses(items: Vec<Item>, along: Option<f32>, how: Manner) -> Vec<Pose> {
    ICONS.with_borrow_mut(|icons| {
        if icons.as_ref().is_none_or(|(_, had, _)| *had != items) {
            *icons = Some((Wave::new(items.clone()), items, Instant::now()));
        }
        let Some((wave, _, since)) = icons else {
            return Vec::new();
        };
        let dt = since.elapsed().as_secs_f32();
        *since = Instant::now();
        wave.step(along, how, dt);
        wave.poses().collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_and_ends_as_the_dock_is() {
        assert_eq!(way(0.0), Some(WHOLE));
        let half = way(COMES + 0.05).unwrap().part;
        assert!(half > 0.0 && half < 1.0, "out of the notch");
        assert_eq!(way(COMES - 0.05).unwrap().part, 0.0);
        let whole = way(OPENS - 0.05).unwrap();
        assert!(whole.dock[1] == 1.0 && whole.part == 1.0, "{whole:?}");
        assert_eq!(way(SHUTS - 0.1).unwrap().panel, [0.0, 1.0]);
        assert_eq!(way(ENDS - 0.01).unwrap().panel[1], 0.0);
        assert_eq!(way(ENDS), None);
    }

    #[test]
    fn without_a_way_things_are_there_or_not() {
        for step in 0..320 {
            let now = cut(step as f32 / 100.0).unwrap();
            assert!([0.0, 1.0].contains(&now.part) && [0.0, 1.0].contains(&now.panel[1]));
        }
        assert_eq!(cut(COMES - 0.01).unwrap().part, 0.0);
    }

    #[test]
    fn the_pointer_goes_over_all_of_it_and_leaves() {
        assert_eq!(pointer(0.0), Some([0.0, 0.0]));
        assert_eq!(pointer(LEAVES).unwrap(), [1.0, 1.0]);
        assert_eq!(pointer(RESTS - 0.05).unwrap()[1], 0.0);
        assert_eq!(pointer(RESTS), None);
        let mut last = 0.0;
        for step in 0..340 {
            let [along, _] = pointer(step as f32 / 100.0).unwrap();
            assert!(along >= last && along - last < 0.02, "it does not jump");
            last = along;
        }
    }
}
