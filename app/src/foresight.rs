//! Learns what someone opens next: which app comes to the front at about this
//! hour on most days, and which one after another. When it is sure, the dock
//! offers that app before it is looked for.
//!
//! What it keeps is a day, an hour and the program, for four weeks, in one
//! file on this PC: never a title, a document or an address. "Clear history"
//! deletes it, and with recommendations off nothing is noted.
use crate::host::AppHandle;
use crate::{app_catalog, app_shelf, clock, config, programs, util, win};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const REMEMBER_DAYS: u32 = 28;
/// Passing over a window on the way to another is not using it.
const SETTLE: Duration = Duration::from_secs(4);
/// "After" means soon after.
const SOON: Duration = Duration::from_secs(15 * 60);
/// Nothing is offered before this many days of the same habit…
const DAYS: usize = 4;
/// …nor when it fails more than this often.
const SURE: f64 = 0.6;

type Days = BTreeSet<u32>;

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
struct Memory {
    /// Program → day → the hours it was used, one bit each.
    used: BTreeMap<String, BTreeMap<u32, u32>>,
    /// "a\nb" → the days b came to the front soon after a.
    after: BTreeMap<String, Days>,
    /// Programs that were offered and sent away.
    never: BTreeSet<String>,
}

#[derive(Debug, PartialEq, Clone)]
enum Why {
    Hour,
    After(String),
}

fn weekend(day: u32) -> bool {
    // Day 0 was a Thursday.
    matches!((day + 4) % 7, 0 | 6)
}

fn around(hours: u32, hour: u32) -> bool {
    [hour, (hour + 1) % 24]
        .iter()
        .any(|h| hours & (1 << h) != 0)
}

impl Memory {
    fn note(&mut self, program: &str, before: Option<&str>, day: u32, hour: u32) {
        *self
            .used
            .entry(program.into())
            .or_default()
            .entry(day)
            .or_default() |= 1 << hour;
        if let Some(before) = before.filter(|before| *before != program) {
            self.after
                .entry(format!("{before}\n{program}"))
                .or_default()
                .insert(day);
        }
        let old = |then: &u32| day.saturating_sub(*then) <= REMEMBER_DAYS;
        for days in self.used.values_mut() {
            days.retain(|then, _| old(then));
        }
        self.used.retain(|_, days| !days.is_empty());
        for days in self.after.values_mut() {
            days.retain(old);
        }
        self.after.retain(|_, days| !days.is_empty());
    }

    /// Days like today on which the PC was in use at about this hour.
    fn active(&self, day: u32, hour: u32) -> Days {
        self.used
            .values()
            .flatten()
            .filter(|(then, hours)| {
                **then != day && weekend(**then) == weekend(day) && around(**hours, hour)
            })
            .map(|(then, _)| *then)
            .collect()
    }

    /// The app most likely to be opened now, if it is likely enough.
    fn next(
        &self,
        front: Option<&str>,
        skip: &BTreeSet<String>,
        day: u32,
        hour: u32,
    ) -> Option<(String, Why)> {
        let open = |program: &str| !skip.contains(program) && !self.never.contains(program);
        let mut best: Option<(f64, String, Why)> = None;
        let mut offer = |share: f64, days: usize, program: &str, why: Why| {
            if days >= DAYS && share >= SURE && best.as_ref().is_none_or(|(most, ..)| share > *most)
            {
                best = Some((share, program.to_string(), why));
            }
        };
        if let Some(front) = front {
            let all = self
                .used
                .get(front)
                .map_or(0, |days| days.keys().filter(|then| **then != day).count());
            for (pair, days) in &self.after {
                let Some((before, program)) = pair.split_once('\n') else {
                    continue;
                };
                if before == front && open(program) {
                    let times = days.iter().filter(|then| **then != day).count();
                    // What follows says more than the hour: it wins a tie.
                    offer(
                        times as f64 / all.max(1) as f64 + 0.01,
                        times,
                        program,
                        Why::After(front.into()),
                    );
                }
            }
        }
        let active = self.active(day, hour).len();
        for (program, days) in self.used.iter().filter(|(program, _)| open(program)) {
            let already = days.get(&day).is_some_and(|hours| around(*hours, hour));
            let times = days
                .iter()
                .filter(|(then, hours)| {
                    **then != day && weekend(**then) == weekend(day) && around(**hours, hour)
                })
                .count();
            if !already {
                offer(
                    times as f64 / active.max(1) as f64,
                    times,
                    program,
                    Why::Hour,
                );
            }
        }
        best.map(|(_, program, why)| (program, why))
    }

