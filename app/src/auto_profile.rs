//! Automatic profiles: switch by what is going on (a game, another screen, the
//! headphones) and by schedule. Applied only when the answer changes, so a
//! profile picked by hand stays until something of that changes.
use crate::clock::{self, Moment};
use crate::config::{self, ProfileRules};
use crate::profiles;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_secs(30);
/// A game and the headphones are not waited for as long as an hour is.
const SOON: Duration = Duration::from_secs(4);
/// Looking at something else for a while is still playing.
pub(crate) const STILL: Duration = Duration::from_secs(90);

/// Why a profile is put on by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Why {
    Game,
    Monitor,
    Headphones,
    Schedule,
    Other,
}

impl Why {
    pub(crate) const ALL: [Self; 5] = [
        Self::Game,
        Self::Monitor,
        Self::Headphones,
        Self::Schedule,
        Self::Other,
    ];
    /// The profile of this rule; empty when it has none.
    fn profile(self, rules: &ProfileRules) -> &str {
        match self {
            Self::Game => &rules.game_profile,
            Self::Monitor => &rules.monitor_profile,
            Self::Headphones => &rules.headphones_profile,
            Self::Schedule => &rules.schedule_profile,
            Self::Other => &rules.other_profile,
        }
    }
    /// How it is said, with its hours.
    pub(crate) fn told(self, rules: &ProfileRules, words: &crate::bar::words::Words) -> String {
        let key = match self {
            Self::Game => "prof.why.game",
            Self::Monitor => "prof.why.monitor",
            Self::Headphones => "prof.why.headphones",
            Self::Schedule => "prof.why.schedule",
            Self::Other => "prof.why.other",
        };
        let says = words.with(key, "from", &rules.schedule_from);
        says.replace("{to}", &rules.schedule_to)
    }
}

/// When this profile is put on by itself, the first that counts.
pub(crate) fn when(rules: &ProfileRules, name: &str) -> Option<Why> {
    let mut all = Why::ALL.into_iter();
    all.find(|why| rules.enabled && !name.is_empty() && why.profile(rules) == name)
}

static LAST: Mutex<Option<(String, Why)>> = Mutex::new(None);

/// Why the profile in use is on, when it was not chosen by hand.
pub(crate) fn why(name: &str) -> Option<Why> {
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    last.as_ref()
        .filter(|(of, _)| of == name)
        .map(|(_, why)| *why)
}

/// It was chosen by hand: it is on for that.
pub(crate) fn by_hand() {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// What goes on around that a rule may ask for.
#[derive(Clone, Copy, Default, Debug)]
struct Signs {
    monitors: usize,
    game: bool,
    headphones: bool,
}

/// A range that ends before it starts (22:00 to 06:00) runs overnight, and
/// counts for the day it started.
fn in_schedule(rules: &ProfileRules, now: &Moment) -> bool {
    let or =
        |text: &str, default: &str| clock::minutes_of(if text.is_empty() { default } else { text });
    let (Some(from), Some(to)) = (
        or(&rules.schedule_from, "09:00"),
        or(&rules.schedule_to, "18:00"),
    ) else {
        return false;
    };
    between(from, to, &rules.schedule_days, now)
}

/// Between two times, in minutes, of the days it begins on.
pub(crate) fn between(from: u32, to: u32, days: &[u8], now: &Moment) -> bool {
    let on = |day: u8| days.contains(&day);
    if from < to {
        on(now.day) && (from..to).contains(&now.minute)
    } else if from == to {
        false
    } else if now.minute >= from {
        on(now.day)
    } else {
        now.minute < to && on((now.day + 6) % 7)
    }
}

/// The profile the rules want and why: a game first, then another screen, the
/// headphones, the schedule and the rest. None when they ask for nothing; a
/// deleted one is nothing.
fn wanted(
    rules: &ProfileRules,
    now: &Moment,
    signs: Signs,
    known: &[String],
) -> Option<(String, Why)> {
    let holds = |why: &Why| match why {
        Why::Game => signs.game,
        Why::Monitor => signs.monitors >= 2,
        Why::Headphones => signs.headphones,
        Why::Schedule => in_schedule(rules, now),
        Why::Other => true,
    };
    let mut all = Why::ALL.into_iter().filter(|_| rules.enabled);
    let why = all.find(|why| {
        let name = why.profile(rules);
        !name.is_empty() && known.iter().any(|one| one == name) && holds(why)
    })?;
    Some((why.profile(rules).to_string(), why))
}

/// Share short-lived readings between the independent profile and rule loops.
type Reading<T> = Mutex<Option<(Instant, T)>>;
fn sample<T: Copy>(cache: &Reading<T>, read: impl FnOnce() -> T) -> T {
    let mut value = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, v)) = *value {
        if at.elapsed() < Duration::from_millis(750) {
            return v;
        }
    }
    let v = read();
    *value = Some((Instant::now(), v));
    v
}
pub(crate) fn monitors(wanted: bool) -> usize {
    static COUNT: Reading<usize> = Mutex::new(None);
    if !wanted {
        return 1;
    }
    sample(&COUNT, || crate::dock_window::displays().len().max(1))
}
pub(crate) fn plays() -> bool {
    #[cfg(windows)]
    let dock = crate::dock_window::anchor();
    #[cfg(not(windows))]
    let dock = 0;
    static GAME: Reading<bool> = Mutex::new(None);
    sample(&GAME, || crate::win::foreground_place(dock) == "game")
}

