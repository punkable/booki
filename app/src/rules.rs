//! What Booki does by itself when something happens: "when I play, no
//! notifications and the mouse at 1600". A rule is said once, to OpenCode or by
//! hand; from then on it is worked out here, with nobody's help. When what it
//! waits for is over, all that it changed goes back to how it was.
use crate::bar::words::Words;
use crate::config::{self, PinnedApp};
use crate::{auto_profile, clock};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The most there are, and the most a phrase says.
pub(crate) const MOST: usize = 20;
/// A light that is out, among the profiles there are.
pub(crate) const DARK: &str = "#off";

/// What it waits for.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum When {
    Game,
    /// A program has a window: its name and its path.
    App(String, String),
    Headphones,
    Monitor,
    /// In minutes since midnight, and the days it begins on.
    Hours(u32, u32, Vec<u8>),
    /// The battery of the PC is under this, and does not charge.
    Battery(u8),
}

/// What it does.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum Do {
    Quiet,
    Volume(u32),
    Pause,
    Theme(String),
    Profile(String),
    Lights(String),
    /// How fast the mouse goes, through OpenLogi.
    Pointer(u32),
    Open(String, String),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct Rule {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub when: When,
    pub does: Vec<Do>,
    /// All goes back when it is over.
    pub back: bool,
}

fn minutes(value: &Value) -> Option<u32> {
    clock::minutes_of(value.as_str()?)
}
fn time(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}
fn short(value: &Value, most: usize) -> Option<String> {
    let words: Vec<&str> = value.as_str()?.split_whitespace().collect();
    let text: String = words.join(" ").chars().take(most).collect();
    (!text.is_empty()).then_some(text)
}

impl Rule {
    /// One as it is kept. None: something of it is missing, or is not known.
    pub(crate) fn of(id: &str, all: &Value) -> Option<Self> {
        all.as_object()?;
        let path = |key: &str| all[key].as_str().filter(|text| !text.is_empty());
        let when = match all["when"].as_str().unwrap_or("game") {
            "game" => When::Game,
            "app" => {
                let path = path("app")?.to_string();
                When::App(short(&all["appName"], 80).unwrap_or_default(), path)
            }
            "headphones" => When::Headphones,
            "monitor" => When::Monitor,
            "hours" => {
                let from = minutes(&all["from"]).unwrap_or(22 * 60);
                let to = minutes(&all["to"]).unwrap_or(7 * 60);
                let days = all["days"].as_array().into_iter().flatten();
                let days = days.filter_map(|day| u8::try_from(day.as_u64()?).ok());
                let days: BTreeSet<u8> = days.filter(|day| *day < 7).collect();
                let all = if days.is_empty() {
                    (0..7).collect()
                } else {
                    days
                };
                (from != to).then(|| When::Hours(from, to, all.into_iter().collect()))?
            }
            "battery" => {
                let under = all["battery"].as_f64().unwrap_or(20.0).clamp(5.0, 95.0);
                When::Battery(under.round() as u8)
            }
            _ => return None,
        };
        let mut does = Vec::new();
        if let Some(name) = path("profile") {
            // The first: another profile brings how all the rest is.
            does.push(Do::Profile(name.into()));
        }
        if let Some(theme) = path("theme").filter(|one| matches!(*one, "light" | "dark")) {
            does.push(Do::Theme(theme.into()));
        }
        if all["quiet"] == true {
            does.push(Do::Quiet);
        }
        if let Some(level) = all["volume"].as_f64() {
            does.push(Do::Volume(level.clamp(0.0, 100.0).round() as u32));
        }
        if all["pause"] == true {
            does.push(Do::Pause);
        }
        if let Some(lights) = path("lights") {
            does.push(Do::Lights(lights.into()));
        }
        if let Some(speed) = all["pointer"].as_f64().filter(|speed| *speed >= 50.0) {
            does.push(Do::Pointer(speed.min(32_000.0).round() as u32));
        }
        if let Some(open) = path("open") {
            let name = short(&all["openName"], 80);
            does.push(Do::Open(name.unwrap_or_default(), open.into()));
        }
        Some(Self {
            id: id.into(),
            name: short(&all["name"], 120).unwrap_or_default(),
            on: all["on"] == true,
            when,
            does,
            back: all["back"] != false,
        })
    }