    /// The hour each program is used on most days, for the ones with a habit.
    fn rhythm(&self) -> Vec<(String, u32, usize)> {
        let mut found: Vec<_> = self
            .used
            .iter()
            .filter_map(|(program, days)| {
                let (hour, times) = (0..24)
                    .map(|hour| {
                        (
                            hour,
                            days.values()
                                .filter(|hours| **hours & (1 << hour) != 0)
                                .count(),
                        )
                    })
                    .max_by_key(|(hour, times)| (*times, 24 - hour))?;
                (times >= DAYS).then(|| (program.clone(), hour, times))
            })
            .collect();
        found.sort_by_key(|(_, _, times)| std::cmp::Reverse(*times));
        found
    }
}

fn file() -> PathBuf {
    config::config_dir().join("foresight.json")
}

static MEMORY: Mutex<Option<Memory>> = Mutex::new(None);
static FRONT: Mutex<Option<Sender<Option<isize>>>> = Mutex::new(None);
static NOW: Mutex<Option<Suggestion>> = Mutex::new(None);

fn memory<T>(act: impl FnOnce(&mut Memory) -> T) -> T {
    let mut memory = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
    act(memory.get_or_insert_with(|| {
        crate::sealed::read(&file())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }))
}

fn keep() {
    if let Ok(bytes) = memory(|memory| serde_json::to_vec(memory)) {
        let _ = crate::sealed::write(&file(), &bytes);
    }
}

/// A window came to the front, or None to think again without one: the dock
/// or what may be suggested has changed.
pub(crate) fn front(hwnd: Option<isize>) {
    if let Some(sender) = &*FRONT.lock().unwrap_or_else(|e| e.into_inner()) {
        let _ = sender.send(hwnd);
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct Suggestion {
    program: String,
    name: String,
    path: String,
    /// The app it usually follows; none when it is about the hour.
    #[serde(skip_serializing_if = "Option::is_none")]
    after: Option<String>,
}

/// Program → how it is called and opened.
type Apps = HashMap<String, (String, String)>;

/// The installed apps, read again every quarter of an hour at most.
fn catalog() -> Apps {
    static KNOWN: Mutex<Option<(Instant, Apps)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, apps)) = known.as_ref() {
        if at.elapsed() < Duration::from_secs(900) {
            return apps.clone();
        }
    }
    let apps: Apps = app_catalog::scan_installed_apps()
        .into_iter()
        .flat_map(|group| group.items)
        .filter(|item| !app_shelf::is_tool(&item.path, &item.path))
        .map(|item| (programs::of(&item.path).key, (item.name, item.path)))
        .collect();
    *known = Some((Instant::now(), apps.clone()));
    apps
}

fn suggest(front: Option<&str>, windows: &[win::WindowInfo]) -> Option<Suggestion> {
    let cfg = config::snapshot();
    if !cfg.usage_recommendations_enabled || !cfg.suggest_next {
        return None;
    }
    let now = clock::local_now();
    let next = |skip: &BTreeSet<String>| {
        memory(|memory| memory.next(front, skip, now.day_number(), now.minute / 60))
    };
    // Most of the time there is no habit for this moment: nothing to look up.
    next(&BTreeSet::new())?;
    let mut skip: BTreeSet<String> = windows
        .iter()
        .filter(|window| !window.exe.is_empty())
        .map(|window| programs::of_window(window).key)
        .collect();
    // On the bar it is in sight already; inside a group it is not.
    skip.extend(
        cfg.pinned
            .iter()
            .filter(|pin| pin.kind == "app" && !pin.path.is_empty())
            .map(|pin| programs::of(&pin.path).key),
    );
    let (program, why) = next(&skip)?;
    let apps = catalog();
    let (name, path) = apps.get(&program)?.clone();
    let after = match why {
        Why::Hour => None,
        Why::After(before) => Some(apps.get(&before)?.0.clone()),
    };
    Some(Suggestion {
        program,
        name,
        path,
        after,
    })
}

