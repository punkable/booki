//! When the bar is out and when it is tucked into its edge. One rule: showing
//! is always allowed; hiding waits until the person is done with it.
use crate::watch::screen::Scene;
use std::time::{Duration, Instant};

/// The desktop has to stay clear this long, after it was seen twice: changing
/// windows opens gaps.
const CLEAR: Duration = Duration::from_millis(350);
/// A bar that was asked for and never visited does not stay for ever.
const UNVISITED: Duration = Duration::from_secs(5);
/// How long a new position is shown while it is being chosen.
const PREVIEW: Duration = Duration::from_millis(2600);

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Mode {
    /// Always there.
    #[default]
    Stays,
    /// Tucked while a window is over its place.
    Smart,
    /// Tucked until asked for.
    Edge,
}

/// What the settings say.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Habit {
    pub mode: Mode,
    /// The pointer brings it out, not only a click.
    pub hover: bool,
    pub leaves_fullscreen: bool,
    pub delay: Duration,
}

impl Habit {
    pub(crate) fn of(cfg: &crate::config::Config) -> Self {
        Self {
            mode: match cfg.auto_hide_mode.as_str() {
                "smart" => Mode::Smart,
                "edge" => Mode::Edge,
                "" if cfg.auto_hide => Mode::Edge,
                _ => Mode::Stays,
            },
            hover: cfg.notch_trigger == "hover",
            leaves_fullscreen: cfg.hide_in_fullscreen,
            delay: Duration::from_millis(u64::from(cfg.auto_hide_delay)),
        }
    }
}

/// What has to be done with the windows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Move {
    ComeOut,
    Tuck,
    /// Out of the way of a game or a film, the notch too.
    Vanish,
    /// It ended: come out, or be tucked as before.
    Return {
        out: bool,
    },
}

/// Whether what is free of the screen ends before the screen does, on this
/// edge: the taskbar is there. A line of it that peeks out is not.
pub(crate) fn beside(edge: &str, free: [f32; 4], whole: [f32; 4]) -> bool {
    let ends = |[x, y, w, h]: [f32; 4]| match edge {
        "top" => y,
        "left" => x,
        "right" => x + w,
        _ => y + h,
    };
    (ends(free) - ends(whole)).abs() >= 8.0
}

#[derive(Clone, Default, Debug)]
pub(crate) struct Comings {
    habit: Habit,
    pub(crate) scene: Scene,
    out: bool,
    /// A focus block asks for a quiet screen.
    quiet: bool,
    /// A capture is being made: nothing moves.
    still: bool,
    pointer: bool,
    /// Something of Booki is open or being dragged.
    busy: bool,
    /// Asked for by hand, and visited since.
    summoned: bool,
    visited: bool,
    /// Sent away by hand.
    dismissed: bool,
    fullscreen: bool,
    was_out: bool,
    hide_at: Option<Instant>,
    show_at: Option<Instant>,
    forget_at: Option<Instant>,
    preview_until: Option<Instant>,
    /// It is being changed, and seen to change: it does not leave meanwhile,
    /// nor for this long after.
    kept: Option<Duration>,
    kept_until: Option<Instant>,
}

impl Comings {
    pub(crate) fn out(&self) -> bool {
        self.out && !self.fullscreen
    }

    /// A focus block asked for a quiet screen.
    pub(crate) fn is_quiet(&self) -> bool {
        self.quiet
    }

    /// Whether it should be out. None: leave it as it is.
    fn wanted(&self) -> Option<bool> {
        if self.still {
            return None;
        }
        if self.fullscreen {
            return Some(false);
        }
        if self.preview_until.is_some() || self.is_kept() {
            return None;
        }
        if (self.quiet || self.scene.away) && !self.summoned {
            return if self.pointer { None } else { Some(false) };
        }
        if self.summoned {
            return Some(true);
        }
        if self.habit.mode == Mode::Stays {
            // Only a hand sends it away, and only a hand brings it back.
            return Some(!self.dismissed);
        }
        if self.dismissed {
            return Some(false);
        }
        if self.habit.mode == Mode::Edge {
            return Some(self.pointer);
        }
        if self.scene.desktop {
            return Some(true);
        }
        if self.scene.occluded {
            return Some(false);
        }
        // With a click, a tucked dock waits to be asked.
        self.habit.hover.then_some(true)
    }