    /// "When you play".
    pub(crate) fn waits(&self, words: &Words) -> String {
        match &self.when {
            When::Game => words.get("rule.when.game").into(),
            When::App(name, _) => words.with("rule.with.app", "app", name),
            When::Headphones => words.get("rule.when.headphones").into(),
            When::Monitor => words.get("rule.when.monitor").into(),
            When::Hours(from, to, days) => {
                let says = words.with("rule.with.hours", "from", &time(*from));
                let says = says.replace("{to}", &time(*to));
                if days.len() == 7 {
                    return says;
                }
                let days = days.iter().map(|day| words.weekday_name(*day));
                let days: Vec<&str> = days.map(|day| day.trim_end_matches('.')).collect();
                format!("{says} ({})", days.join(", "))
            }
            When::Battery(under) => words.with("rule.with.battery", "n", &under.to_string()),
        }
    }

    /// "No notifications · volume at 40 %".
    pub(crate) fn told(&self, words: &Words) -> String {
        let all = self.does.iter().map(|one| match one {
            Do::Quiet => words.get("rule.do.quiet").to_string(),
            Do::Volume(0) => words.get("rule.do.mute").into(),
            Do::Volume(level) => words.with("rule.do.volume", "n", &level.to_string()),
            Do::Pause => words.get("rule.do.pause").into(),
            Do::Theme(theme) if theme == "dark" => words.get("rule.do.dark").into(),
            Do::Theme(_) => words.get("rule.do.light").into(),
            Do::Profile(name) => words.with("rule.do.profile", "name", name),
            Do::Lights(name) if name == DARK => words.get("rule.do.lightsOff").into(),
            Do::Lights(name) => words.with("rule.do.lights", "name", name),
            Do::Pointer(speed) => words.with("rule.do.pointer", "n", &speed.to_string()),
            Do::Open(name, _) => words.with("rule.do.open", "app", name),
        });
        let all: Vec<String> = all.collect();
        if all.is_empty() {
            return words.get("rule.do.none").into();
        }
        all.join(" · ")
    }

    /// It changes something that can go back.
    pub(crate) fn undoes(&self) -> bool {
        let lasts = |one: &Do| !matches!(one, Do::Pause | Do::Open(..));
        self.does.iter().any(lasts)
    }
}

/// All of them, the first that was made first.
pub(crate) fn all(kept: &Map<String, Value>) -> Vec<Rule> {
    let mut all: Vec<Rule> = kept
        .iter()
        .filter_map(|(id, one)| Rule::of(id, one))
        .collect();
    all.sort_by(|a, b| (a.id.len(), &a.id).cmp(&(b.id.len(), &b.id)));
    all
}

/// What there is, for what is said to be told apart from what is made up.
#[derive(Default, Clone)]
pub(crate) struct Known {
    pub apps: Vec<(String, String)>,
    pub profiles: Vec<String>,
    pub lights: Vec<String>,
}

pub(crate) const RULES: &str = "\"text\" is something the person wants Booki to do by itself when \
    something happens. Put it in one JSON object with only these fields, and leave out those that \
    were not said: \"when\": one of \"game\" (while they play), \"app\" (while a program is open: \
    \"app\" is its name), \"headphones\" (while they are connected), \"monitor\" (while there is \
    another screen), \"hours\" (\"from\" and \"to\" as \"HH:MM\", and \"days\", 0 is Sunday), \
    \"battery\" (while it is under \"battery\", a number out of 100). What it does: \"quiet\": true \
    (no notifications), \"volume\": 0 to 100, \"pause\": true (stops the music), \"theme\": \"light\" \
    or \"dark\", \"profile\": one of \"profiles\", \"lights\": one of \"lights\" or \"off\", \"pointer\": \
    the speed of the mouse in DPI, \"open\": the name of a program to open. \"back\": false only if \
    they say that it stays so when it is over. If what they ask for is not among these, or it is \
    not clear when, answer {\"no\": \"what is missing, in one short sentence\"}.";

