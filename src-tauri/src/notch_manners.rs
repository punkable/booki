//! How the notch behaves with each person. Every time its card opens under the
//! pointer it was either wanted or in the way; that is noted per situation
//! (coding, a maximized window, the desktop…) and decides how long the pointer
//! has to rest before it opens there again, or that it does not. Two numbers
//! per situation, on this PC only.
use crate::{config, snapshot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
#[cfg(windows)]
use std::time::Duration;

const BASE_MS: f64 = 420.0;
const QUICK_MS: f64 = 220.0;
const SLOW_MS: f64 = 1_500.0;
/// How much one time weighs against everything before it.
const WEIGHT: f64 = 0.25;
/// Clearly unwanted, said more than a few times: hovering no longer opens it.
const UNWANTED: f64 = -0.75;
const ENOUGH: u32 = 6;
/// It is offered again after this long; people and their work change.
const RETRY_DAYS: u32 = 7;
const FORGET_HALF_DAYS: f64 = 21.0;

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
struct Habit {
    /// -1 always in the way, 1 always wanted.
    score: f64,
    times: u32,
    day: u32,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Manner {
    /// How long the pointer rests on the notch before it opens.
    wait_ms: u32,
    opens: bool,
}

impl Habit {
    fn now(&self, day: u32) -> f64 {
        let days = f64::from(day.saturating_sub(self.day));
        self.score * 0.5_f64.powf(days / FORGET_HALF_DAYS)
    }

    fn note(&mut self, wanted: bool, day: u32) {
        let mark = if wanted { 1.0 } else { -1.0 };
        self.score = self.now(day) * (1.0 - WEIGHT) + mark * WEIGHT;
        self.times = self.times.saturating_add(1);
        self.day = day;
    }

    fn manner(&self, day: u32) -> Manner {
        let score = self.now(day).clamp(-1.0, 1.0);
        let end = if score < 0.0 { SLOW_MS } else { QUICK_MS };
        Manner {
            wait_ms: (BASE_MS + (end - BASE_MS) * score.abs()).round() as u32,
            opens: self.times < ENOUGH
                || self.score > UNWANTED
                || day.saturating_sub(self.day) >= RETRY_DAYS,
        }
    }
}

type Habits = BTreeMap<String, Habit>;
static KNOWN: Mutex<Option<Habits>> = Mutex::new(None);

fn file() -> PathBuf {
    config::config_dir().join("notch-manners.json")
}

/// "code/maximized". Anything else is the plain desktop.
fn situation(name: &str) -> String {
    let known = |part: &str, all: &[&str]| all.contains(&part);
    match name.split_once('/') {
        Some((place, screen))
            if known(place, &["desk", "code", "creative", "video", "game"])
                && known(screen, &["free", "maximized", "fullscreen"]) =>
        {
            name.to_string()
        }
        _ => "desk/free".into(),
    }
}

fn with<R>(work: impl FnOnce(&mut Habits) -> R) -> R {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    work(known.get_or_insert_with(|| {
        std::fs::read(file())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }))
}

fn learns() -> bool {
    config::snapshot()
        .notch_live
        .get("learn")
        .and_then(|on| on.as_bool())
        .unwrap_or(true)
}

/// The same for the notch that Rust draws: how long to wait before opening.
/// None: it is not welcome there.
#[cfg(windows)]
pub(crate) fn waits(place: &str, screen: crate::watch::screen::Screen) -> Option<Duration> {
    let screen = format!("{screen:?}").to_lowercase();
    let place = if place.is_empty() { "desk" } else { place };
    let manner = notch_manner(format!("{place}/{screen}"), None);
    let wait = Duration::from_millis(u64::from(manner.wait_ms));
    manner.opens.then_some(wait)
}

/// Whether it was welcome there.
#[cfg(windows)]
pub(crate) fn learnt(place: &str, screen: crate::watch::screen::Screen, welcome: Option<bool>) {
    let screen = format!("{screen:?}").to_lowercase();
    let place = if place.is_empty() { "desk" } else { place };
    notch_manner(format!("{place}/{screen}"), welcome);
}

/// How to behave in this situation. With `wanted`, after noting how the last
/// time went.
#[tauri::command]
pub(crate) fn notch_manner(situation_name: String, wanted: Option<bool>) -> Manner {
    let day = crate::habits::today();
    if !learns() {
        return Habit::default().manner(day);
    }
    with(|habits| {
        let name = situation(&situation_name);
        if let Some(wanted) = wanted {
            habits.entry(name.clone()).or_default().note(wanted, day);
            if let Ok(bytes) = serde_json::to_vec(habits) {
                // A few bytes, but not on the thread that draws.
                std::thread::spawn(move || snapshot::write_bytes(&file(), &bytes));
            }
        }
        habits.get(&name).cloned().unwrap_or_default().manner(day)
    })
}

#[tauri::command]
pub(crate) fn notch_forget() {
    with(|habits| habits.clear());
    let _ = std::fs::remove_file(file());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wanted_opens_sooner_and_in_the_way_later_until_not_at_all() {
        let mut liked = Habit::default();
        let mut disliked = Habit::default();
        assert_eq!(
            liked.manner(10),
            Manner {
                wait_ms: 420,
                opens: true
            }
        );
        let mut last = 420;
        for _ in 0..8 {
            liked.note(true, 10);
            disliked.note(false, 10);
            let wait = disliked.manner(10).wait_ms;
            assert!(wait > last, "each time a little more patient");
            last = wait;
        }
        assert!(liked.manner(10).wait_ms < 260);
        assert!(liked.manner(10).opens && !disliked.manner(10).opens);
        // One bad moment does not undo a habit.
        liked.note(false, 10);
        assert!(liked.manner(10).wait_ms < BASE_MS as u32);
    }

    #[test]
    fn it_tries_again_later_and_forgets_with_time() {
        let mut habit = Habit::default();
        (0..12).for_each(|_| habit.note(false, 10));
        assert!(!habit.manner(12).opens);
        assert!(habit.manner(17).opens);
        assert!(habit.manner(80).wait_ms < 560, "back near where it began");
    }

    #[test]
    fn only_known_situations_are_kept() {
        assert_eq!(situation("code/maximized"), "code/maximized");
        assert_eq!(situation("C:/secret/file"), "desk/free");
        assert_eq!(situation(""), "desk/free");
    }
}
