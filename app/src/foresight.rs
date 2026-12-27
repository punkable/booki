//! Learns what someone opens next: which app comes to the front at about this
//! hour on most days, which one after another, and which when the headphones
//! go on or another screen is there. When it is sure, the dock offers that app
//! before it is looked for.
//!
//! It keeps the score: what it offered was opened soon, or it was not. What
//! fails is offered less, and what comes right more, each app and each reason
//! by itself. A habit of these days weighs more than one of weeks ago.
//!
//! What it keeps is a day, an hour and the program, for four weeks, on this PC
//! (`brain.rs`): never a title, a document or an address. "Clear history"
//! deletes it, and with recommendations off nothing is noted.
use crate::bar::{self, News};
use crate::{app_catalog, app_shelf, brain, clock, config, programs, util, win};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
/// A habit of so many days ago weighs half.
const FADES: f64 = 14.0;
/// What is offered is opened within this long, or it was not what was wanted.
const WAIT_MS: i64 = 30 * 60_000;
/// How many times it has to be offered to weigh as much as the habit itself.
const HABIT: f64 = 4.0;
/// The last ones it is judged by.
const JUDGED: usize = 20;
/// It says how often it is right once there are these many.
const ENOUGH: usize = 5;

type Days = BTreeSet<u32>;

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
pub(crate) struct Memory {
    /// Program → day → the hours it was used, one bit each.
    used: BTreeMap<String, BTreeMap<u32, u32>>,
    /// "a\nb" → the days b came to the front soon after a.
    after: BTreeMap<String, Days>,
    /// Programs that were offered and sent away.
    never: BTreeSet<String>,
    /// What happened around → the days it did ("headphones", "screen").
    signs: BTreeMap<String, Days>,
    /// "reason\nprogram" → how it went when it was offered for that.
    tried: BTreeMap<String, Tried>,
    /// Whether the last ones were right, the newest at the end.
    judged: Vec<bool>,
}

/// Something that happens around the PC and says what comes next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sign {
    Headphones,
    Screen,
}
impl Sign {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Headphones => "headphones",
            Self::Screen => "screen",
        }
    }
    /// As if it were the program before. No program is called like this.
    fn before(self) -> String {
        format!("@{}", self.name())
    }
}

/// How often what was offered was opened. Old times fade.
#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
struct Tried {
    right: f64,
    wrong: f64,
    day: u32,
}
impl Tried {
    fn now(self, day: u32) -> Self {
        let left = fades(day, self.day);
        Self {
            right: self.right * left,
            wrong: self.wrong * left,
            day,
        }
    }
    /// The habit says `share`; what came of offering it corrects that.
    fn sure(self, share: f64, day: u32) -> f64 {
        let Self { right, wrong, .. } = self.now(day);
        (share * HABIT + right) / (HABIT + right + wrong)
    }
}

fn fades(day: u32, then: u32) -> f64 {
    0.5_f64.powf(f64::from(day.saturating_sub(then)) / FADES)
}
/// So many days, the newest counting whole.
fn weigh<'a>(days: impl Iterator<Item = &'a u32>, day: u32) -> f64 {
    days.map(|then| fades(day, *then)).sum()
}

/// What was offered and nobody knows yet whether it was right.
#[derive(Debug, PartialEq)]
struct Offer {
    program: String,
    why: Why,
    at: i64,
    /// Something else was used meanwhile: somebody was there.
    passed: bool,
}

/// The offers that wait for their answer.
#[derive(Default, Debug)]
struct Offers(Vec<Offer>);
impl Offers {
    /// The same one, offered again before it is answered, is one.
    fn make(&mut self, program: &str, why: &Why, now: i64) {
        if !self.0.iter().any(|one| one.program == program) {
            self.0.push(Offer {
                program: program.into(),
                why: why.clone(),
                at: now,
                passed: false,
            });
        }
    }
    /// A program came to the front, or time went by. Gives what is known now:
    /// each offer and whether it was right. One that nobody was there for says
    /// nothing.
    fn see(&mut self, front: Option<&str>, now: i64) -> Vec<(Offer, bool)> {
        let mut known = Vec::new();
        for mut one in std::mem::take(&mut self.0) {
            let late = now - one.at > WAIT_MS;
            if !late && front == Some(one.program.as_str()) {
                known.push((one, true));
            } else if !late {
                one.passed |= front.is_some();
                self.0.push(one);
            } else if one.passed {
                known.push((one, false));
            }
        }
        known
    }
}