/// What OpenCode understood, or the Assistant proposes, as a rule that can be
/// kept: with only what there is. None: it says nothing that can be done.
pub(crate) fn clean(answer: &Value, said: &str, known: &Known) -> Option<Value> {
    let named = |key: &str| {
        let name = short(&answer[key], 80)?;
        crate::bar::app_named(&name, &known.apps)
    };
    let one_of = |key: &str, all: &[String]| {
        let name = short(&answer[key], 80)?.to_lowercase();
        all.iter().find(|one| one.to_lowercase() == name).cloned()
    };
    let when = answer["when"].as_str()?;
    let mut rule = json!({ "name": said, "when": when, "back": answer["back"] != false });
    if when == "app" {
        let (name, path) = named("app")?;
        (rule["appName"], rule["app"]) = (name.into(), path.into());
    }
    for key in ["from", "to", "days", "battery", "volume", "pointer"] {
        if !answer[key].is_null() {
            rule[key] = answer[key].clone();
        }
    }
    if when == "hours" && (minutes(&rule["from"]).is_none() || minutes(&rule["to"]).is_none()) {
        return None;
    }
    for key in ["quiet", "pause"] {
        if answer[key] == true {
            rule[key] = true.into();
        }
    }
    if let Some(theme) = answer["theme"].as_str() {
        rule["theme"] = theme.into();
    }
    if let Some(profile) = one_of("profile", &known.profiles) {
        rule["profile"] = profile.into();
    }
    if answer["lights"] == "off" {
        rule["lights"] = DARK.into();
    } else if let Some(lights) = one_of("lights", &known.lights) {
        rule["lights"] = lights.into();
    }
    if let Some((name, path)) = named("open") {
        (rule["openName"], rule["open"]) = (name.into(), path.into());
    }
    let read = Rule::of("new", &rule)?;
    (!read.does.is_empty()).then_some(rule)
}

/// What was named and is not here: it is said, and not left out in silence.
pub(crate) fn missing(answer: &Value, known: &Known) -> Option<String> {
    let has = |all: &[String], name: &str| {
        let name = name.to_lowercase();
        all.iter().any(|one| one.to_lowercase() == name)
    };
    ["app", "open", "profile", "lights"]
        .into_iter()
        .find_map(|key| {
            let name = short(&answer[key], 60)?;
            let here = match key {
                "profile" => has(&known.profiles, &name),
                "lights" => name == "off" || has(&known.lights, &name),
                _ => crate::bar::app_named(&name, &known.apps).is_some(),
            };
            (!here).then_some(name)
        })
}

/// A name for a new one, after those there are.
pub(crate) fn fresh(kept: &Map<String, Value>) -> String {
    let nth = |id: &String| id.strip_prefix('r')?.parse::<u32>().ok();
    let last = kept.keys().filter_map(nth).max().unwrap_or(0);
    format!("r{}", last + 1)
}

// ─────────────────────────── By itself ───────────────────────────

/// How something was before a rule changed it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
enum Was {
    Quiet(bool),
    Volume(u32, bool),
    Theme(String),
    Profile(String),
    Lights(String),
    Pointer(Vec<(String, u32)>),
}

/// One that is on. All of these are on the disk too: a PC that is turned off
/// in the middle of one finds how things were when it is on again.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Runs {
    rule: Rule,
    was: Vec<Was>,
    /// When it began, in milliseconds.
    since: i64,
}

fn file() -> std::path::PathBuf {
    config::config_dir().join("rules-on.json")
}
fn remembered() -> Vec<Runs> {
    let kept = crate::sealed::read(&file());
    let kept = kept.and_then(|kept| serde_json::from_slice(&kept).ok());
    kept.unwrap_or_default()
}
/// Those that are on now, for who looks at them.
static NOW: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
pub(crate) fn runs(id: &str) -> bool {
    NOW.lock().is_ok_and(|now| now.contains(id))
}
fn remember(runs: &[Runs]) -> Result<(), String> {
    if runs.is_empty() {
        return crate::snapshot::remove(&file());
    }
    let text = serde_json::to_vec(runs).map_err(|e| e.to_string())?;
    crate::sealed::write(&file(), &text)
}

fn persist(runs: &[Runs]) {
    if remember(runs).is_err() {
        log::warn!("rules: recovery state could not be saved");
        crate::bar::not_saved();
    }
}

/// Who has them in front sees it as it is.
fn tell(runs: &[Runs]) {
    let all: BTreeSet<String> = runs.iter().map(|run| run.rule.id.clone()).collect();
    if let Ok(mut now) = NOW.lock() {
        if *now == all {
            return;
        }
        *now = all;
    }
    crate::bar::look_again();
}

/// It is of another day: those hours were over while the PC was off.
fn over(run: &Runs, now: i64) -> bool {
    let When::Hours(from, to, _) = run.rule.when else {
        return false;
    };
    let long = i64::from((to + 24 * 60 - from) % (24 * 60));
    now - run.since > long * 60_000
}

/// What another that began later changed too goes back when that one ends.
fn handed(was: Vec<Was>, later: &mut [Runs]) -> Vec<Was> {
    let same = |a: &Was, b: &Was| std::mem::discriminant(a) == std::mem::discriminant(b);
    let mut own = Vec::new();
    for one in was {
        let mut all = later.iter_mut().flat_map(|run| run.was.iter_mut());
        match all.find(|other| same(other, &one)) {
            Some(other) => *other = one,
            None => own.push(one),
        }
    }
    own
}

