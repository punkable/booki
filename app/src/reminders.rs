//! Tasks with a time (Focus widget): says so when it comes, whatever the dock
//! is doing. The widget keeps the tasks; this only reads them.
use crate::bar::{self, Act, Button, Kind};
use crate::clock::{self, Moment};
use crate::config::{self, PinnedApp};
use crate::{native_text, notifications};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

/// Sleep and clock changes make one long wait end at the wrong time.
const LOOK: Duration = Duration::from_secs(15);
/// How long a reminder that is already late waits for the bar.
const BAR: Duration = Duration::from_secs(30);

/// The bar is there to say it. Before that nobody would show the reminder, and
/// it would count as said: one that passed while the PC was off was lost.
pub(crate) fn wait_for_bar() -> bool {
    let since = std::time::Instant::now();
    while !crate::bar::here() && since.elapsed() < BAR {
        std::thread::sleep(Duration::from_millis(250));
    }
    crate::bar::here()
}

#[derive(Clone, Debug, PartialEq)]
struct Reminder {
    widget: String,
    task: String,
    text: String,
    /// "09:30", as the person wrote it.
    at: String,
    /// Weekdays it repeats on; none means once.
    days: Vec<u8>,
    /// The first day it can ring.
    date: String,
    /// "In 10 minutes": rings then instead.
    snooze: i64,
    done: bool,
    done_on: String,
}

fn text_of(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or("").into()
}

fn collect(pinned: &[PinnedApp], out: &mut Vec<Reminder>) {
    for item in pinned {
        collect(&item.children, out);
        let tasks = item
            .style
            .as_ref()
            .and_then(|style| style.get("tasks"))
            .and_then(Value::as_array);
        for task in tasks.into_iter().flatten() {
            let Some(remind) = task.get("remind").filter(|r| r.is_object()) else {
                continue;
            };
            out.push(Reminder {
                widget: item.id.clone(),
                task: text_of(task, "id"),
                text: text_of(task, "text"),
                at: text_of(remind, "at"),
                days: remind
                    .get("days")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|day| day.as_u64().map(|day| day as u8))
                    .collect(),
                date: text_of(remind, "date"),
                snooze: remind.get("snooze").and_then(Value::as_f64).unwrap_or(0.0) as i64,
                done: task.get("done").and_then(Value::as_bool) == Some(true),
                done_on: text_of(task, "doneOn"),
            });
        }
    }
}

/// The occurrence that should have rung by now, named so it rings once.
fn due(reminder: &Reminder, now: &Moment, now_ms: i64) -> Option<String> {
    let done = reminder.done && (reminder.days.is_empty() || reminder.done_on == now.date);
    if done {
        return None;
    }
    // One that was put off and never answered rings again on its next day.
    if reminder.snooze > 0 && !passed_by(reminder, now, now_ms) {
        return (now_ms >= reminder.snooze).then(|| format!("snooze {}", reminder.snooze));
    }
    let at = clock::minutes_of(&reminder.at)?;
    if reminder.days.is_empty() {
        // One that passed while the PC was off is still worth saying.
        let passed = reminder.date < now.date || (reminder.date == now.date && now.minute >= at);
        return (passed && !reminder.date.is_empty())
            .then(|| format!("{} {}", reminder.date, reminder.at));
    }
    (reminder.days.contains(&now.day) && now.date >= reminder.date && now.minute >= at)
        .then(|| format!("{} {}", now.date, reminder.at))
}

/// Whether its time came again after what it was put off until.
fn passed_by(reminder: &Reminder, now: &Moment, now_ms: i64) -> bool {
    let Some(at) = clock::minutes_of(&reminder.at) else {
        return false;
    };
    let last = (0..7u8).find(|back| {
        let day = (now.day + 7 - back) % 7;
        reminder.days.contains(&day) && (*back > 0 || now.minute >= at)
    });
    last.is_some_and(|back| {
        let since = i64::from(back) * 1440 + i64::from(now.minute) - i64::from(at);
        now_ms - since * 60_000 > reminder.snooze
    })
}