pub(crate) fn worn() -> bool {
    #[cfg(windows)]
    let on = {
        static WORN: Reading<bool> = Mutex::new(None);
        sample(&WORN, crate::win::headphones_on)
    };
    #[cfg(not(windows))]
    let on = false;
    on
}

/// It changed by itself: it is said, with the way back to what there was.
fn say(name: &str, why: Why, before: &str, rules: &ProfileRules) {
    use crate::bar::{words::words, Act, Button, Note};
    let words = words(crate::native_text::current());
    let title = words.with("prof.changed", "name", name);
    let mut buttons = Vec::new();
    if !before.is_empty() {
        let back = Act::Profile(before.into());
        buttons.push(Button::new("undo", words.get("prof.goBack"), back));
    }
    let note = Note::news("copy", title, buttons).says(why.told(rules, words));
    crate::bar::say(note);
}

pub(crate) fn start() {
    let changes = config::changes();
    crate::util::quietly(move || {
        let mut last: Option<Option<(String, Why)>> = None;
        let mut previous: Option<String> = None;
        let mut played: Option<Instant> = None;
        loop {
            let live = config::snapshot();
            let rules = &live.profile_rules;
            let waited = if rules.enabled && live.uses("profiles") {
                let (games, sounds) = (
                    !rules.game_profile.is_empty(),
                    !rules.headphones_profile.is_empty(),
                );
                if games && plays() {
                    played = Some(Instant::now());
                }
                let signs = Signs {
                    monitors: monitors(!rules.monitor_profile.is_empty()),
                    game: games && played.is_some_and(|at| at.elapsed() < STILL),
                    headphones: sounds && worn(),
                };
                if why(&live.last_profile).is_none() {
                    previous = None;
                }
                let want = wanted(rules, &clock::local_now(), signs, &profiles::names());
                if last.as_ref() != Some(&want) {
                    // The first look only finds what there was.
                    let first = last.is_none();
                    last = Some(want.clone());
                    if let Some((name, why)) = want {
                        let there = name == live.last_profile;
                        match (!there).then(|| profiles::lend(&name)) {
                            Some(Err(error)) => {
                                log::warn!("Automatic profile: {error}");
                                last = None; // try again on the next look
                            }
                            changed => {
                                *LAST.lock().unwrap_or_else(|e| e.into_inner()) =
                                    Some((name.clone(), why));
                                if let Some(Ok(before)) = changed {
                                    previous.get_or_insert_with(|| before.clone());
                                    if !first {
                                        say(&name, why, &before, rules);
                                    }
                                }
                            }
                        }
                    } else if rules.other_profile == ":previous" {
                        if let Some(before) = previous.as_ref() {
                            if profiles::switch_to(before, None).is_ok() {
                                by_hand();
                                previous = None;
                            } else {
                                last = None;
                            }
                        }
                    }
                }
                changes.recv_timeout(if games || sounds { SOON } else { LOOK })
            } else {
                previous = None;
                last = None;
                changes.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            if waited == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            while changes.try_recv().is_ok() {}
            // Changed rules are answered afresh, even with the same profile.
            let now = config::snapshot();
            if now.profile_rules != live.profile_rules || now.parts != live.parts {
                last = None;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> ProfileRules {
        ProfileRules {
            enabled: true,
            monitor_profile: "Desk".into(),
            schedule_profile: "Work".into(),
            schedule_from: "09:00".into(),
            schedule_to: "18:00".into(),
            schedule_days: vec![1, 2, 3, 4, 5],
            game_profile: "Play".into(),
            headphones_profile: "Music".into(),
            other_profile: "Home".into(),
        }
    }
    fn at(day: u8, h: u32, m: u32) -> Moment {
        Moment {
            day,
            minute: h * 60 + m,
            date: String::new(),
        }
    }
    fn ask(rules: &ProfileRules, now: Moment, monitors: usize) -> String {
        let signs = Signs {
            monitors,
            ..Signs::default()
        };
        signed(rules, now, signs)
    }
    fn signed(rules: &ProfileRules, now: Moment, signs: Signs) -> String {
        let known = ["Desk", "Work", "Home", "Play", "Music"].map(String::from);
        wanted(rules, &now, signs, &known).map_or(String::new(), |(name, _)| name)
    }

    #[test]
    fn a_game_goes_first_and_each_says_why() {
        let r = rules();
        let signs = |game, headphones| Signs {
            monitors: 1,
            game,
            headphones,
        };
        assert_eq!(signed(&r, at(1, 10, 0), signs(true, true)), "Play");
        assert_eq!(signed(&r, at(1, 10, 0), signs(false, true)), "Music");
        let en = crate::bar::words::words("en");
        let told = |name| when(&r, name).map(|why| why.told(&r, en));
        assert_eq!(told("Work").as_deref(), Some("From 09:00 to 18:00"));
        assert_eq!(told("Play").as_deref(), Some("When you play"));
        assert_eq!((told("Else"), told("")), (None, None));
        let off = ProfileRules {
            enabled: false,
            ..r
        };
        assert_eq!(when(&off, "Work"), None);
    }

    #[test]
    fn monitors_then_schedule_then_the_rest_of_the_time() {
        let r = rules();
        assert_eq!(ask(&r, at(1, 10, 0), 1), "Work");
        assert_eq!(ask(&r, at(1, 18, 0), 1), "Home");
        assert_eq!(ask(&r, at(6, 10, 0), 1), "Home");
        assert_eq!(ask(&r, at(1, 10, 0), 2), "Desk");
    }

    #[test]
    fn overnight_counts_for_the_day_it_started() {
        let r = ProfileRules {
            schedule_from: "22:00".into(),
            schedule_to: "06:00".into(),
            schedule_days: vec![5],
            ..rules()
        };
        assert!(in_schedule(&r, &at(5, 23, 0)));
        assert!(in_schedule(&r, &at(6, 2, 0)));
        assert!(!in_schedule(&r, &at(6, 23, 0)));
        assert!(!in_schedule(&r, &at(5, 2, 0)));
    }

    #[test]
    fn nothing_is_asked_when_off_or_for_a_deleted_profile() {
        let off = ProfileRules {
            enabled: false,
            ..rules()
        };
        assert_eq!(ask(&off, at(1, 10, 0), 1), "");
        let gone = ProfileRules {
            other_profile: "Gone".into(),
            ..rules()
        };
        assert_eq!(ask(&gone, at(6, 10, 0), 1), "");
        assert_eq!(clock::minutes_of("09:30"), Some(570));
        assert_eq!(clock::minutes_of("24:00"), None);
        assert_eq!(clock::minutes_of("nine"), None);
    }
}