enum Wake {
    Changed,
    /// Not this time: until it happens again.
    Stop(String),
}
static WAKE: OnceLock<Mutex<Sender<Wake>>> = OnceLock::new();

/// The person does not want it this time.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn stop(id: String) {
    if let Some(tx) = WAKE.get() {
        let _ = tx.lock().map(|tx| tx.send(Wake::Stop(id)));
    }
}

/// What goes on now, asked only for what some rule waits for.
#[derive(Default)]
struct Signs {
    game: bool,
    headphones: bool,
    monitors: usize,
    battery: Option<(f32, bool)>,
    /// The rules whose program has a window.
    open: BTreeSet<String>,
}

fn holds(rule: &Rule, now: &clock::Moment, signs: &Signs) -> bool {
    match &rule.when {
        When::Game => signs.game,
        When::App(..) => signs.open.contains(&rule.id),
        When::Headphones => signs.headphones,
        When::Monitor => signs.monitors >= 2,
        When::Hours(from, to, days) => auto_profile::between(*from, *to, days, now),
        // It is not over because of one point more.
        When::Battery(under) => signs
            .battery
            .is_some_and(|(level, charging)| !charging && level < f32::from(*under)),
    }
}

/// What has to begin and to end, by their place in each list.
fn turns(
    rules: &[Rule],
    runs: &[Runs],
    stopped: &mut BTreeSet<String>,
    holds: impl Fn(&Rule) -> bool,
) -> (Vec<usize>, Vec<usize>) {
    let held: Vec<bool> = rules.iter().map(holds).collect();
    // Once it is over, it may come again.
    stopped.retain(|id| {
        rules
            .iter()
            .zip(&held)
            .any(|(one, held)| *held && one.id == *id)
    });
    let on = |rule: &Rule| {
        let mut all = rules.iter().zip(&held);
        // Changed while it is on, it ends as it was and begins as it is.
        all.any(|(one, held)| *held && one == rule && !stopped.contains(&one.id))
    };
    let ends = (0..runs.len()).filter(|&at| !on(&runs[at].rule)).collect();
    let begins = (0..rules.len()).filter(|&at| {
        let rule = &rules[at];
        held[at] && !stopped.contains(&rule.id) && !runs.iter().any(|run| run.rule == *rule)
    });
    (begins.collect(), ends)
}

fn look(rules: &[Rule], played: &mut Option<Instant>) -> Signs {
    let any = |wants: &dyn Fn(&When) -> bool| rules.iter().any(|rule| wants(&rule.when));
    if any(&|when| *when == When::Game) && auto_profile::plays() {
        *played = Some(Instant::now());
    }
    let pins: Vec<PinnedApp> = rules
        .iter()
        .filter_map(|rule| match &rule.when {
            When::App(name, path) => Some(PinnedApp {
                id: rule.id.clone(),
                kind: "app".into(),
                name: name.clone(),
                path: path.clone(),
                ..Default::default()
            }),
            _ => None,
        })
        .collect();
    let signs = Signs {
        game: played.is_some_and(|at| at.elapsed() < auto_profile::STILL),
        headphones: any(&|when| *when == When::Headphones) && auto_profile::worn(),
        monitors: auto_profile::monitors(any(&|when| *when == When::Monitor)),
        battery: any(&|when| matches!(when, When::Battery(_)))
            .then(crate::metrics::battery)
            .flatten(),
        open: crate::running::among(&pins),
    };
    #[cfg(debug_assertions)]
    let signs = feigned(signs);
    signs
}
/// What a PC of the tests does not have: something worn, another screen, a
/// battery. Never in a published Booki.
#[cfg(debug_assertions)]
fn feigned(mut signs: Signs) -> Signs {
    let told = std::env::var_os("BOOKI_SIGNS").and_then(|file| std::fs::read(file).ok());
    let told = told.and_then(|text| serde_json::from_slice::<Value>(&text).ok());
    let told = told.unwrap_or_default();
    if let Some(worn) = told["headphones"].as_bool() {
        signs.headphones = worn;
    }
    if let Some(many) = told["monitors"].as_u64() {
        signs.monitors = many as usize;
    }
    if let Some(level) = told["battery"].as_f64() {
        signs.battery = Some((level as f32, told["charging"] == true));
    }
    signs
}

