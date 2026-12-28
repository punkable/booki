//! What can be asked for beyond where things are: something to do, a note, a
//! while to focus, an app that opens, another profile. What was written before
//! in the notes and tasks is never told to a model: it only adds.
use super::plan::{fresh, Board};
use crate::bar::chores::{self, Chore, Writing};
use crate::bar::scribbles::{self, Scribble};
use crate::bar::words::Now;
use crate::config::PinnedApp;
use serde_json::{json, Value};

/// One thing more of a proposal, as the person reads it. What is written goes
/// with the pins; the others happen when it is accepted.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Also {
    Task(String),
    Note(String),
    Timer(i64),
    Profile(String),
    /// Another profile, with what was proposed, and maybe its hours.
    Born(String, Option<Hours>),
    /// The hours of one there is.
    Timed(String, Hours),
    /// Who fills the mail, to be ticked and cleaned.
    Mail,
    /// Something that Booki is to do by itself.
    Rule(Value),
    /// Programs that may have a newer version; none said, all of them.
    Update(Vec<String>),
    /// Its name, its path and what it is told.
    Open(String, String, Vec<String>),
}

/// When a profile is put on by itself: "09:00", "18:00" and the days, 0 being
/// Sunday.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Hours {
    pub from: String,
    pub to: String,
    pub days: Vec<u8>,
}
fn days(act: &Value) -> Vec<u8> {
    let days = act["days"].as_array().into_iter().flatten();
    let days = days.filter_map(|day| u8::try_from(day.as_u64()?).ok());
    let mut days: Vec<u8> = days.filter(|day| *day < 7).collect();
    days.sort_unstable();
    days.dedup();
    days
}
fn hours(act: &Value) -> Option<Hours> {
    let time = |key: &str| act[key].as_str().and_then(chores::time_of);
    let (from, to) = (time("from")?, time("to")?);
    let days = Some(days(act)).filter(|days| !days.is_empty());
    let days = days.unwrap_or_else(|| (1..6).collect());
    (from != to).then_some(Hours { from, to, days })
}

/// A new profile, or the hours of one there is: that one is not made again.
fn profile(act: &Value, profiles: &[String]) -> Option<Also> {
    let odd = |c: char| c.is_control() || "\\/:*?\"<>|.".contains(c);
    let name = short(&act["name"], 40)?.replace(odd, " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let hours = hours(act);
    let there = profiles
        .iter()
        .find(|one| one.to_lowercase() == name.to_lowercase());
    match (there, hours) {
        _ if name.is_empty() => None,
        (Some(there), Some(hours)) => Some(Also::Timed(there.clone(), hours)),
        (Some(there), None) => Some(Also::Profile(there.clone())),
        (None, hours) => Some(Also::Born(name, hours)),
    }
}

/// The widget that keeps this: the first there is, or a new one.
fn home<'a>(pins: &'a mut Vec<PinnedApp>, kind: &str) -> &'a mut PinnedApp {
    let is = |pin: &PinnedApp| pin.kind == "widget" && pin.widget.as_deref() == Some(kind);
    let at = pins
        .iter()
        .position(|pin| is(pin) || pin.children.iter().any(is));
    let at = at.unwrap_or_else(|| {
        let last = pins.last().is_some_and(|pin| pin.kind == "trash");
        let at = pins.len() - usize::from(last);
        let new = PinnedApp {
            id: fresh(),
            kind: "widget".into(),
            widget: Some(kind.into()),
            ..Default::default()
        };
        pins.insert(at, new);
        at
    });
    if is(&pins[at]) {
        return &mut pins[at];
    }
    let inside = pins[at].children.iter().position(is).unwrap_or(0);
    &mut pins[at].children[inside]
}

fn short(value: &Value, most: usize) -> Option<String> {
    let text: String = value.as_str()?.trim().chars().take(most).collect();
    (!text.is_empty()).then_some(text)
}

/// "2026-12-31", and not before today.
fn date(value: &Value, now: &Now) -> Option<String> {
    let text = value.as_str()?.trim();
    let digits = text.bytes().enumerate().all(|(at, b)| match at {
        4 | 7 => b == b'-',
        _ => b.is_ascii_digit(),
    });
    (text.len() == 10 && digits && *text >= *now.date()).then(|| text.to_string())
}