pub(crate) fn start(app: &AppHandle) {
    let (sender, fronts) = channel::<Option<isize>>();
    *FRONT.lock().unwrap_or_else(|e| e.into_inner()) = Some(sender);
    let changes = config::changes();
    crate::util::quietly(move || {
        // Only what a suggestion depends on, not every step of a slider.
        let facts = || {
            let cfg = config::snapshot();
            let pins: Vec<String> = cfg.pinned.iter().map(|pin| pin.path.clone()).collect();
            (cfg.suggest_next, cfg.usage_recommendations_enabled, pins)
        };
        let mut last = facts();
        while changes.recv().is_ok() {
            let now = facts();
            if now != last {
                last = now;
                front(None);
            }
        }
    });
    let app = *app;
    crate::util::quietly(move || {
        let mut last: Option<(String, Instant)> = None;
        loop {
            // Once an hour even if nothing moves: the hour itself is a reason.
            let until = Duration::from_secs(60 * u64::from(61 - clock::local_now().minute % 60));
            let mut hwnd = match fronts.recv_timeout(until) {
                Ok(hwnd) => hwnd,
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            while hwnd.is_some() {
                match fronts.recv_timeout(SETTLE) {
                    Ok(newer) => hwnd = newer.or(hwnd),
                    Err(_) => break,
                }
            }
            let cfg = config::snapshot();
            let windows = win::list_windows();
            if !cfg.usage_recommendations_enabled {
                last = None;
            } else if let Some(window) = windows
                .iter()
                .find(|window| Some(window.hwnd) == hwnd && !window.exe.is_empty())
            {
                let program = programs::of_window(window).key;
                if last.as_ref().map(|(before, _)| before) != Some(&program)
                    && !app_shelf::is_tool(&window.exe, &window.exe)
                {
                    let now = clock::local_now();
                    let before = last
                        .as_ref()
                        .filter(|(_, at)| at.elapsed() < SOON)
                        .map(|(before, _)| before.as_str());
                    memory(|memory| {
                        memory.note(&program, before, now.day_number(), now.minute / 60)
                    });
                    keep();
                    last = Some((program, Instant::now()));
                }
            }
            let next = suggest(last.as_ref().map(|(front, _)| front.as_str()), &windows);
            let changed = {
                let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
                let changed = *now != next;
                now.clone_from(&next);
                changed
            };
            if changed {
                let _ = app.emit("booki://suggestion-changed", next);
            }
        }
    });
}

pub(crate) fn suggestion() -> Option<Suggestion> {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Sent away: it is not offered again.
pub(crate) async fn suggestion_dismiss(program: String) -> Result<(), String> {
    util::blocking(move || {
        memory(|memory| memory.never.insert(program));
        keep();
        front(None);
    })
    .await
}

/// Offer again what was sent away.
pub(crate) async fn suggestions_restore() -> Result<(), String> {
    util::blocking(|| {
        memory(|memory| memory.never.clear());
        keep();
        front(None);
    })
    .await
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Learned {
    /// Days it has something from.
    days: usize,
    /// App → the hour it is used on most days.
    hours: Vec<(String, String, u32)>,
    /// One app, the one that follows it, and where that one is.
    pairs: Vec<(String, String, String)>,
    dismissed: usize,
}

/// How many of the last days each program was used on, as Booki saw it: in
/// front and for a while, not only opened. It is what "used a lot" means here:
/// Windows adds up years, and one that was opened today seemed the first.
#[derive(Default, Debug, Clone)]
pub(crate) struct Used {
    /// The days that are known, out of the last ones.
    pub(crate) days: usize,
    /// Program → on how many of them, and the last one.
    pub(crate) by: HashMap<String, (usize, u32)>,
}
/// With fewer days than these nobody knows what somebody uses.
const KNOWN: usize = 5;
impl Used {
    pub(crate) fn knows(&self) -> bool {
        self.days >= KNOWN
    }
    pub(crate) fn of(&self, program: &str) -> usize {
        self.by.get(program).map_or(0, |(days, _)| *days)
    }
    /// One day in four, and never less than three.
    pub(crate) fn often(&self, program: &str) -> bool {
        self.knows() && self.of(program) >= (self.days.div_ceil(4)).max(3)
    }
}
impl Memory {
    fn days_used(&self) -> Used {
        let days: Days = self
            .used
            .values()
            .flat_map(BTreeMap::keys)
            .copied()
            .collect();
        let by = self.used.iter().filter_map(|(program, days)| {
            let last = *days.keys().next_back()?;
            Some((program.clone(), (days.len(), last)))
        });
        Used {
            days: days.len(),
            by: by.collect(),
        }
    }
}
pub(crate) fn days_used() -> Used {
    memory(|memory| memory.days_used())
}

/// What it knows, told plainly, for Settings.
pub(crate) async fn learned() -> Learned {
    util::blocking(|| {
        let apps = catalog();
        memory(|memory| {
            let days: Days = memory
                .used
                .values()
                .flat_map(|days| days.keys().copied())
                .collect();
            let mut pairs: Vec<_> = memory
                .after
                .iter()
                .filter(|(_, days)| days.len() >= DAYS)
                .filter_map(|(pair, days)| {
                    let (a, b) = pair.split_once('\n')?;
                    let (name, path) = apps.get(b)?.clone();
                    Some((days.len(), (apps.get(a)?.0.clone(), name, path)))
                })
                .collect();
            pairs.sort_by_key(|(times, _)| std::cmp::Reverse(*times));
            Learned {
                days: days.len(),
                hours: memory
                    .rhythm()
                    .into_iter()
                    .filter_map(|(program, hour, _)| {
                        let (name, path) = apps.get(&program)?.clone();
                        Some((name, path, hour))
                    })
                    .take(6)
                    .collect(),
                pairs: pairs.into_iter().map(|(_, pair)| pair).take(4).collect(),
                dismissed: memory.never.len(),
            }
        })
    })
    .await
    .unwrap_or_default()
}

pub(crate) fn forget() {
    memory(|memory| *memory = Memory::default());
    let _ = std::fs::remove_file(file());
    front(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 5 January 1970 was a Monday.
    const MONDAY: u32 = 4;

    #[test]
    fn used_a_lot_is_on_many_days_and_not_only_today() {
        let mut memory = Memory::default();
        for day in 100..104 {
            memory.note("editor", None, day, 10);
        }
        assert!(!memory.days_used().often("editor"), "four days are few");
        for day in 104..120 {
            memory.note("editor", None, day, 10);
        }
        memory.note("once", None, 119, 9);
        let used = memory.days_used();
        assert_eq!((used.days, used.of("editor"), used.of("once")), (20, 20, 1));
        assert!(used.often("editor") && !used.often("once") && !used.often("never"));
    }
    fn none() -> BTreeSet<String> {
        BTreeSet::new()
    }

    #[test]
    fn a_daily_hour_becomes_a_suggestion_and_only_then() {
        let mut memory = Memory::default();
        for day in MONDAY..MONDAY + 4 {
            memory.note("mail", None, day, 9);
            memory.note("code", None, day, 10);
        }
        let friday = MONDAY + 4;
        // Both hours touch this one; either is right, and one is offered.
        assert!(memory.next(None, &none(), friday, 9).is_some());
        assert_eq!(
            memory.next(None, &none(), friday, 15),
            None,
            "not at that hour"
        );
        assert_eq!(
            memory.next(None, &none(), friday + 1, 9),
            None,
            "a Saturday is another life"
        );
        // Already open or on the bar: the other one. Used already today: nothing.
        let skip = BTreeSet::from(["mail".to_string()]);
        assert_eq!(
            memory.next(None, &skip, friday, 9),
            Some(("code".into(), Why::Hour))
        );
        memory.never.insert("code".into());
        assert_eq!(memory.next(None, &skip, friday, 9), None);
        memory.note("mail", None, friday, 9);
        assert_eq!(
            memory.next(None, &none(), friday, 9),
            None,
            "done for today"
        );
    }

    #[test]
    fn what_follows_an_app_is_learned_and_an_exception_is_not() {
        let mut memory = Memory::default();
        for day in 0..5 {
            memory.note("figma", None, MONDAY + day, 8 + day * 2);
            memory.note("chrome", Some("figma"), MONDAY + day, 8 + day * 2);
        }
        memory.note("spotify", Some("figma"), MONDAY, 8);
        let day = MONDAY + 7;
        assert_eq!(
            memory.next(Some("figma"), &none(), day, 23),
            Some(("chrome".into(), Why::After("figma".into())))
        );
        assert_eq!(memory.next(Some("chrome"), &none(), day, 23), None);
    }

    #[test]
    fn old_days_are_forgotten() {
        let mut memory = Memory::default();
        memory.note("a", None, 10, 9);
        memory.note("b", Some("a"), 10, 9);
        memory.note("c", None, 10 + REMEMBER_DAYS + 1, 9);
        assert_eq!(memory.used.keys().collect::<Vec<_>>(), ["c"]);
        assert!(memory.after.is_empty());
    }
}