#[derive(Debug, PartialEq, Clone)]
enum Why {
    Hour,
    After(String),
    With(Sign),
}
impl Why {
    /// What it is judged by: each reason for each app.
    fn key(&self, program: &str) -> String {
        match self {
            Self::Hour => format!("hour\n{program}"),
            Self::After(_) => format!("after\n{program}"),
            Self::With(sign) => format!("{}\n{program}", sign.name()),
        }
    }
}

/// How things are now.
#[derive(Clone, Copy, Default)]
struct Moment<'a> {
    front: Option<&'a str>,
    /// What happened a moment ago.
    sign: Option<Sign>,
    day: u32,
    hour: u32,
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
    /// Program → day → the hours it was used, one bit each.
    pub(crate) fn used(&self) -> &BTreeMap<String, BTreeMap<u32, u32>> {
        &self.used
    }
    /// "a\nb" → the days b came to the front soon after a.
    pub(crate) fn after(&self) -> &BTreeMap<String, Days> {
        &self.after
    }

    pub(crate) fn note(&mut self, program: &str, before: Option<&str>, day: u32, hour: u32) {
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
        for days in self.signs.values_mut() {
            days.retain(old);
        }
        self.signs.retain(|_, days| !days.is_empty());
        self.tried.retain(|_, tried| old(&tried.day));
    }

    /// The headphones went on, or another screen is there.
    fn feel(&mut self, sign: Sign, day: u32) {
        self.signs
            .entry(sign.name().into())
            .or_default()
            .insert(day);
    }

    /// And this came after it. The programs of a while all count: with the
    /// headphones on, the music may not be the first.
    fn follows(&mut self, sign: Sign, program: &str, day: u32) {
        let pair = format!("{}\n{program}", sign.before());
        self.after.entry(pair).or_default().insert(day);
    }

    fn judge(&mut self, offer: &Offer, right: bool, day: u32) {
        let tried = self.tried.entry(offer.why.key(&offer.program)).or_default();
        *tried = tried.now(day);
        if right {
            tried.right += 1.0;
        } else {
            tried.wrong += 1.0;
        }
        self.judged.push(right);
        let over = self.judged.len().saturating_sub(JUDGED);
        self.judged.drain(..over);
    }

    /// How many of the last ones were right, once that says something.
    fn score(&self) -> Option<(usize, usize)> {
        let right = self.judged.iter().filter(|right| **right).count();
        (self.judged.len() >= ENOUGH).then_some((right, self.judged.len()))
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

    /// Every app there is a reason for now: how sure it is (0–1), on how many
    /// days it was so, and why.
    fn reasons(&self, now: Moment) -> Vec<(f64, usize, String, Why)> {
        let Moment { day, hour, .. } = now;
        let mut all = Vec::new();
        let mut add = |of: f64, days: &[u32], program: &str, why: Why| {
            let share = (weigh(days.iter(), day) / of.max(f64::MIN_POSITIVE)).min(1.0);
            let tried = self.tried.get(&why.key(program)).copied();
            let sure = tried.unwrap_or_default().sure(share, day);
            all.push((sure, days.len(), program.to_string(), why));
        };
        let mut follow = |before: &str, of: f64, why: Why| {
            let own = format!("{before}\n");
            let pairs = self.after.range(own.clone()..);
            for (pair, days) in pairs.take_while(|(pair, _)| pair.starts_with(&own)) {
                let days: Vec<u32> = days.iter().filter(|then| **then != day).copied().collect();
                add(of, &days, &pair[own.len()..], why.clone());
            }
        };
        if let Some(front) = now.front {
            let days = self.used.get(front).into_iter().flat_map(BTreeMap::keys);
            let of = weigh(days.filter(|then| **then != day), day);
            follow(front, of, Why::After(front.into()));
        }
        if let Some(sign) = now.sign {
            let days = self.signs.get(sign.name()).into_iter().flatten();
            let of = weigh(days.filter(|then| **then != day), day);
            follow(&sign.before(), of, Why::With(sign));
        }
        let of = weigh(self.active(day, hour).iter(), day);
        for (program, days) in &self.used {
            // Done for today.
            if days.get(&day).is_some_and(|hours| around(*hours, hour)) {
                continue;
            }
            let like = days.iter().filter(|(then, hours)| {
                **then != day && weekend(**then) == weekend(day) && around(**hours, hour)
            });
            let like: Vec<u32> = like.map(|(then, _)| *then).collect();
            if !like.is_empty() {
                add(of, &like, program, Why::Hour);
            }
        }
        all
    }

    /// The app most likely to be opened now, if it is likely enough.
    fn next(&self, now: Moment, skip: &BTreeSet<String>) -> Option<(String, Why)> {
        // What just happened says more than what was in front, and that more
        // than the hour: the first wins a tie.
        let rank = |why: &Why| match why {
            Why::With(_) => 0.02,
            Why::After(_) => 0.01,
            Why::Hour => 0.0,
        };
        let open = |program: &String| !skip.contains(program) && !self.never.contains(program);
        self.reasons(now)
            .into_iter()
            .filter(|(sure, days, program, _)| *days >= DAYS && *sure >= SURE && open(program))
            .max_by(|a, b| (a.0 + rank(&a.3)).total_cmp(&(b.0 + rank(&b.3))))
            .map(|(.., program, why)| (program, why))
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

static FRONT: Mutex<Option<Sender<Beat>>> = Mutex::new(None);
static NOW: Mutex<Option<Suggestion>> = Mutex::new(None);
/// The program in front, for who asks what comes next.
static LAST: Mutex<Option<String>> = Mutex::new(None);

enum Beat {
    /// A window came to the front; none: think again.
    Front(Option<isize>),
    Sign(Sign),
}

fn tell(beat: Beat) {
    if let Some(sender) = &*FRONT.lock().unwrap_or_else(|e| e.into_inner()) {
        let _ = sender.send(beat);
    }
}
/// A window came to the front, or None to think again without one: the dock
/// or what may be suggested has changed.
pub(crate) fn front(hwnd: Option<isize>) {
    tell(Beat::Front(hwnd));
}

/// Windows says that what sounds, or the screens, are others. Only what comes
/// is a sign; what goes, and how it was when Booki began, is not.
#[cfg(windows)]
pub(crate) fn around_changed(what: Sign) {
    static WAS: Mutex<[Option<bool>; 2]> = Mutex::new([None, None]);
    let is = match what {
        Sign::Headphones => win::headphones_on(),
        Sign::Screen => crate::dock_window::displays().len() > 1,
    };
    let mut was = WAS.lock().unwrap_or_else(|e| e.into_inner());
    let was = was[what as usize].replace(is);
    if was == Some(false) && is {
        tell(Beat::Sign(what));
    }
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub(crate) struct Suggestion {
    pub program: String,
    pub name: String,
    pub path: String,
    /// The app it usually follows, if that is why.
    pub after: Option<String>,
    /// What just happened, if that is why: "headphones" or "screen".
    pub with: String,
}

/// Program → how it is called and opened.
type Apps = HashMap<String, (String, String)>;

/// How a program is called and where it is, if it is one of the installed apps.
pub(crate) fn named(program: &str) -> Option<(String, String)> {
    catalog().get(program).cloned()
}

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

/// What is likely now, for the launcher: where each app is and how sure it is
/// (0–1). It only puts one before another that is as good.
pub(crate) fn likely() -> Vec<(String, f32)> {
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let now = clock::local_now();
    let now = Moment {
        front: last.as_deref(),
        sign: None,
        day: now.day_number(),
        hour: now.minute / 60,
    };
    let found = brain::read(|all| all.next.reasons(now));
    let apps = catalog();
    let mut best: BTreeMap<&str, f32> = BTreeMap::new();
    for (sure, days, program, _) in &found {
        // Twice is little, and enough to break a tie.
        if let Some((_, path)) = apps.get(program).filter(|_| *days >= 2) {
            let most = best.entry(path).or_default();
            *most = most.max(*sure as f32);
        }
    }
    best.into_iter()
        .map(|(path, sure)| (path.to_string(), sure))
        .collect()
}

fn suggest(now: Moment, windows: &[win::WindowInfo]) -> Option<(Suggestion, Why)> {
    let cfg = config::snapshot();
    if !cfg.usage_recommendations_enabled || !cfg.suggest_next {
        return None;
    }
    let next = |skip: &BTreeSet<String>| brain::read(|all| all.next.next(now, skip));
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
    let after = match &why {
        Why::After(before) => Some(apps.get(before)?.0.clone()),
        _ => None,
    };
    let with = match &why {
        Why::With(sign) => sign.name().into(),
        _ => String::new(),
    };
    let one = Suggestion {
        program,
        name,
        path,
        after,
        with,
    };
    Some((one, why))
}

pub(crate) fn start() {
    let (sender, beats) = channel::<Beat>();
    *FRONT.lock().unwrap_or_else(|e| e.into_inner()) = Some(sender);
    // How it is now is not news.
    #[cfg(windows)]
    for sign in [Sign::Headphones, Sign::Screen] {
        crate::util::quietly(move || around_changed(sign));
    }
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
    crate::util::quietly(move || {
        let mut last: Option<(String, Instant)> = None;
        let mut signed: Option<(Sign, Instant)> = None;
        let mut offers = Offers::default();
        loop {
            // Once an hour even if nothing moves: the hour itself is a reason.
            let until = Duration::from_secs(60 * u64::from(61 - clock::local_now().minute % 60));
            let mut hwnd = None;
            let mut signs = Vec::new();
            let mut wait = until;
            loop {
                match beats.recv_timeout(wait) {
                    Ok(Beat::Front(newer)) => hwnd = newer.or(hwnd),
                    Ok(Beat::Sign(sign)) => signs.push(sign),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                // Passing over a window is not using it; without one, at once.
                if hwnd.is_none() {
                    break;
                }
                wait = SETTLE;
            }
            let cfg = config::snapshot();
            let windows = win::list_windows();
            let now = clock::local_now();
            let (day, hour) = (now.day_number(), now.minute / 60);
            let learns = cfg.usage_recommendations_enabled;
            for sign in signs.into_iter().filter(|_| learns) {
                signed = Some((sign, Instant::now()));
                brain::change(|all| {
                    all.next.feel(sign, day);
                    true
                });
            }
            signed = signed.filter(|(_, at)| at.elapsed() < SOON);
            let window = windows
                .iter()
                .find(|window| Some(window.hwnd) == hwnd && !window.exe.is_empty())
                .filter(|window| !app_shelf::is_tool(&window.exe, &window.exe));
            let program = window.map(|window| programs::of_window(window).key);
            let ms = clock::now_ms();
            if !learns {
                (last, signed) = (None, None);
                offers = Offers::default();
            } else {
                let known = offers.see(program.as_deref(), ms);
                if !known.is_empty() {
                    brain::change(|all| {
                        for (offer, right) in &known {
                            all.next.judge(offer, *right, day);
                        }
                        true
                    });
                }
            }
            if let Some(program) = program.filter(|_| learns) {
                if last.as_ref().map(|(before, _)| before) != Some(&program) {
                    let before = last
                        .as_ref()
                        .filter(|(_, at)| at.elapsed() < SOON)
                        .map(|(before, _)| before.as_str());
                    brain::change(|all| {
                        all.next.note(&program, before, day, hour);
                        if let Some((sign, _)) = signed {
                            all.next.follows(sign, &program, day);
                        }
                        true
                    });
                    last = Some((program, Instant::now()));
                }
            }
            let front = last.as_ref().map(|(front, _)| front.clone());
            LAST.lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone_from(&front);
            let moment = Moment {
                front: front.as_deref(),
                sign: signed.map(|(sign, _)| sign),
                day,
                hour,
            };
            let found = suggest(moment, &windows);
            if let Some((next, why)) = &found {
                offers.make(&next.program, why, ms);
            }
            let next = found.map(|(next, _)| next);
            let changed = {
                let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
                let changed = *now != next;
                now.clone_from(&next);
                changed
            };
            if changed {
                bar::hear(News::Guess(next));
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
        brain::change(|all| all.next.never.insert(program));
        front(None);
    })
    .await
}

/// Offer again what was sent away.
pub(crate) async fn suggestions_restore() -> Result<(), String> {
    util::blocking(|| {
        brain::change(|all| {
            all.next.never.clear();
            true
        });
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
    /// One app or sign ("@headphones"), the one that follows it, and where
    /// that one is.
    pairs: Vec<(String, String, String)>,
    dismissed: usize,
    /// How many of the last ones it offered were right.
    score: Option<(usize, usize)>,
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
    pub(crate) fn days_used(&self) -> Used {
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
    brain::read(|all| all.next.days_used())
}

/// What it knows, told plainly, for Settings.
pub(crate) async fn learned() -> Learned {
    util::blocking(|| {
        let apps = catalog();
        brain::read(|all| {
            let memory = &all.next;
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
                    // A sign says its own name; an app, the one people see.
                    let before = match a.starts_with('@') {
                        true => a.into(),
                        false => apps.get(a)?.0.clone(),
                    };
                    Some((days.len(), (before, name, path)))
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
                score: memory.score(),
            }
        })
    })
    .await
    .unwrap_or_default()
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
    fn at(front: Option<&str>, day: u32, hour: u32) -> Moment<'_> {
        Moment {
            front,
            day,
            hour,
            sign: None,
        }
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
        assert!(memory.next(at(None, friday, 9), &none()).is_some());
        assert_eq!(
            memory.next(at(None, friday, 15), &none()),
            None,
            "not at that hour"
        );
        assert_eq!(
            memory.next(at(None, friday + 1, 9), &none()),
            None,
            "a Saturday is another life"
        );
        // Already open or on the bar: the other one. Used already today: nothing.
        let skip = BTreeSet::from(["mail".to_string()]);
        assert_eq!(
            memory.next(at(None, friday, 9), &skip),
            Some(("code".into(), Why::Hour))
        );
        memory.never.insert("code".into());
        assert_eq!(memory.next(at(None, friday, 9), &skip), None);
        memory.note("mail", None, friday, 9);
        assert_eq!(
            memory.next(at(None, friday, 9), &none()),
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
            memory.next(at(Some("figma"), day, 23), &none()),
            Some(("chrome".into(), Why::After("figma".into())))
        );
        assert_eq!(memory.next(at(Some("chrome"), day, 23), &none()), None);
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

    /// Mail at nine on the working days before `day`.
    fn mails(day: u32) -> Memory {
        let mut memory = Memory::default();
        for then in (0..day).filter(|then| !weekend(*then)) {
            memory.note("mail", None, then, 9);
            memory.note("code", None, then, 15);
        }
        memory
    }

    #[test]
    fn what_fails_is_offered_no_more_and_comes_back_when_it_is_right() {
        let day = MONDAY + 14;
        let mut memory = mails(day);
        let offers = |memory: &Memory, day| memory.next(at(None, day, 9), &none()).is_some();
        assert!(offers(&memory, day));
        let offer = Offer {
            program: "mail".into(),
            why: Why::Hour,
            at: 0,
            passed: true,
        };
        memory.judge(&offer, false, day);
        assert!(offers(&memory, day), "one time is no reason to be quiet");
        for _ in 0..2 {
            memory.judge(&offer, false, day);
        }
        assert!(!offers(&memory, day), "three are");
        // Opened by hand, day after day, and with the bad times fading.
        for then in (day..day + 21).filter(|then| !weekend(*then)) {
            memory.note("mail", None, then, 9);
        }
        assert!(offers(&memory, day + 21));
    }

    #[test]
    fn an_offer_is_right_when_it_is_opened_soon_and_says_nothing_with_nobody_there() {
        let mut offers = Offers::default();
        offers.make("mail", &Why::Hour, 0);
        offers.make("mail", &Why::Hour, 1000);
        assert_eq!(offers.0.len(), 1, "it is the same one");
        assert!(offers.see(Some("code"), 60_000).is_empty());
        let known = offers.see(Some("mail"), 120_000);
        assert!(matches!(&known[..], [(one, true)] if one.program == "mail"));
        offers.make("mail", &Why::Hour, 0);
        offers.see(Some("code"), 60_000);
        let known = offers.see(Some("mail"), WAIT_MS + 1);
        assert!(matches!(&known[..], [(_, false)]), "too late to be right");
        offers.make("mail", &Why::Hour, 0);
        assert!(offers.see(None, WAIT_MS * 5).is_empty(), "the PC was alone");
        assert!(offers.0.is_empty());
    }

    #[test]
    fn it_tells_how_often_it_is_right_once_it_can() {
        let mut memory = Memory::default();
        let offer = |right: usize| Offer {
            program: format!("a{right}"),
            why: Why::Hour,
            at: 0,
            passed: true,
        };
        for one in 0..4 {
            memory.judge(&offer(one), true, 100);
        }
        assert_eq!(memory.score(), None);
        memory.judge(&offer(5), false, 100);
        assert_eq!(memory.score(), Some((4, 5)));
        (0..40).for_each(|one| memory.judge(&offer(one), false, 100));
        assert_eq!(memory.score(), Some((0, JUDGED)));
    }

    #[test]
    fn the_headphones_bring_the_music_even_if_it_is_not_the_first() {
        let mut memory = Memory::default();
        let days = [100, 103, 105, 108, 110];
        for day in days {
            memory.feel(Sign::Headphones, day);
            memory.note("mail", None, day, 12);
            memory.follows(Sign::Headphones, "mail", day);
            if day != 100 {
                memory.note("music", None, day, 12);
                memory.follows(Sign::Headphones, "music", day);
            }
        }
        let now = Moment {
            sign: Some(Sign::Headphones),
            ..at(None, 112, 20)
        };
        // Mail is open already.
        let open = BTreeSet::from(["mail".to_string()]);
        assert_eq!(
            memory.next(now, &open),
            Some(("music".into(), Why::With(Sign::Headphones)))
        );
        assert_eq!(memory.next(at(None, 112, 20), &open), None, "only then");
        let screen = Moment {
            sign: Some(Sign::Screen),
            ..now
        };
        assert_eq!(memory.next(screen, &open), None);
    }

    #[test]
    fn a_habit_of_now_weighs_more_than_one_of_weeks_ago() {
        let mut memory = Memory::default();
        let day = MONDAY + 28;
        // Two weeks of one mail program, and then two of another.
        for then in (MONDAY..day).filter(|then| !weekend(*then)) {
            let mail = if then < MONDAY + 14 { "old" } else { "new" };
            memory.note(mail, None, then, 9);
        }
        let next = memory.next(at(None, day, 9), &none());
        assert_eq!(next, Some(("new".into(), Why::Hour)));
        let old = BTreeSet::from(["new".to_string()]);
        assert_eq!(memory.next(at(None, day, 9), &old), None);
    }
}