    fn come(&mut self) -> Option<Move> {
        self.hide_at = None;
        self.show_at = None;
        (!std::mem::replace(&mut self.out, true)).then_some(Move::ComeOut)
    }

    fn tuck(&mut self) -> Option<Move> {
        self.hide_at = None;
        self.pointer = false;
        std::mem::replace(&mut self.out, false).then_some(Move::Tuck)
    }

    /// Leave in a moment, if nothing changes until then.
    fn leave(&mut self, now: Instant) {
        if self.out && self.wanted() == Some(false) {
            self.hide_at = Some(now + self.habit.delay);
        }
    }

    /// Come back in a moment, if nothing changes until then.
    fn return_soon(&mut self, now: Instant) {
        if !self.out && self.wanted() == Some(true) {
            self.show_at = Some(now + CLEAR);
        }
    }

    pub(crate) fn begin(&mut self, habit: Habit, now: Instant) -> Option<Move> {
        self.habit = habit;
        if self.fullscreen {
            return None;
        }
        (self.summoned, self.dismissed) = (false, false);
        // It is seen first and leaves after: one that began away seemed gone.
        let covered = self.scene.occluded && !self.scene.desktop;
        if habit.mode == Mode::Smart && covered && !self.is_kept() {
            return self.tuck();
        }
        let come = self.come();
        self.leave(now);
        come
    }

    fn is_kept(&self) -> bool {
        self.kept.is_some() || self.kept_until.is_some()
    }

    /// It is being changed, or no longer: then it stays that much more, for
    /// how it is left to be seen. It never brings it out.
    pub(crate) fn keep(&mut self, more: Option<Duration>, now: Instant) {
        match (more, self.kept) {
            (Some(more), had) => self.kept = Some(had.map_or(more, |had| had.max(more))),
            (None, Some(more)) => {
                self.kept = None;
                self.linger(more, now);
            }
            (None, None) => {}
        }
    }

    /// Something of it was just changed.
    pub(crate) fn linger(&mut self, more: Duration, now: Instant) {
        if !self.out {
            self.return_soon(now);
            return;
        }
        let until = now + more;
        self.kept_until = Some(self.kept_until.map_or(until, |had| had.max(until)));
    }

    /// The settings that matter here, begun again only if they are others.
    pub(crate) fn follow(&mut self, habit: Habit, now: Instant) -> Option<Move> {
        if habit == self.habit {
            return None;
        }
        if habit.mode == self.habit.mode {
            self.habit = habit;
            return None;
        }
        self.begin(habit, now)
    }

    /// Another place was chosen: it is seen there for a moment.
    pub(crate) fn preview(&mut self, now: Instant) -> Option<Move> {
        if self.fullscreen {
            return None;
        }
        self.dismissed = false;
        self.preview_until = Some(now + PREVIEW);
        self.come()
    }

    pub(crate) fn pointer(&mut self, inside: bool, now: Instant) {
        if inside == self.pointer {
            return;
        }
        self.pointer = inside;
        if inside {
            self.visited |= self.summoned;
            self.hide_at = None;
        } else {
            self.summoned &= !self.visited;
            self.leave(now);
        }
    }

    pub(crate) fn busy(&mut self, busy: bool, now: Instant) {
        if std::mem::replace(&mut self.busy, busy) && !busy {
            // What was asked for has been used.
            if !self.pointer {
                self.summoned = false;
                self.leave(now);
            }
        }
    }

    /// An app was opened from it: the person is done.
    pub(crate) fn done(&mut self, now: Instant) {
        self.summoned = false;
        self.leave(now);
    }

    pub(crate) fn quiet(&mut self, quiet: bool, now: Instant) -> Option<Move> {
        if quiet == self.quiet {
            return None;
        }
        self.quiet = quiet;
        self.kept_away(quiet, now)
    }

    fn kept_away(&mut self, away: bool, now: Instant) -> Option<Move> {
        if away {
            self.summoned = false;
            self.leave(now);
        } else if !self.out && self.wanted() == Some(true) {
            return self.come();
        }
        None
    }

    pub(crate) fn still(&mut self, still: bool, now: Instant) {
        self.still = still;
        if !still {
            self.leave(now);
            // What changed on the screen meanwhile was not looked at.
            self.return_soon(now);
        }
    }