/// Do it, and say how it was.
fn does(one: &Do, save: &impl Fn(Was) -> Option<()>) -> Option<Was> {
    use crate::host::block_on;
    match one {
        Do::Quiet => {
            let was = crate::dnd::state()?;
            save(Was::Quiet(was))?;
            if !was {
                crate::dnd::choose(true).ok()?;
            }
            Some(Was::Quiet(was))
        }
        Do::Volume(level) => {
            let (was, muted) = block_on(crate::media::volume_info())?;
            save(Was::Volume(was, muted))?;
            block_on(crate::media::volume_set_state(*level, *level == 0)).ok()?;
            Some(Was::Volume(was, muted))
        }
        Do::Pause => {
            if block_on(crate::media::media_info())?.playing {
                block_on(crate::media::media_toggle());
            }
            None
        }
        Do::Theme(theme) => {
            let was = config::snapshot().theme.clone();
            save(Was::Theme(was.clone()))?;
            wear(theme).ok()?;
            Some(Was::Theme(was))
        }
        Do::Profile(name) => {
            if config::snapshot().last_profile == *name {
                return None;
            }
            auto_profile::by_hand();
            crate::profiles::lend_after(name, |before| {
                save(Was::Profile(before.to_string())).ok_or_else(|| "Recovery unavailable".into())
            })
            .ok()
            .map(Was::Profile)
        }
        Do::Lights(name) => {
            let was = crate::plugin_tools::rgb_now().map(out);
            if let Some(old) = &was {
                save(Was::Lights(old.clone()))?;
            }
            lights(name);
            was.map(Was::Lights)
        }
        Do::Pointer(speed) => {
            let mut was = Vec::new();
            for one in crate::kin::logi::fine() {
                let Some((now, all)) = one.speed else {
                    continue;
                };
                let near = all.iter().min_by_key(|one| one.abs_diff(*speed));
                let Some(near) = near.filter(|near| **near != now) else {
                    continue;
                };
                was.push((one.id.clone(), now));
                if save(Was::Pointer(was.clone())).is_none()
                    || crate::kin::logi::set_speed(&one.id, *near).is_err()
                {
                    was.pop();
                }
            }
            Some(Was::Pointer(was))
        }
        Do::Open(_, path) => {
            let _ = block_on(crate::launch::launch_app(path.clone(), None, None));
            None
        }
    }
}
/// The theme a rule has just put on, not to be told as a change of the person.
static WORN: Mutex<Option<String>> = Mutex::new(None);
fn wear(theme: &str) -> Result<(), String> {
    if let Ok(mut worn) = WORN.lock() {
        *worn = Some(theme.into());
    }
    config::patch(json!({ "theme": theme }))?;
    // Who saves it is who tells the dock.
    crate::bar::look_again();
    Ok(())
}
pub(crate) fn wore(theme: &str) -> bool {
    let worn = WORN.lock().ok().and_then(|mut worn| worn.take());
    worn.as_deref() == Some(theme)
}

/// How the lights that are out are called here.
fn out(name: String) -> String {
    if name.is_empty() {
        DARK.into()
    } else {
        name
    }
}
fn lights(name: &str) {
    let profile = (name != DARK).then(|| name.to_string());
    if let Err(error) = crate::host::block_on(crate::plugin_tools::rgb_apply(profile)) {
        log::warn!("rules: the lights: {error}");
    }
}

fn restore_audio(before: (u32, bool), set: u32, now: (u32, bool)) -> (u32, bool) {
    if set.abs_diff(now.0) >= 3 {
        return now;
    }
    (before.0, if now.1 == (set == 0) { before.1 } else { now.1 })
}
fn still_applied(now: u32, target: u32, choices: &[u32]) -> bool {
    choices.iter().min_by_key(|n| n.abs_diff(target)) == Some(&now)
}

