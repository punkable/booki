//! How everything of Booki moves. There is one way, and it can be turned off.
//!
//! It is quick because of when things happen, not because little does: what is
//! touched answers at once, most of the way is over in a tenth of a second and
//! the rest is a soft end that nobody waits for. All of it is given to Windows'
//! compositor, that moves pictures already painted: nothing is painted again
//! because it moves.
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub(crate) type Box4 = [f32; 4];

/// A panel, a menu or a notice comes out of what was touched, and goes.
pub(crate) const COMES: Duration = Duration::from_millis(220);
pub(crate) const GOES: Duration = Duration::from_millis(110);
/// The dock out of its edge, and into it.
pub(crate) const DOCK_COMES: Duration = Duration::from_millis(220);
pub(crate) const DOCK_GOES: Duration = Duration::from_millis(150);
/// The dock out of the notch, that is the same body, and into it.
pub(crate) const FLOWS_OUT: Duration = Duration::from_millis(260);
pub(crate) const FLOWS_IN: Duration = Duration::from_millis(190);
/// A name beside the bar: it comes, it goes, and it goes along to the next.
pub(crate) const NAME_COMES: Duration = Duration::from_millis(90);
pub(crate) const NAME_GOES: Duration = Duration::from_millis(80);
pub(crate) const NAME_FOLLOWS: Duration = Duration::from_millis(135);
/// A hand that rests on something is told its name after this, and the name of
/// the next thing at once.
pub(crate) const FIRST_NAME: Duration = Duration::from_millis(220);
pub(crate) const NEXT_NAME: Duration = Duration::from_millis(20);
/// The bar makes room for somebody who dictates, and is back.
pub(crate) const STEPS_ASIDE: Duration = Duration::from_millis(240);
/// A switch that is turned, a choice that slides to another.
pub(crate) const TURNS: Duration = Duration::from_millis(145);

/// What is open has more to show, and is made larger.
pub(crate) const WIDENS: Duration = Duration::from_millis(200);

/// How far from its place a panel begins, in units, and how much smaller.
pub(crate) const RISES: f32 = 9.0;
pub(crate) const SHRINKS: f32 = 0.065;

pub(crate) fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}
pub(crate) fn between(a: Box4, b: Box4, part: f32) -> Box4 {
    std::array::from_fn(|side| mix(a[side], b[side], part))
}
/// The smallest box with both in it.
pub(crate) fn union(a: Box4, b: Box4) -> Box4 {
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    let (right, low) = (
        (a[0] + a[2]).max(b[0] + b[2]),
        (a[1] + a[3]).max(b[1] + b[3]),
    );
    [x, y, right - x, low - y]
}
/// It begins and ends slowly: for what is only seen more or less.
pub(crate) fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}
/// A spring that is let go: it sets off at once and arrives softly, without
/// going past. How far it is at this part of its time: nine tenths of the way
/// at the half of it.
pub(crate) fn spring(time: f32) -> f32 {
    const PULL: f32 = 7.8;
    let at = |time: f32| 1.0 - (-PULL * time).exp() * (1.0 + PULL * time);
    at(time.clamp(0.0, 1.0)) / at(1.0)
}

/// The person wants what arrives to give a little (`springs`).
static GIVES: AtomicBool = AtomicBool::new(false);
pub(crate) fn gives(on: bool) {
    GIVES.store(on, Ordering::Relaxed);
}
/// How long a panel takes to come: one that gives rests a little later, but it
/// is there as soon.
pub(crate) fn comes() -> Duration {
    match GIVES.load(Ordering::Relaxed) {
        true => Duration::from_millis(400),
        false => COMES,
    }
}
/// How far from its place what was let go is, when it gives: it arrives and
/// goes back a little, once, inside its own window. As the springs of Smooth
/// (docs/THIRD-PARTY.md), damped by six tenths.
fn gave(time: f32) -> f32 {
    const DAMPED: f32 = 0.6;
    const PULL: f32 = 10.0;
    let turns = PULL * (1.0 - DAMPED * DAMPED).sqrt();
    let (sin, cos) = (turns * time).sin_cos();
    let left = (-DAMPED * PULL * time).exp() * (cos + DAMPED * PULL / turns * sin);
    // So that at the end of its time nothing is left.
    left.abs() * (1.0 - time.powi(4))
}