fn told_path() -> PathBuf {
    config::config_dir().join("reminders-told.json")
}

pub(crate) fn start() {
    let changes = config::changes();
    crate::util::quietly(move || {
        let mut told: BTreeMap<String, String> = std::fs::read(told_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        loop {
            let mut all = Vec::new();
            collect(&config::snapshot().pinned, &mut all);
            let (now, now_ms) = (clock::local_now(), clock::now_ms());
            let mut rang = false;
            for reminder in &all {
                let Some(occurrence) = due(reminder, &now, now_ms) else {
                    continue;
                };
                if told.get(&reminder.task) == Some(&occurrence) {
                    continue;
                }
                told.insert(reminder.task.clone(), occurrence);
                rang = true;
                let seen = wait_for_bar();
                ring(reminder, seen);
            }
            if rang {
                told.retain(|task, _| all.iter().any(|r| r.task == *task));
                if let Ok(bytes) = serde_json::to_vec(&told) {
                    let _ = std::fs::write(told_path(), bytes);
                }
            }
            let waited = if all.is_empty() {
                changes.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                changes.recv_timeout(LOOK)
            };
            if waited == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            while changes.try_recv().is_ok() {}
        }
    });
}

/// One that is still to ring.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Coming {
    /// The day it rings next, counted from the first of 1970.
    pub day: i64,
    pub at: String,
    pub text: String,
    /// Weekdays it repeats on; none means once.
    pub days: Vec<u8>,
}

impl Coming {
    /// Whether it rings on that day.
    pub(crate) fn on(&self, day: i64, weekday: u8) -> bool {
        day == self.day || (day > self.day && self.days.contains(&weekday))
    }
}

/// What is to ring from now on, the soonest first. `days_of` counts a date.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn coming(
    pins: &[PinnedApp],
    today: i64,
    minute: u32,
    days_of: fn(i64, i64, i64) -> i64,
) -> Vec<Coming> {
    let mut all = Vec::new();
    collect(pins, &mut all);
    let next = |one: Reminder| {
        let at = clock::minutes_of(&one.at)?;
        if one.done && one.days.is_empty() {
            return None;
        }
        let mut parts = one.date.split('-').map(|part| part.parse::<i64>().ok());
        let first = days_of(parts.next()??, parts.next()??, parts.next()??);
        let from = first.max(if minute < at { today } else { today + 1 });
        let day = if one.days.is_empty() {
            (first >= from).then_some(first)?
        } else {
            let rings = |day: &i64| one.days.contains(&((day + 4).rem_euclid(7) as u8));
            (from..from + 7).find(rings)?
        };
        Some(Coming {
            day,
            at: one.at,
            text: one.text,
            days: one.days,
        })
    };
    let mut all: Vec<Coming> = all.into_iter().filter_map(next).collect();
    all.sort_by(|a, b| (a.day, &a.at).cmp(&(b.day, &b.at)));
    all
}

/// "In 10 minutes" means this many.
const LATER: i64 = 10;

/// What is said when its time comes.
fn told(reminder: &Reminder) -> bar::Note {
    let word = |key: &str| bar::word(native_text::current(), key);
    let answer = |done| Act::Task(reminder.widget.clone(), reminder.task.clone(), done);
    let later = word("remind.snooze").replace("{n}", &LATER.to_string());
    let buttons = vec![
        Button::new("check", word("remind.done"), answer(true)).kind(Kind::Primary),
        Button::new("", later, answer(false)),
    ];
    bar::Note::news("clock", reminder.text.as_str(), buttons)
        .says(reminder.at.as_str())
        .toned(bar::Tone::Yours)
}

