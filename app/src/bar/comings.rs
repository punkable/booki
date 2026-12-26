//! When the bar is out and when it is tucked into its edge. One rule: showing
//! is always allowed; hiding waits until the person is done with it.
use crate::watch::screen::Scene;
use std::time::{Duration, Instant};

/// The desktop has to stay clear this long: changing windows opens gaps.
const CLEAR: Duration = Duration::from_millis(1100);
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

#[derive(Default, Debug)]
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
        if self.preview_until.is_some() {
            return None;
        }
        if (self.quiet || self.scene.away) && !self.summoned {
            return if self.pointer { None } else { Some(false) };
        }
        if self.habit.mode == Mode::Stays || self.summoned {
            return Some(true);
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

    pub(crate) fn begin(&mut self, habit: Habit, now: Instant) -> Option<Move> {
        self.habit = habit;
        if self.fullscreen {
            return None;
        }
        (self.summoned, self.dismissed) = (false, false);
        // It is seen first and leaves after: one that began away seemed gone.
        if habit.mode == Mode::Smart && self.scene.occluded && !self.scene.desktop {
            return self.tuck();
        }
        let come = self.come();
        self.leave(now);
        come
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
            self.out = self.was_out || self.habit.mode == Mode::Stays || desk;
            self.leave(now);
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
        if scene.occluded {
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
        self.tuck()
    }

    /// When something is due by itself.
    pub(crate) fn next(&self) -> Option<Instant> {
        [
            self.hide_at,
            self.show_at,
            self.forget_at,
            self.preview_until,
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
}