    pub(crate) fn look(&mut self, mut scene: Scene, now: Instant) -> Option<Move> {
        // Nothing is over the dock when the desktop itself is in front.
        scene.occluded &= !scene.desktop;
        let was = std::mem::replace(&mut self.scene, scene);
        if scene.fullscreen != self.fullscreen && !(scene.fullscreen && self.still) {
            if scene.fullscreen {
                if !self.habit.leaves_fullscreen {
                    return None;
                }
                self.was_out = self.out;
                (self.hide_at, self.show_at) = (None, None);
                self.summoned = false;
                self.pointer = false;
                self.fullscreen = true;
                return Some(Move::Vanish);
            }
            self.fullscreen = false;
            let desk = self.habit.mode == Mode::Smart && scene.desktop && !self.dismissed;
            let stays = self.habit.mode == Mode::Stays && !self.dismissed;
            self.out = self.was_out || stays || desk;
            self.leave(now);
            self.return_soon(now);
            return Some(Move::Return { out: self.out });
        }
        if scene.away != was.away {
            if let Some(back) = self.kept_away(scene.away, now) {
                return Some(back);
            }
        }
        if scene.desktop == was.desktop && scene.occluded == was.occluded {
            return None;
        }
        // Back to work in an app: what was sent away by hand is forgotten.
        if scene.occluded && self.habit.mode != Mode::Stays {
            self.dismissed = false;
        }
        if self.preview_until.is_some() || self.fullscreen || self.habit.mode != Mode::Smart {
            return None;
        }
        match self.wanted() {
            Some(true) => {
                if !self.out {
                    self.show_at = Some(now + CLEAR);
                }
                None
            }
            Some(false) => {
                self.show_at = None;
                if self.pointer || self.busy {
                    return None;
                }
                self.tuck()
            }
            None => {
                self.show_at = None;
                None
            }
        }
    }

    /// Asked for by hand: the notch, the tray, a shortcut, the edge.
    pub(crate) fn summon(&mut self, now: Instant) -> Option<Move> {
        if self.fullscreen {
            return None;
        }
        self.dismissed = false;
        self.summoned = true;
        self.visited = self.pointer;
        self.forget_at = Some(now + UNVISITED);
        self.come()
    }

    /// The pointer came to the notch or to the edge.
    pub(crate) fn beckon(&mut self, pushed: bool, now: Instant) -> Option<Move> {
        if self.fullscreen || self.out || !self.habit.hover {
            return None;
        }
        if pushed {
            return self.summon(now);
        }
        self.dismissed = false;
        let come = self.come();
        self.leave(now);
        come
    }

    pub(crate) fn toggle(&mut self, now: Instant) -> Option<Move> {
        if self.fullscreen {
            return None;
        }
        if !self.out {
            return self.summon(now);
        }
        self.summoned = false;
        self.dismissed = true;
        // Sent away by hand, whatever is being done to it.
        self.kept_until = None;
        self.tuck()
    }