fn task(act: &Value, pins: &mut Vec<PinnedApp>, now: &Now) -> Option<Also> {
    let text = short(&act["text"], 300)?.replace(['\n', '\r'], " ");
    let at = act["at"].as_str().and_then(chores::time_of);
    let written = match &at {
        Some(at) => format!("{text} {at}"),
        None => text.clone(),
    };
    let style = home(pins, "focus").style.get_or_insert_with(|| json!({}));
    if !chores::apply(&Chore::Add, style, &written, &Writing::New, (now, fresh())) {
        return None;
    }
    let mut says = written;
    let new = style["tasks"].as_array_mut()?.last_mut()?;
    if at.is_some() {
        if let Some(date) = date(&act["date"], now) {
            new["remind"]["date"] = date.clone().into();
            says = format!("{says} · {date}");
        }
        new["remind"]["days"] = days(act).into();
    }
    Some(Also::Task(says))
}

fn note(act: &Value, pins: &mut Vec<PinnedApp>, now: &Now) -> Option<Also> {
    let text = short(&act["text"], 4_000)?;
    let style = home(pins, "notes").style.get_or_insert_with(|| json!({}));
    if !scribbles::apply(&Scribble::New, style, now.ms, fresh()) {
        return None;
    }
    let id = scribbles::active(style).id;
    scribbles::write(style, &id, &text, now.ms).then(|| {
        let first = text.lines().next().unwrap_or_default();
        Also::Note(first.chars().take(80).collect())
    })
}

/// Something to do, from elsewhere in Booki: in the widget of the tasks.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn add(act: &Value, pins: &mut Vec<PinnedApp>, now: &Now) {
    task(act, pins, now);
}

/// The programs of the dock, by their name.
fn programs(pins: &[PinnedApp]) -> Vec<(String, String)> {
    let all = pins
        .iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children));
    let all = all.filter(|pin| pin.kind == "app" && !pin.path.is_empty());
    all.map(|pin| (pin.name.clone(), pin.path.clone()))
        .collect()
}