/// As it was, unless somebody changed it since.
fn undo(was: Was, rule: &Rule) {
    use crate::host::block_on;
    let done = |wants: &dyn Fn(&Do) -> bool| rule.does.iter().any(wants);
    match was {
        Was::Quiet(true) => {}
        Was::Quiet(false) => {
            if crate::dnd::state() == Some(true) && crate::dnd::choose(false).is_err() {
                log::warn!("rules: quiet mode restore failed");
            }
        }
        Was::Volume(level, muted) => {
            let now = block_on(crate::media::volume_info());
            // Not every device takes each number.
            if let Some((now, silent)) = now {
                if let Some(Do::Volume(set)) = rule
                    .does
                    .iter()
                    .rev()
                    .find(|one| matches!(one, Do::Volume(_)))
                {
                    let target = restore_audio((level, muted), *set, (now, silent));
                    if target != (now, silent)
                        && block_on(crate::media::volume_set_state(target.0, target.1)).is_err()
                    {
                        log::warn!("rules: volume restore failed");
                    }
                }
            }
        }
        Was::Theme(theme) => {
            let now = config::snapshot().theme.clone();
            if done(&|one| *one == Do::Theme(now.clone())) && wear(&theme).is_err() {
                log::warn!("rules: theme restore failed");
            }
        }
        Was::Profile(name) => {
            let now = config::snapshot().last_profile.clone();
            if !name.is_empty()
                && done(&|one| *one == Do::Profile(now.clone()))
                && crate::profiles::switch_to(&name, None).is_err()
            {
                log::warn!("rules: profile restore failed");
            }
        }
        Was::Lights(name) => {
            let now = crate::plugin_tools::rgb_now().map(out);
            if done(&|one| matches!(one, Do::Lights(one) if Some(one) == now.as_ref())) {
                lights(&name);
            }
        }
        Was::Pointer(all) => {
            let devices = crate::kin::logi::fine();
            for (id, speed) in all {
                let Some((now, choices)) = devices
                    .iter()
                    .find(|d| d.id == id)
                    .and_then(|d| d.speed.as_ref())
                else {
                    continue;
                };
                if done(
                    &|one| matches!(one,Do::Pointer(target) if still_applied(*now,*target,choices)),
                ) && crate::kin::logi::set_speed(&id, speed).is_err()
                {
                    log::warn!("rules: pointer restore failed");
                }
            }
        }
    }
}

/// One is over: what it changed goes back, the last first.
fn end(runs: &mut Vec<Runs>, at: usize) {
    let run = runs.remove(at);
    log::debug!("rules: ended");
    if run.rule.back {
        for was in handed(run.was, &mut runs[at..]).into_iter().rev() {
            undo(was, &run.rule);
        }
    }
}

fn say(rule: &Rule) {
    use crate::bar::{words::words, Act, Button, Note};
    let words = words(crate::native_text::current());
    let not_now = Act::RuleStop(rule.id.clone());
    let button = Button::new("undo", words.get("rule.notNow"), not_now);
    let buttons = if rule.undoes() {
        vec![button]
    } else {
        Vec::new()
    };
    let (waits, told) = (rule.waits(words), rule.told(words));
    crate::activity::note("rule", vec![waits.clone()], told.clone(), Vec::new());
    crate::bar::say(Note {
        passing: true,
        ..Note::news("zap", waits, buttons).says(told)
    });
}