/// How far from its place it is (1: as far as it begins) and how much of it is
/// seen, this part of its time after it was `from`. It is whole while there is
/// still some way to go, or nobody would see it come, and only its end is slow; and what goes is out of the way from the first moment.
pub(crate) fn fold(opens: bool, from: [f32; 2], time: f32) -> [f32; 2] {
    let time = time.clamp(0.0, 1.0);
    // It is seen as soon, however long it takes to rest.
    let long = comes().as_secs_f32() / COMES.as_secs_f32();
    match opens {
        true => [
            match GIVES.load(Ordering::Relaxed) {
                true => from[0] * gave(time),
                false => mix(from[0], 0.0, spring(time)),
            },
            mix(from[1], 1.0, smooth(time * long / 0.28)),
        ],
        false => [
            mix(from[0], from[0].max(0.55), smooth(time)),
            mix(from[1], 0.0, 1.0 - (1.0 - time).powi(2)),
        ],
    }
}

/// For the measure of how quick it is (scripts/readme-windows.ps1 -Pace): what
/// has gone by since the hand let go. Never in a published Booki.
#[cfg(debug_assertions)]
pub(crate) fn clocked(what: &str) {
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    static WANTED: OnceLock<bool> = OnceLock::new();
    static SINCE: Mutex<Option<Instant>> = Mutex::new(None);
    if !*WANTED.get_or_init(|| std::env::var_os("BOOKI_PACE").is_some()) {
        return;
    }
    let mut since = SINCE.lock().unwrap_or_else(|e| e.into_inner());
    if what == "up" {
        *since = Some(Instant::now());
    }
    if let Some(ms) = since.map(|at| at.elapsed().as_secs_f32() * 1000.0) {
        log::info!("pace: {what} {ms:.1}");
    }
}
#[cfg(not(debug_assertions))]
pub(crate) fn clocked(_: &str) {}

/// What happened, for the tests that look for a click that is lost.
#[cfg(debug_assertions)]
pub(crate) fn told(what: impl FnOnce() -> String) {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *WANTED.get_or_init(|| std::env::var_os("BOOKI_TELLS").is_some()) {
        let ms = crate::clock::now_ms() % 100_000;
        log::info!("tells {ms}: {}", what());
    }
}
#[cfg(not(debug_assertions))]
pub(crate) fn told(_: impl FnOnce() -> String) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_of_the_way_is_over_at_once_and_nothing_goes_back() {
        let ms = |all: Duration, ms: f32| ms / 1000.0 / all.as_secs_f32();
        for all in [COMES, DOCK_COMES, FLOWS_OUT, NAME_FOLLOWS, STEPS_ASIDE] {
            assert!(spring(ms(all, 135.0)) > 0.89, "{all:?} feels slow");
            assert!(all <= Duration::from_millis(260), "{all:?} is waited for");
        }
        let mut last = 0.0;
        for step in 0..=100 {
            let now = spring(step as f32 / 100.0);
            assert!(now >= last && now <= 1.0);
            last = now;
        }
        assert_eq!((spring(0.0), spring(1.0)), (0.0, 1.0));
    }

    #[test]
    fn a_panel_is_read_before_it_rests_and_turns_round_from_where_it_is() {
        let [far, seen] = fold(true, [1.0, 0.0], 90.0 / 230.0);
        assert!(seen > 0.98 && far < 0.25, "{far} {seen}");
        assert_eq!(fold(true, [1.0, 0.0], 1.0), [0.0, 1.0]);
        let half = fold(true, [1.0, 0.0], 0.3);
        assert_eq!(fold(false, half, 0.0), half);
        assert_eq!(fold(false, half, 1.0)[1], 0.0);
        // Half seen a quarter of its time after it was told to go.
        assert!(fold(false, [0.0, 1.0], 0.3)[1] < 0.5);
    }

    #[test]
    fn what_gives_arrives_as_soon_and_goes_back_a_little_once() {
        let ms = |ms: f32| gave(ms / 400.0);
        assert!((gave(0.0), gave(1.0)) == (1.0, 0.0));
        assert!(ms(120.0) < 0.12, "{}", ms(120.0));
        let back = (150..400).map(|at| ms(at as f32)).fold(0.0, f32::max);
        assert!((0.05..0.12).contains(&back), "{back}");
        // And after that it is still.
        assert!(ms(330.0) < 0.02);
    }

    #[test]
    fn closing_during_entry_never_pulls_the_panel_open_again() {
        for tick in 0..=100 {
            let start = fold(true, [1., 0.], tick as f32 / 100.);
            let closing = fold(false, start, 0.4);
            assert!(closing[0] >= start[0] && closing[1] <= start[1]);
            assert_eq!(fold(true, closing, 0.), closing);
        }
    }
    #[test]
    fn a_box_with_both_and_one_between() {
        let (a, b) = ([0.0, 0.0, 10.0, 10.0], [20.0, 5.0, 10.0, 15.0]);
        assert_eq!(union(a, b), [0.0, 0.0, 30.0, 20.0]);
        assert_eq!(between(a, b, 0.5), [10.0, 2.5, 10.0, 12.5]);
    }
}