/// Do in these pins what goes in them, and say all of it.
pub(super) fn apply(
    acts: &[Value],
    board: &Board,
    pins: &mut Vec<PinnedApp>,
    (now, profiles): (&Now, &[String]),
) -> Vec<Also> {
    let all = acts
        .iter()
        .take(12)
        .filter_map(|act| match act["act"].as_str()? {
            "task" => task(act, pins, now),
            "note" => note(act, pins, now),
            "timer" => {
                let minutes = act["minutes"].as_f64().filter(|n| n.is_finite())?;
                home(pins, "focus");
                Some(Also::Timer((minutes.round() as i64).clamp(1, 180)))
            }
            "rule" => {
                let known = crate::rules::Known {
                    apps: programs(pins),
                    profiles: profiles.to_vec(),
                    lights: Vec::new(),
                };
                let said = short(&act["name"], 120).unwrap_or_default();
                crate::rules::clean(act, &said, &known).map(Also::Rule)
            }
            "cleanMail" => {
                home(pins, "mail");
                Some(Also::Mail)
            }
            "open" => {
                let pin = board.opens(act["id"].as_str()?)?;
                Some(Also::Open(pin.name, pin.path, pin.args))
            }
            "newProfile" | "hours" => profile(act, profiles),
            "update" => {
                let names = act["names"].as_array().into_iter().flatten();
                let names: Vec<String> = names.filter_map(|one| short(one, 60)).take(20).collect();
                // Which ones is said, or that it is all of them.
                let clear = !names.is_empty() || act["all"] == true;
                clear.then_some(Also::Update(names))
            }
            "profile" => {
                let name = act["name"].as_str()?;
                let mut all = profiles.iter();
                all.find(|one| one.eq_ignore_ascii_case(name.trim()))
                    .map(|one| Also::Profile(one.clone()))
            }
            _ => None,
        });
    let mut done: Vec<Also> = Vec::new();
    for one in all {
        // Written twice, it is still once.
        if !done.contains(&one) {
            done.push(one);
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Now = Now {
        year: 2026,
        month: 12,
        day: 24,
        weekday: 4,
        hour: 18,
        minute: 0,
        second: 0,
        ms: 1_798_135_200_000,
    };

    #[test]
    fn a_profile_is_made_with_its_hours_and_one_there_is_only_gets_them() {
        let known = ["Home".to_string()];
        let said = |act: Value| {
            let around = (&NOW, known.as_slice());
            apply(&[act], &Board::empty(), &mut Vec::new(), around)
        };
        let at = |days: &[u8]| Hours {
            from: "09:00".into(),
            to: "18:00".into(),
            days: days.to_vec(),
        };
        let new = json!({ "act": "newProfile", "name": " Wo/rk. ", "from": "9:00", "to": "18:00" });
        let week = at(&[1, 2, 3, 4, 5]);
        assert_eq!(said(new), [Also::Born("Wo rk".into(), Some(week))]);
        let new = json!({ "act": "newProfile", "name": "Games", "from": "late" });
        assert_eq!(said(new), [Also::Born("Games".into(), None)]);
        let timed = json!({ "act": "hours", "name": "home", "from": "9:00", "to": "18:00", "days": [6, 0, 6, 9] });
        assert_eq!(said(timed), [Also::Timed("Home".into(), at(&[0, 6]))]);
        let again = json!({ "act": "newProfile", "name": "HOME" });
        assert_eq!(said(again), [Also::Profile("Home".into())]);
        assert!(said(json!({ "act": "newProfile", "name": "//" })).is_empty());
        // Everything is updated only when that is what was said.
        assert!(said(json!({ "act": "update" })).is_empty());
        let all = json!({ "act": "update", "all": true });
        assert_eq!(said(all), [Also::Update(Vec::new())]);
        let one = json!({ "act": "update", "names": ["Paint"] });
        assert_eq!(said(one), [Also::Update(vec!["Paint".into()])]);
    }

    #[test]
    fn a_rule_is_only_of_what_there_is() {
        let mut pins = vec![PinnedApp {
            id: "steam".into(),
            kind: "app".into(),
            name: "Steam".into(),
            path: "C:/Steam/steam.exe".into(),
            ..Default::default()
        }];
        let board = Board::empty();
        let acts = [
            json!({ "act": "rule", "name": "quiet with Steam", "when": "app", "app": "steam", "quiet": true }),
            json!({ "act": "rule", "when": "app", "app": "Nowhere", "quiet": true }),
            json!({ "act": "rule", "when": "game", "profile": "Nowhere" }),
        ];
        let all = apply(&acts, &board, &mut pins, (&NOW, &[]));
        let [Also::Rule(rule)] = &all[..] else {
            panic!("{all:?}");
        };
        assert_eq!(rule["app"], "C:/Steam/steam.exe");
        assert_eq!(rule["name"], "quiet with Steam");
        assert!(rule["on"].is_null(), "it is turned on by who accepts it");
    }

    #[test]
    fn tasks_and_notes_are_added_and_nothing_written_is_lost() {
        let mut pins: Vec<PinnedApp> = serde_json::from_value(json!([
            { "id": "n", "kind": "widget", "widget": "notes",
              "style": { "notes": [{ "id": "x", "text": "mine", "at": 1 }], "activeNote": "x" } },
            { "id": "bin", "kind": "trash" }
        ]))
        .unwrap();
        let board = Board::empty();
        let acts = [
            json!({ "act": "task", "text": "Call Ana", "at": "9:30", "date": "2026-12-28", "days": [1, 1, 9] }),
            json!({ "act": "task", "text": "Late", "at": "20:00", "date": "2020-01-01" }),
            json!({ "act": "note", "text": "Shopping\nbread" }),
            json!({ "act": "timer", "minutes": 900 }),
            json!({ "act": "cleanMail" }),
            json!({ "act": "profile", "name": "work" }),
            json!({ "act": "profile", "name": "nowhere" }),
            json!({ "act": "format", "text": "C:" }),
            json!("nonsense"),
        ];
        let all = apply(&acts, &board, &mut pins, (&NOW, &["Work".to_string()]));
        assert_eq!(
            all,
            [
                Also::Task("Call Ana 09:30 · 2026-12-28".into()),
                Also::Task("Late 20:00".into()),
                Also::Note("Shopping".into()),
                Also::Timer(180),
                Also::Mail,
                Also::Profile("Work".into()),
            ]
        );
        let notes = scribbles::notes(pins[0].style.as_ref().unwrap());
        let texts: Vec<&str> = notes.iter().map(|note| note.text.as_str()).collect();
        assert_eq!(texts, ["mine", "Shopping\nbread"]);
        assert_eq!(pins[1].widget.as_deref(), Some("focus"), "before the bin");
        let tasks = &pins[1].style.as_ref().unwrap()["tasks"];
        assert_eq!(tasks[0]["remind"]["date"], "2026-12-28");
        assert_eq!(tasks[0]["remind"]["days"], json!([1]));
        assert_eq!(tasks[1]["remind"]["date"], "2026-12-24", "not in the past");
    }
}
