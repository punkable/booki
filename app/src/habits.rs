//! What the dock could suggest: an app used a lot that is not on it, one on it
//! that nobody opens, and apps that are always opened together. Once a minute
//! it notes which *pinned* apps have a window: the day, never a title, a file
//! or a time. It stays in one file on this PC, only while recommendations are
//! on, and "Clear history" deletes it.
use crate::config::{self, PinnedApp};
use crate::{brain, foresight, programs, rhythms, usage, util, win};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const LOOK: Duration = Duration::from_secs(60);
/// Opened within this many looks of each other counts as together.
const TOGETHER_LOOKS: u32 = 10;
const TOGETHER_DAYS: usize = 4;
const REMEMBER_DAYS: u32 = 28;
/// Looked for on this many days, it belongs on the dock.
const SOUGHT_DAYS: usize = 3;
/// Nothing is called unused before knowing the person this long.
const KNOWN_DAYS: u32 = 21;
const UNUSED_DAYS: u32 = 30;

/// "Clear history" was pressed: what is open now was not opened together.
static FORGET: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
pub(crate) struct Habits {
    since: u32,
    /// Program → last day it had a window.
    seen: BTreeMap<String, u32>,
    /// Two programs → the days both were opened at about the same time.
    together: BTreeMap<String, BTreeSet<u32>>,
    /// Program → the days it was looked for in the launcher.
    sought: BTreeMap<String, BTreeSet<u32>>,
}

fn pair(a: &str, b: &str) -> String {
    if a < b {
        format!("{a}\n{b}")
    } else {
        format!("{b}\n{a}")
    }
}

/// What was open at the last look, and when each one was opened.
#[derive(Default)]
struct Session {
    looks: u32,
    open: BTreeSet<String>,
    opened: BTreeMap<String, u32>,
}

impl Habits {
    /// One look at the pinned programs that have a window. True when there is
    /// something new to keep.
    fn note(
        &mut self,
        session: &mut Session,
        open: BTreeSet<String>,
        loose: &BTreeSet<String>,
        day: u32,
    ) -> bool {
        let mut news = false;
        if self.since == 0 {
            self.since = day;
            news = true;
        }
        for program in &open {
            news |= self.seen.insert(program.clone(), day) != Some(day);
        }
        // What was already open when Booki started was not opened together.
        if session.looks > 0 {
            for program in open.difference(&session.open) {
                for (other, at) in &session.opened {
                    if other != program
                        && session.looks - at <= TOGETHER_LOOKS
                        && loose.contains(other)
                        && loose.contains(program)
                    {
                        news |= self
                            .together
                            .entry(pair(program, other))
                            .or_default()
                            .insert(day);
                    }
                }
                session.opened.insert(program.clone(), session.looks);
            }
        }
        session.open = open;
        session.looks += 1;
        for days in self.together.values_mut() {
            days.retain(|&then| day.saturating_sub(then) <= REMEMBER_DAYS);
        }
        self.together.retain(|_, days| !days.is_empty());
        news
    }

    /// Somebody wrote its name to open it: it is wanted and not at hand.
    fn seek(&mut self, program: String, day: u32) -> bool {
        let new = self.sought.entry(program).or_default().insert(day);
        for days in self.sought.values_mut() {
            days.retain(|&then| day.saturating_sub(then) <= REMEMBER_DAYS);
        }
        self.sought.retain(|_, days| !days.is_empty());
        new
    }
    fn is_sought(&self, program: &str) -> bool {
        self.sought.get(program).map_or(0, BTreeSet::len) >= SOUGHT_DAYS
    }

    /// The largest set of these programs in which every two are opened
    /// together, starting from the most frequent pair.
    fn group(&self, loose: &[String]) -> Vec<String> {
        let days = |a: &str, b: &str| self.together.get(&pair(a, b)).map_or(0, BTreeSet::len);
        let mut best: Option<(usize, Vec<String>)> = None;
        for (i, a) in loose.iter().enumerate() {
            for b in &loose[i + 1..] {
                let count = days(a, b);
                if count >= TOGETHER_DAYS && best.as_ref().is_none_or(|(most, _)| count > *most) {
                    best = Some((count, vec![a.clone(), b.clone()]));
                }
            }
        }
        let Some((_, mut group)) = best else {
            return Vec::new();
        };
        for other in loose {
            if group.len() < 6
                && !group.contains(other)
                && group
                    .iter()
                    .all(|member| days(member, other) >= TOGETHER_DAYS)
            {
                group.push(other.clone());
            }
        }
        group
    }