    /// When something is due by itself.
    pub(crate) fn next(&self) -> Option<Instant> {
        [
            self.hide_at,
            self.show_at,
            self.forget_at,
            self.preview_until,
            self.kept_until,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub(crate) fn due(&mut self, now: Instant) -> Option<Move> {
        let is = |at: Option<Instant>| at.is_some_and(|at| now >= at);
        if is(self.preview_until) {
            self.preview_until = None;
            return self.begin(self.habit, now);
        }
        if is(self.kept_until) {
            self.kept_until = None;
            self.leave(now);
            self.return_soon(now);
        }
        if is(self.forget_at) {
            self.forget_at = None;
            if self.summoned && !self.visited && !self.busy {
                self.summoned = false;
                self.leave(now);
            }
        }
        if is(self.show_at) {
            self.show_at = None;
            if !self.fullscreen && self.wanted() == Some(true) {
                self.summoned = false;
                return self.come();
            }
        }
        if is(self.hide_at) {
            self.hide_at = None;
            let leaves = !self.fullscreen && self.wanted() == Some(false);
            if leaves && !self.pointer && !self.busy {
                return self.tuck();
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAIT: Duration = Duration::from_millis(650);

    fn dock(mode: Mode, hover: bool) -> (Comings, Instant) {
        let now = Instant::now();
        let habit = Habit {
            mode,
            hover,
            leaves_fullscreen: true,
            delay: WAIT,
        };
        let mut dock = Comings::default();
        assert_eq!(dock.begin(habit, now), Some(Move::ComeOut));
        (dock, now)
    }
    fn scene(edit: impl Fn(&mut Scene)) -> Scene {
        let mut scene = Scene::default();
        edit(&mut scene);
        scene
    }
    fn covered() -> Scene {
        scene(|s| s.occluded = true)
    }

    #[test]
    fn it_knows_whether_the_taskbar_is_under_it() {
        let whole = [0.0, 0.0, 1920.0, 1080.0];
        assert!(beside("bottom", [0.0, 0.0, 1920.0, 1032.0], whole));
        assert!(!beside("bottom", whole, whole), "hidden, or none");
        assert!(!beside("bottom", [0.0, 0.0, 1920.0, 1078.0], whole));
        assert!(!beside("top", [0.0, 0.0, 1920.0, 1032.0], whole));
        assert!(beside("left", [48.0, 0.0, 1872.0, 1080.0], whole));
        // On a second screen, to the left of the first.
        let other = [-1920.0, 0.0, 1920.0, 1080.0];
        assert!(!beside("right", other, other));
    }

    #[test]
    fn one_that_stays_never_leaves_by_itself() {
        let (mut dock, now) = dock(Mode::Stays, true);
        dock.pointer(true, now);
        dock.pointer(false, now);
        assert_eq!(dock.look(covered(), now), None);
        assert_eq!(dock.next(), None);
        assert_eq!(dock.toggle(now), Some(Move::Tuck), "but it can be sent");
        assert_eq!(dock.toggle(now), Some(Move::ComeOut));
    }

    #[test]
    fn it_never_leaves_from_under_the_hand() {
        let (mut dock, now) = dock(Mode::Edge, true);
        dock.pointer(true, now);
        assert_eq!(dock.due(now + WAIT * 4), None);
        dock.pointer(false, now);
        dock.busy(true, now);
        assert_eq!(dock.due(now + WAIT), None, "a menu is open");
        dock.busy(false, now + WAIT);
        assert_eq!(dock.due(now + WAIT + WAIT / 2), None);
        assert_eq!(dock.due(now + WAIT * 2), Some(Move::Tuck));
        // Coming back in time cancels it.
        assert_eq!(dock.beckon(false, now), Some(Move::ComeOut));
        dock.pointer(true, now);
        assert_eq!(dock.due(now + WAIT * 9), None);
    }

    #[test]
    fn a_smart_one_leaves_for_a_window_and_returns_once_it_is_really_clear() {
        let (mut dock, now) = dock(Mode::Smart, true);
        assert_eq!(dock.look(covered(), now), Some(Move::Tuck));
        assert_eq!(dock.look(Scene::default(), now), None);
        assert_eq!(dock.look(covered(), now), None, "a passing gap");
        assert_eq!(dock.due(now + CLEAR * 2), None);
        dock.look(Scene::default(), now);
        assert_eq!(dock.due(now + CLEAR), Some(Move::ComeOut));
    }

    #[test]
    fn with_a_click_it_waits_to_be_asked_except_on_the_desktop() {
        let (mut dock, now) = dock(Mode::Smart, false);
        dock.look(covered(), now);
        dock.look(Scene::default(), now);
        assert_eq!(dock.due(now + CLEAR * 2), None);
        assert_eq!(dock.beckon(true, now), None, "nor does the edge bring it");
        dock.look(scene(|s| s.desktop = true), now);
        assert_eq!(dock.due(now + CLEAR), Some(Move::ComeOut));
    }

    #[test]
    fn one_that_was_asked_for_stays_until_it_is_used_or_forgotten() {
        let (mut dock, now) = dock(Mode::Smart, false);
        dock.look(covered(), now);
        assert_eq!(dock.summon(now), Some(Move::ComeOut));
        assert_eq!(dock.due(now + WAIT * 2), None);
        dock.pointer(true, now);
        dock.pointer(false, now);
        assert_eq!(dock.due(now + WAIT), Some(Move::Tuck));
        assert_eq!(dock.summon(now), Some(Move::ComeOut));
        assert_eq!(dock.due(now + UNVISITED), None);
        assert_eq!(dock.due(now + UNVISITED + WAIT), Some(Move::Tuck));
    }

    #[test]
    fn sent_away_by_hand_only_asking_or_going_back_to_work_undoes_it() {
        let (mut dock, now) = dock(Mode::Smart, true);
        assert_eq!(dock.toggle(now), Some(Move::Tuck));
        dock.look(scene(|s| s.away = false), now);
        assert_eq!(dock.due(now + CLEAR * 2), None);
        dock.look(covered(), now);
        dock.look(Scene::default(), now);
        assert_eq!(dock.due(now + CLEAR), Some(Move::ComeOut));
    }

    #[test]
    fn a_game_takes_the_screen_and_gives_back_what_there_was() {
        let game = scene(|s| s.fullscreen = true);
        let (mut one, now) = dock(Mode::Edge, true);
        assert_eq!(one.look(game, now), Some(Move::Vanish));
        assert!(!one.out());
        assert_eq!(one.summon(now), None, "not over a game");
        assert_eq!(
            one.look(Scene::default(), now),
            Some(Move::Return { out: true })
        );
        one.due(now + WAIT);
        one.look(game, now);
        assert_eq!(
            one.look(Scene::default(), now),
            Some(Move::Return { out: false })
        );
        let (mut stays, now) = dock(Mode::Stays, true);
        stays.habit.leaves_fullscreen = false;
        assert_eq!(stays.look(game, now), None);
        assert!(stays.out());
    }

    #[test]
    fn quiet_time_and_chosen_apps_keep_it_away_in_every_mode() {
        let (mut dock, now) = dock(Mode::Stays, true);
        assert_eq!(dock.quiet(true, now), None);
        assert_eq!(dock.due(now + WAIT), Some(Move::Tuck));
        assert_eq!(dock.quiet(false, now), Some(Move::ComeOut));
        dock.look(scene(|s| s.away = true), now);
        assert_eq!(dock.due(now + WAIT), Some(Move::Tuck));
        assert_eq!(dock.summon(now), Some(Move::ComeOut));
        assert_eq!(dock.look(Scene::default(), now), None);
    }

    #[test]
    fn it_does_not_leave_while_it_is_changed_nor_at_once_after() {
        let more = Duration::from_secs(5);
        for mode in [Mode::Edge, Mode::Smart] {
            let (mut dock, now) = dock(mode, true);
            dock.look(covered(), now);
            dock.summon(now);
            dock.busy(true, now);
            dock.keep(Some(more), now);
            // Her panel shuts, and the pointer is elsewhere.
            dock.busy(false, now);
            assert_eq!(dock.due(now + WAIT * 4), None, "{mode:?}: it is changing");
            let end = now + WAIT * 5;
            dock.keep(None, end);
            assert_eq!(dock.due(end + more / 2), None, "{mode:?}: it is looked at");
            assert_eq!(dock.due(end + more), None);
            assert_eq!(dock.due(end + more + WAIT), Some(Move::Tuck), "{mode:?}");
            // By hand it goes whenever it is told.
            dock.summon(end);
            dock.keep(Some(more), end);
            assert_eq!(dock.toggle(end), Some(Move::Tuck));
        }
    }

    #[test]
    fn a_new_place_is_seen_even_with_a_window_over_it() {
        let (mut dock, now) = dock(Mode::Smart, true);
        dock.look(covered(), now);
        assert_eq!(dock.preview(now), Some(Move::ComeOut));
        assert_eq!(dock.due(now + WAIT), None);
        assert_eq!(dock.due(now + PREVIEW), Some(Move::Tuck));
    }

    #[test]
    fn nothing_moves_while_the_screen_is_captured() {
        let (mut dock, now) = dock(Mode::Edge, true);
        dock.still(true, now);
        assert_eq!(dock.look(scene(|s| s.fullscreen = true), now), None);
        assert_eq!(dock.due(now + WAIT * 2), None);
    }

    /// Everything that can happen to it, in every order: all the states there
    /// are, and not only those somebody thought of.
    mod all {
        use super::*;
        use std::collections::{HashSet, VecDeque};

        /// The state. Of its times, which comes first: how long is left of each
        /// changes nothing.
        fn key(c: &Comings) -> String {
            let times = [
                c.hide_at,
                c.show_at,
                c.forget_at,
                c.preview_until,
                c.kept_until,
            ];
            let mut order: Vec<_> = times.iter().flatten().collect();
            order.sort();
            order.dedup();
            let nth =
                |at: &Option<Instant>| at.and_then(|at| order.iter().position(|one| **one == at));
            let is = [
                c.out,
                c.quiet,
                c.still,
                c.pointer,
                c.busy,
                c.summoned,
                c.visited,
                c.dismissed,
                c.fullscreen,
                c.was_out,
                c.kept.is_some(),
            ];
            format!("{is:?}{:?}{:?}", c.scene, times.each_ref().map(nth))
        }

        fn scenes() -> [Scene; 5] {
            [
                Scene::default(),
                covered(),
                scene(|s| s.desktop = true),
                scene(|s| s.away = true),
                scene(|s| s.fullscreen = true),
            ]
        }

        /// What can happen: its name, and what is told to do.
        fn happens(dock: &mut Comings, what: usize, now: &mut Instant) -> Option<Move> {
            match what {
                0 | 1 => dock.pointer(what == 0, *now),
                2 | 3 => dock.busy(what == 2, *now),
                4 => dock.done(*now),
                5 | 6 => return dock.quiet(what == 5, *now),
                7 | 8 => dock.still(what == 7, *now),
                9 => return dock.summon(*now),
                10 | 11 => return dock.beckon(what == 10, *now),
                12 => return dock.toggle(*now),
                13 => return dock.preview(*now),
                14..=18 => return dock.look(scenes()[what - 14], *now),
                19 => dock.keep(Some(WAIT * 4), *now),
                20 => dock.keep(None, *now),
                _ => {
                    // Time goes by until the next thing that is due.
                    *now = dock.next()?.max(*now);
                    return dock.due(*now);
                }
            }
            None
        }
        const NAMES: [&str; 22] = [
            "in", "out", "busy", "free", "done", "quiet", "loud", "still", "moves", "summon",
            "push", "edge", "toggle", "preview", "clear", "covered", "desktop", "away", "game",
            "changes", "changed", "waits",
        ];

        /// Left alone, nothing over it and nothing of it open, it ends where it
        /// should be.
        fn settles(mut dock: Comings, mut now: Instant, how: &str) {
            if dock.pointer {
                dock.pointer(false, now);
            }
            if dock.busy {
                dock.busy(false, now);
            }
            if dock.still {
                dock.still(false, now);
            }
            dock.keep(None, now);
            for _ in 0..12 {
                if dock.next().is_none() {
                    break;
                }
                happens(&mut dock, 21, &mut now);
            }
            assert!(dock.next().is_none(), "it never rests: {how}\n{dock:?}");
            if let Some(out) = dock.wanted() {
                assert_eq!(
                    dock.out(),
                    out,
                    "left where it should not be: {how}\n{dock:?}"
                );
            }
        }

        #[test]
        fn it_is_never_stuck_whatever_happens_and_in_any_order() {
            for (mode, hover) in [
                (Mode::Stays, true),
                (Mode::Smart, true),
                (Mode::Smart, false),
                (Mode::Edge, true),
                (Mode::Edge, false),
            ] {
                let (first, now) = dock(mode, hover);
                let mut seen = HashSet::from([key(&first)]);
                let mut left = VecDeque::from([(first, now, String::new())]);
                while let Some((dock, now, how)) = left.pop_front() {
                    settles(dock.clone(), now, &format!("{mode:?} {hover}:{how}"));
                    let mut asked = dock.clone();
                    asked.summon(now);
                    assert!(
                        asked.out() || asked.fullscreen,
                        "asked for and not there: {how}"
                    );
                    for (what, name) in NAMES.iter().enumerate() {
                        let (mut next, mut later) = (dock.clone(), now);
                        let was = next.out();
                        let told = happens(&mut next, what, &mut later);
                        let is = next.out();
                        // What is told to the windows is what it believes.
                        let right = match told {
                            None => was == is,
                            Some(Move::ComeOut) => !was && is,
                            Some(Move::Tuck | Move::Vanish) => !is,
                            Some(Move::Return { out }) => out == is,
                        };
                        assert!(right, "{told:?}, from {was} to {is}: {mode:?} {how} {name}");
                        if seen.insert(key(&next)) {
                            left.push_back((next, later, format!("{how} {name}")));
                        }
                    }
                }
                println!("{mode:?} {hover}: {} states", seen.len());
            }
        }
    }
}