/// It was answered: it is done, or rings again in a while.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn answer(pins: &mut [PinnedApp], widget: &str, task: &str, done: bool) {
    for pin in pins {
        answer(&mut pin.children, widget, task, done);
        if pin.id != widget {
            continue;
        }
        let tasks = pin.style.as_mut().and_then(|style| style.get_mut("tasks"));
        for one in tasks.and_then(Value::as_array_mut).into_iter().flatten() {
            if text_of(one, "id") != task {
                continue;
            }
            if done {
                one["done"] = true.into();
                one["doneOn"] = clock::local_now().date.into();
                if one["remind"]["snooze"].is_number() {
                    one["remind"]["snooze"] = 0.into();
                }
            } else if one["remind"].is_object() {
                one["remind"]["snooze"] = (clock::now_ms() + LATER * 60_000).into();
            }
        }
    }
}

/// The notch shows it with its buttons; Windows keeps a copy in its
/// notification centre, and pops it up when the notch is not there to.
fn ring(reminder: &Reminder, seen: bool) {
    crate::bar::say(told(reminder));
    let covered = !seen || crate::FULLSCREEN_BLACKOUT.load(std::sync::atomic::Ordering::Relaxed);
    if let Err(error) = notifications::keep(&reminder.text, &reminder.at, covered) {
        log::warn!("Reminder not shown by Windows: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_coming_is_told_by_the_day_it_rings() {
        let pins: Vec<PinnedApp> = serde_json::from_value(serde_json::json!([
            { "id": "w", "name": "", "path": "", "kind": "widget", "style": { "tasks": [
                { "id": "a", "text": "Weekly", "remind": { "at": "09:00", "days": [4], "date": "2026-12-01" } },
                { "id": "b", "text": "Once", "remind": { "at": "18:00", "date": "2026-12-24" } },
                { "id": "c", "text": "Past", "remind": { "at": "08:00", "date": "2026-12-24" } },
                { "id": "d", "text": "Done", "done": true, "remind": { "at": "19:00", "date": "2026-12-25" } } ] } }
        ])).unwrap();
        // Thursday 24 December 2026 at ten.
        let count = |y, m, d| 20_811 + (y - 2026) * 365 + (m - 12) * 30 + d - 24;
        let all = coming(&pins, 20_811, 600, count);
        let said: Vec<_> = all.iter().map(|one| (one.day, one.text.as_str())).collect();
        assert_eq!(said, [(20_811, "Once"), (20_818, "Weekly")]);
        assert!(all[1].on(20_825, 4) && !all[1].on(20_824, 3));
    }

    #[test]
    fn answering_it_marks_it_done_or_makes_it_ring_later() {
        let mut pins: Vec<PinnedApp> = serde_json::from_value(serde_json::json!([
            { "id": "g", "kind": "group", "children": [{ "id": "w", "kind": "widget", "style": {
                "tasks": [{ "id": "a", "remind": { "at": "09:00" } }, { "id": "b" }] } }] }
        ]))
        .unwrap();
        let task = |pins: &[PinnedApp], at: usize| {
            pins[0].children[0].style.as_ref().unwrap()["tasks"][at].clone()
        };
        answer(&mut pins, "w", "a", false);
        assert!(task(&pins, 0)["remind"]["snooze"].as_i64().unwrap() > clock::now_ms());
        assert!(task(&pins, 0)["done"].is_null());
        answer(&mut pins, "w", "a", true);
        assert_eq!(task(&pins, 0)["done"], true);
        assert_eq!(task(&pins, 0)["remind"]["snooze"], 0);
        assert_eq!(task(&pins, 1), serde_json::json!({ "id": "b" }));
    }

    fn now(date: &str, day: u8, minute: u32) -> Moment {
        Moment {
            day,
            minute,
            date: date.into(),
        }
    }
    fn reminder(days: &[u8]) -> Reminder {
        Reminder {
            widget: "w".into(),
            task: "t".into(),
            text: "Call Ana".into(),
            at: "09:30".into(),
            days: days.to_vec(),
            date: "2026-12-23".into(),
            snooze: 0,
            done: false,
            done_on: String::new(),
        }
    }

    #[test]
    fn once_rings_at_its_time_and_late_if_the_pc_was_off() {
        let r = reminder(&[]);
        assert_eq!(due(&r, &now("2026-12-22", 2, 600), 0), None);
        assert_eq!(due(&r, &now("2026-12-23", 3, 569), 0), None);
        let rung = due(&r, &now("2026-12-23", 3, 570), 0);
        assert!(rung.is_some());
        assert_eq!(due(&r, &now("2026-12-26", 6, 10), 0), rung, "the same one");
        let done = Reminder { done: true, ..r };
        assert_eq!(due(&done, &now("2026-12-26", 6, 10), 0), None);
    }

    #[test]
    fn one_put_off_and_never_answered_rings_again_another_day() {
        const DAY: i64 = 24 * 60 * 60_000;
        // Wednesday at 09:30, put off until 09:40.
        let half_past = 1_000 * DAY;
        let r = Reminder {
            snooze: half_past + 10 * 60_000,
            ..reminder(&[3, 4])
        };
        let at = |date, day, minute: u32, days: i64| {
            let ms = half_past + days * DAY + (i64::from(minute) - 570) * 60_000;
            due(&r, &now(date, day, minute), ms)
        };
        assert_eq!(at("2026-12-23", 3, 575, 0), None, "it waits");
        let later = at("2026-12-23", 3, 580, 0);
        assert!(later.is_some());
        assert_eq!(at("2026-12-24", 4, 100, 1), later, "said already");
        let next = at("2026-12-24", 4, 570, 1);
        assert_eq!(next.as_deref(), Some("2026-12-24 09:30"));
        for (date, day, days) in [("2026-12-25", 5, 2), ("2026-12-29", 2, 6)] {
            assert_eq!(at(date, day, 5, days), None, "not one of its days");
            assert_eq!(at(date, day, 700, days), None, "not one of its days");
        }
        assert!(at("2026-12-30", 3, 570, 7).is_some());
    }

    #[test]
    fn repeats_on_its_days_and_a_day_ticked_off_does_not_stop_the_next() {
        // Wednesday and Thursday.
        let r = Reminder {
            done: true,
            done_on: "2026-12-23".into(),
            ..reminder(&[3, 4])
        };
        assert_eq!(due(&r, &now("2026-12-23", 3, 600), 0), None);
        assert_eq!(
            due(&r, &now("2026-12-24", 4, 600), 0).as_deref(),
            Some("2026-12-24 09:30")
        );
        assert_eq!(due(&r, &now("2026-12-25", 5, 600), 0), None);
        // Set in the afternoon for the mornings: not before its first day.
        assert_eq!(due(&reminder(&[2]), &now("2026-12-22", 2, 900), 0), None);
    }

    #[test]
    fn a_snoozed_one_rings_when_it_was_asked_to() {
        let r = Reminder {
            snooze: 5000,
            ..reminder(&[])
        };
        assert_eq!(due(&r, &now("2026-12-23", 3, 600), 4000), None);
        assert!(due(&r, &now("2026-12-23", 3, 600), 5000).is_some());
    }

    #[test]
    fn reads_tasks_inside_groups() {
        let pinned: Vec<PinnedApp> = serde_json::from_value(serde_json::json!([
            { "id": "g", "kind": "group", "children": [
                { "id": "f", "kind": "widget", "widget": "focus", "style": { "tasks": [
                    { "id": "plain", "text": "No time" },
                    { "id": "t", "text": "Call Ana", "remind": { "at": "09:30", "days": [], "date": "2026-12-23" } }
                ] } }
            ] }
        ]))
        .unwrap();
        let mut all = Vec::new();
        collect(&pinned, &mut all);
        assert_eq!(
            all,
            [Reminder {
                widget: "f".into(),
                ..reminder(&[])
            }]
        );
    }
}