pub(crate) fn start() {
    let (tx, rx) = channel();
    if WAKE.set(Mutex::new(tx.clone())).is_err() {
        return;
    }
    let changes = config::changes();
    std::thread::spawn(
        move || {
            while changes.recv().is_ok() && tx.send(Wake::Changed).is_ok() {}
        },
    );
    crate::util::quietly(move || {
        let mut runs = remembered();
        let mut stopped = BTreeSet::new();
        let mut played = None;
        loop {
            let live = config::snapshot();
            let rules = all(&live.rules).into_iter();
            let rules: Vec<Rule> = rules.filter(|one| one.on && !one.does.is_empty()).collect();
            tell(&runs);
            let before = runs.clone();
            if !(rules.is_empty() && runs.is_empty()) {
                let signs = look(&rules, &mut played);
                let now = clock::local_now();
                let held = |rule: &Rule| holds(rule, &now, &signs);
                let at = clock::now_ms();
                if let Some(gone) = runs.iter().position(|run| over(run, at)) {
                    end(&mut runs, gone);
                    persist(&runs);
                    continue;
                }
                let (begins, ends) = turns(&rules, &runs, &mut stopped, held);
                // The last that began is the first that goes back.
                for at in ends.into_iter().rev() {
                    end(&mut runs, at);
                }
                for at in begins {
                    let rule = &rules[at];
                    // How the dock looks first, so that it is told with those
                    // clothes; and before there is quiet, or it would not be.
                    let looks = |one: &&Do| matches!(one, Do::Profile(_) | Do::Theme(_));
                    let clothes = rule.does.iter().take_while(looks).count();
                    let (clothes, rest) = rule.does.split_at(clothes);
                    let mut run = Runs {
                        rule: rule.clone(),
                        was: Vec::new(),
                        since: clock::now_ms(),
                    };
                    for (index, actions) in [clothes, rest].into_iter().enumerate() {
                        if index == 1 {
                            say(rule);
                        }
                        for action in actions {
                            // Persist the undo record before touching Windows. A failed
                            // checkpoint must leave that setting unchanged.
                            let save = |old: Was| {
                                if !rule.back {
                                    return Some(());
                                }
                                let mut pending = run.clone();
                                pending.was.push(old);
                                let mut active = runs.clone();
                                active.push(pending);
                                if remember(&active).is_err() {
                                    crate::bar::not_saved();
                                    return None;
                                }
                                Some(())
                            };
                            if let Some(old) = does(action, &save) {
                                run.was.push(old);
                            }
                        }
                        if index == 0 && !run.was.is_empty() {
                            std::thread::sleep(Duration::from_millis(300));
                        }
                    }
                    runs.push(run);
                }
            }
            if runs != before {
                persist(&runs);
                tell(&runs);
            }
            let soon = |rule: &Rule| !matches!(rule.when, When::Hours(..) | When::Battery(_));
            let wake = if rules.is_empty() {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else if rules.iter().any(soon) {
                rx.recv_timeout(Duration::from_secs(4))
            } else {
                rx.recv_timeout(Duration::from_secs(20))
            };
            match wake {
                Err(RecvTimeoutError::Disconnected) => return,
                Ok(Wake::Stop(id)) => drop(stopped.insert(id)),
                _ => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::words::words;

    fn known() -> Known {
        Known {
            apps: vec![
                ("Steam".into(), "C:/Steam/steam.exe".into()),
                ("Spotify".into(), "C:/Spotify.exe".into()),
            ],
            profiles: vec!["Play".into()],
            lights: vec!["Red".into()],
        }
    }
    fn rule(value: Value) -> Rule {
        let mut value = value;
        value["on"] = true.into();
        Rule::of("r1", &value).unwrap()
    }

    #[test]
    fn what_is_understood_is_kept_with_only_what_there_is() {
        let answer = json!({ "when": "app", "app": "steam", "quiet": true, "pointer": 1600,
            "lights": "red", "profile": "Nowhere", "open": "Discord", "volume": 140, "theme": "pink" });
        let kept = clean(&answer, "cuando abra Steam…", &known()).unwrap();
        assert_eq!(kept["app"], "C:/Steam/steam.exe");
        let read = rule(kept);
        assert_eq!(
            read.when,
            When::App("Steam".into(), "C:/Steam/steam.exe".into())
        );
        let does = [
            Do::Quiet,
            Do::Volume(100),
            Do::Lights("Red".into()),
            Do::Pointer(1600),
        ];
        assert_eq!(read.does, does);
        let en = words("en");
        assert_eq!(read.waits(en), "While Steam is open");
        assert!(read
            .told(en)
            .starts_with("No notifications · Volume at 100%"));
        // The first that is not here is told by its name.
        assert_eq!(missing(&answer, &known()).as_deref(), Some("Discord"));
        let here = json!({ "app": "Steam", "lights": "off", "profile": "play" });
        assert_eq!(missing(&here, &known()), None);
        // Something that is not on this PC, no hour, or nothing to do.
        for no in [
            json!({ "when": "app", "app": "Nothing", "quiet": true }),
            json!({ "when": "hours", "from": "late", "to": "07:00", "quiet": true }),
            json!({ "when": "game", "profile": "Nowhere" }),
            json!({ "when": "full moon", "quiet": true }),
            json!({ "no": "when?" }),
        ] {
            assert_eq!(clean(&no, "x", &known()), None, "{no}");
        }
    }

    #[test]
    fn each_begins_and_ends_once_and_can_be_stopped_until_it_comes_again() {
        let play = rule(json!({ "when": "game", "quiet": true }));
        let rules = vec![play.clone()];
        let mut stopped = BTreeSet::new();
        let run = |rule: &Rule| Runs {
            rule: rule.clone(),
            was: Vec::new(),
            since: 0,
        };
        assert_eq!(
            turns(&rules, &[], &mut stopped, |_| true),
            (vec![0], vec![])
        );
        assert_eq!(
            turns(&rules, &[], &mut stopped, |_| false),
            (vec![], vec![])
        );
        let on = [run(&play)];
        assert_eq!(turns(&rules, &on, &mut stopped, |_| true), (vec![], vec![]));
        assert_eq!(
            turns(&rules, &on, &mut stopped, |_| false),
            (vec![], vec![0])
        );
        // Not this time: it ends, does not begin again, and does the next time.
        stopped.insert("r1".into());
        assert_eq!(
            turns(&rules, &on, &mut stopped, |_| true),
            (vec![], vec![0])
        );
        assert_eq!(turns(&rules, &[], &mut stopped, |_| true), (vec![], vec![]));
        assert_eq!(
            turns(&rules, &[], &mut stopped, |_| false),
            (vec![], vec![])
        );
        assert_eq!(
            turns(&rules, &[], &mut stopped, |_| true),
            (vec![0], vec![])
        );
        // Changed, or gone, while it is on.
        let other = vec![rule(json!({ "when": "game", "volume": 10 }))];
        assert_eq!(
            turns(&other, &on, &mut stopped, |_| true),
            (vec![0], vec![0])
        );
        assert_eq!(turns(&[], &on, &mut stopped, |_| true), (vec![], vec![0]));
    }

    #[test]
    fn the_first_that_ends_leaves_what_it_found_to_the_other() {
        let run = |when: &str, theme: &str, was: &str| Runs {
            rule: rule(json!({ "when": when, "theme": theme, "quiet": true })),
            was: vec![Was::Theme(was.into())],
            since: 0,
        };
        let mut later = [run("game", "light", "dark")];
        let was = vec![Was::Quiet(false), Was::Theme("acrylic".into())];
        assert_eq!(handed(was, &mut later), [Was::Quiet(false)]);
        assert_eq!(later[0].was, [Was::Theme("acrylic".into())]);
        // As it is on the disk.
        let text = serde_json::to_vec(&later).unwrap();
        assert_eq!(serde_json::from_slice::<Vec<Runs>>(&text).unwrap(), later);
        // Of last night, with the PC off since then.
        let night = json!({ "when": "hours", "from": "22:00", "to": "07:00", "quiet": true });
        let night = Runs {
            rule: rule(night),
            was: Vec::new(),
            since: 1_000,
        };
        let hour = 60 * 60_000;
        assert!(!over(&night, 1_000 + 8 * hour) && over(&night, 1_000 + 10 * hour));
        assert!(!over(&later[0], 1_000 + 90 * hour));
    }

    #[test]
    fn manual_changes_survive_rules() {
        assert_eq!(restore_audio((70, false), 30, (30, true)), (70, true));
        assert_eq!(restore_audio((70, false), 30, (45, false)), (45, false));
        assert_eq!(restore_audio((70, true), 30, (30, false)), (70, true));
        assert!(!still_applied(1200, 1600, &[800, 1200, 1600]));
        assert!(still_applied(1600, 1590, &[800, 1200, 1600]));
    }
    #[test]
    fn it_waits_for_what_it_says() {
        let now = clock::Moment {
            day: 1,
            minute: 23 * 60,
            date: String::new(),
        };
        let night =
            rule(json!({ "when": "hours", "from": "22:00", "to": "07:00", "theme": "dark" }));
        assert!(holds(&night, &now, &Signs::default()));
        assert_eq!(night.waits(words("en")), "From 22:00 to 07:00");
        let low = rule(json!({ "when": "battery", "battery": 20, "quiet": true }));
        let signs = |level, charging| Signs {
            battery: Some((level, charging)),
            ..Default::default()
        };
        assert!(holds(&low, &now, &signs(12.0, false)));
        assert!(!holds(&low, &now, &signs(12.0, true)) && !holds(&low, &now, &signs(20.0, false)));
        assert!(!holds(&low, &now, &Signs::default()), "with no battery");
        let mut kept = Map::new();
        assert_eq!(fresh(&kept), "r1");
        kept.insert("r9".into(), json!({ "when": "game" }));
        kept.insert("r10".into(), json!({ "when": "monitor" }));
        kept.insert("r2".into(), json!({ "when": "what" }));
        let ids: Vec<_> = all(&kept).into_iter().map(|one| one.id).collect();
        assert_eq!(ids, ["r9", "r10"]);
        assert_eq!(fresh(&kept), "r11");
    }

    #[test]
    fn no_rule_can_end_the_dock() {
        let answer = json!({ "when": "hours", "from": "22:00", "to": "07:00", "days": [1, 2], "battery": 20,
            "app": "Steam", "open": "Spotify", "quiet": true, "volume": 40, "pause": true, "theme": "dark",
            "profile": "Play", "lights": "Red", "pointer": 1600, "back": false });
        let now = clock::Moment {
            day: 1,
            minute: 10,
            date: String::new(),
        };
        crate::util::batter::values(&answer, |answer| {
            missing(answer, &known());
            clean(answer, "x", &known());
            if let Some(rule) = Rule::of("r1", answer) {
                let told = (rule.waits(words("es")), rule.told(words("de")));
                assert!(!told.0.is_empty() && !told.1.is_empty());
                holds(&rule, &now, &Signs::default());
            }
        });
    }
}