    /// Days without a window, once Booki has been watching long enough.
    fn unused(&self, program: &str, launched: u32, day: u32) -> Option<u32> {
        if self.since == 0 || day.saturating_sub(self.since) < KNOWN_DAYS {
            return None;
        }
        let last = self.seen.get(program).copied().unwrap_or(0).max(launched);
        // Never seen at all: as long as Booki has been here is all it knows.
        let days = day.saturating_sub(last.max(self.since.min(day)));
        let known = if last == 0 { KNOWN_DAYS } else { UNUSED_DAYS };
        (days >= known).then_some(days)
    }
}

/// It was opened by its name in the launcher.
pub(crate) fn seek(path: String) {
    if !config::snapshot().usage_recommendations_enabled {
        return;
    }
    let program = programs::of(&path).key;
    brain::change(|all| all.habits.seek(program, today()));
}

/// Of the person's own calendar, as all that is learned counts: by the world's,
/// an evening in America was tomorrow already.
pub(crate) fn today() -> u32 {
    crate::clock::local_now().day_number()
}

fn apps(pins: &[PinnedApp]) -> impl Iterator<Item = &PinnedApp> {
    pins.iter()
        .filter(|pin| pin.kind == "app" && !pin.path.is_empty())
}

pub(crate) fn start() {
    crate::util::quietly(|| {
        let mut session = Session::default();
        let mut programs: HashMap<String, String> = HashMap::new();
        loop {
            std::thread::sleep(LOOK);
            if FORGET.swap(false, Ordering::Relaxed) {
                session = Session::default();
            }
            let cfg = config::snapshot();
            if !cfg.usage_recommendations_enabled {
                session = Session::default();
                continue;
            }
            let mut program = |pin: &PinnedApp| {
                programs
                    .entry(pin.path.clone())
                    .or_insert_with(|| programs::of(&pin.path).key)
                    .clone()
            };
            let loose: BTreeSet<String> = apps(&cfg.pinned).map(&mut program).collect();
            let mut pinned = loose.clone();
            for group in cfg.pinned.iter().filter(|pin| pin.kind == "group") {
                pinned.extend(apps(&group.children).map(&mut program));
            }
            let open = win::list_windows()
                .iter()
                .map(|window| programs::of_window(window).key)
                .filter(|program| pinned.contains(program))
                .collect();
            brain::change(|all| all.habits.note(&mut session, open, &loose, today()));
        }
    });
}

#[derive(Default)]
pub(crate) struct Ideas {
    /// Used a lot lately and not on the dock: its name, its path, and on how
    /// many days.
    pub(crate) add: Vec<(String, String, usize)>,
    /// Out of how many.
    pub(crate) days: usize,
    /// Pin id → days without opening it.
    pub(crate) unused: Vec<(String, u32)>,
    /// Pin ids that are always opened together.
    pub(crate) group: Vec<String>,
    /// The same few apps at the same hours: its program, its name and its path.
    pub(crate) rhythm: Option<(rhythms::Rhythm, Vec<rhythms::App>)>,
    /// One used nearly every day that is inside a group, and on how many days.
    pub(crate) buried: Option<(String, usize)>,
    /// Two pins that follow each other and are far away, and on how many days.
    pub(crate) follows: Option<([String; 2], [usize; 2])>,
}

/// How a program is called and opened: as it is on the dock, or as Windows has it.
pub(crate) fn known_app(pins: &[PinnedApp], program: &str) -> Option<(String, String)> {
    let mut all = pins
        .iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children));
    let is = |pin: &&PinnedApp| {
        pin.kind == "app" && !pin.path.is_empty() && programs::of(&pin.path).key == program
    };
    let pin = all.find(is).map(|pin| (pin.name.clone(), pin.path.clone()));
    pin.or_else(|| foresight::named(program))
}

/// What is used on many days, this week too, and is nowhere on the dock.
fn missed(
    used: &[usage::UsedApp],
    there: &programs::There,
    (days, sought): (&crate::foresight::Used, impl Fn(&str) -> bool),
    today: u32,
) -> Vec<(String, String, usize)> {
    let mut found: Vec<_> = used
        .iter()
        .filter_map(|app| {
            let key = programs::of(&app.path).key;
            let (times, last) = *days.by.get(&key)?;
            let lately = today.saturating_sub(last) <= 7;
            let tool = crate::app_shelf::is_tool(&app.path, &app.path);
            let wanted = days.often(&key) || (days.knows() && sought(&key));
            let helps = crate::app_shelf::is_helper(&app.name, &app.path);
            let misses = wanted && lately && !tool && !helps && !there.has(&app.path, &app.name);
            misses.then(|| (key, (app.name.clone(), app.path.clone(), times)))
        })
        .collect();
    found.sort_by_key(|(_, (.., times))| std::cmp::Reverse(*times));
    let mut seen = BTreeSet::new();
    found.retain(|(key, _)| seen.insert(key.clone()));
    found.into_iter().map(|(_, app)| app).take(6).collect()
}

/// What OpenCode would be told of how this PC is used, to be read before.
pub(crate) fn summary() -> rhythms::Summary {
    let cfg = config::snapshot();
    if !cfg.usage_recommendations_enabled {
        return Default::default();
    }
    let key = |path: &str| programs::of(path).key;
    let profiles = cfg.uses("profiles") && cfg.profile_rules.schedule_profile.is_empty();
    brain::read(|all| {
        rhythms::Summary::of(&all.next, &cfg.pinned, profiles, &key, &foresight::named)
    })
}

pub(crate) async fn dock_ideas() -> Ideas {
    util::blocking(|| {
        let cfg = config::snapshot();
        if !cfg.usage_recommendations_enabled {
            return Ideas::default();
        }
        let day = today();
        let used = usage::suggestions(200);
        let launched = |program: &str| {
            used.iter()
                .filter(|app| programs::of(&app.path).key == program)
                .map(|app| (app.last_used / 86_400) as u32)
                .max()
                .unwrap_or(0)
        };
        let loose: Vec<(&PinnedApp, String)> = apps(&cfg.pinned)
            .map(|pin| (pin, programs::of(&pin.path).key))
            .collect();
        let there = programs::There::on(&cfg.pinned);
        let days = crate::foresight::days_used();
        let names: Vec<String> = loose.iter().map(|(_, program)| program.clone()).collect();
        let programs = loose
            .iter()
            .map(|(pin, program)| (pin, program, launched(program)));
        let programs: Vec<_> = programs.collect();
        let (group, add, unused) = brain::read(|all| {
            let habits = &all.habits;
            let sought = |program: &str| habits.is_sought(program);
            let unused = programs.iter().filter_map(|(pin, program, launched)| {
                Some((pin.id.clone(), habits.unused(program, *launched, day)?))
            });
            (
                habits.group(&names),
                missed(&used, &there, (&days, sought), day),
                unused.collect(),
            )
        });
        let key = |path: &str| programs::of(path).key;
        let (rhythm, buried, follows) = brain::read(|all| {
            (
                rhythms::rhythm(&all.next, day),
                rhythms::buried(&cfg.pinned, &days, &key),
                rhythms::follows(&cfg.pinned, &all.next, &days, &key),
            )
        });
        let rhythm = rhythm.and_then(|rhythm| {
            let all: Vec<_> = rhythm
                .programs
                .iter()
                .filter_map(|program| {
                    let (name, path) = known_app(&cfg.pinned, program)?;
                    Some((program.clone(), name, path))
                })
                .collect();
            // Without one of them it would be another thing.
            (all.len() == rhythm.programs.len()).then_some((rhythm, all))
        });
        Ideas {
            rhythm,
            buried,
            follows,
            add,
            days: days.days,
            unused,
            group: loose
                .iter()
                .filter(|(_, program)| group.contains(program))
                .map(|(pin, _)| pin.id.clone())
                .collect(),
        }
    })
    .await
    .unwrap_or_default()
}

pub(crate) fn forget() {
    FORGET.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn apps_opened_together_on_several_days_make_a_group() {
        let mut habits = Habits::default();
        let loose = set(&["code", "term", "figma", "mail"]);
        for day in 100..104 {
            let mut session = Session::default();
            // Mail starts with Windows; the rest one after the other.
            habits.note(&mut session, set(&["mail"]), &loose, day);
            habits.note(&mut session, set(&["mail", "code"]), &loose, day);
            habits.note(&mut session, set(&["mail", "code", "term"]), &loose, day);
            for _ in 0..TOGETHER_LOOKS + 1 {
                habits.note(&mut session, set(&["mail", "code", "term"]), &loose, day);
            }
            habits.note(
                &mut session,
                set(&["mail", "code", "term", "figma"]),
                &loose,
                day,
            );
            let ready = day == 103;
            let names: Vec<String> = loose.iter().cloned().collect();
            assert_eq!(habits.group(&names).len(), if ready { 2 } else { 0 });
        }
        assert!(habits.together.keys().all(|key| key == "code\nterm"));
        // Old days are forgotten.
        habits.note(&mut Session::default(), set(&[]), &loose, 200);
        assert!(habits.together.is_empty());
    }

    #[test]
    fn unused_is_only_said_after_knowing_the_person() {
        let mut habits = Habits::default();
        habits.note(&mut Session::default(), set(&["code"]), &set(&[]), 100);
        assert_eq!(habits.unused("old", 0, 110), None);
        assert_eq!(habits.unused("old", 0, 125), Some(25));
        assert_eq!(habits.unused("code", 0, 125), None);
        assert_eq!(habits.unused("code", 0, 140), Some(40));
        assert_eq!(
            habits.unused("code", 130, 140),
            None,
            "Windows saw it start"
        );
    }
}
