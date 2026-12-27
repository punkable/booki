//! "Your day", in the panel of the clock: what there is to do today with its
//! hour, the note one is at and the weather, that were each in its own panel;
//! and a line to add something as it is said. Several things said at once can
//! be given to OpenCode to be put apart: what is written goes, and nothing of
//! what was there.
use super::cards::done;
use super::ics::Event;
use super::sense;
use super::sheet::{Act, Cell, Kind, Look};
use super::words::{days_of, Now, Words};
use crate::config::PinnedApp;
use serde_json::Value;

/// Something of the day.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Thing {
    /// The widget that keeps it, and which one it is there.
    pub widget: String,
    pub id: String,
    pub text: String,
    /// The minutes of the day it is at.
    pub at: Option<i64>,
    /// It is of another day: how many from today.
    pub far: i64,
    pub done: bool,
    /// It is of a calendar: the minute it ends at and where it is. It is
    /// looked at and not ticked.
    pub event: Option<(i64, String)>,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Day {
    pub things: Vec<Thing>,
    /// Its glyph, what it says and what it opens.
    pub asides: Vec<(&'static str, String, String)>,
    /// OpenCode can be asked, and is at it.
    pub asks: bool,
    pub thinks: bool,
    /// No calendar was given yet, and here is where to: the clock.
    pub offers: Option<String>,
}

/// What of the tasks and of the calendars is of today, in its order: what has
/// an hour, what has none, and what comes tomorrow.
pub(crate) fn things(pins: &[PinnedApp], agenda: &[Event], now: &Now) -> Vec<Thing> {
    fn walk(pins: &[PinnedApp], now: &Now, into: &mut Vec<Thing>) {
        let today = days_of(now.year.into(), now.month.into(), now.day.into());
        for pin in pins {
            walk(&pin.children, now, into);
            let tasks = pin
                .style
                .as_ref()
                .and_then(|style| style["tasks"].as_array());
            let own = matches!(pin.widget.as_deref(), Some("focus" | "timer" | "tasks"));
            for task in tasks.into_iter().flatten().filter(|_| own) {
                let bell = &task["remind"];
                let at = bell["at"].as_str().and_then(crate::clock::minutes_of);
                let days: Vec<u64> = bell["days"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_u64)
                    .collect();
                let date = bell["date"].as_str().unwrap_or("");
                let part = |range: std::ops::Range<usize>| date.get(range)?.parse::<i64>().ok();
                let day = (|| Some(days_of(part(0..4)?, part(5..7)?, part(8..10)?)))();
                let weekday = u64::from(now.weekday);
                let far = match (at, days.is_empty()) {
                    (None, _) => 0,
                    (_, true) => day.map_or(0, |day| day - today),
                    (_, false) if days.contains(&weekday) => 0,
                    (_, false) if days.contains(&((weekday + 1) % 7)) => 1,
                    _ => continue,
                };
                let ticked = done(task, &now.date());
                // What was done another day is not of this one.
                let old = ticked
                    && (far < 0 || task["doneOn"].as_str().is_some_and(|on| on != now.date()));
                if far > 1 || old {
                    continue;
                }
                into.push(Thing {
                    widget: pin.id.clone(),
                    id: task["id"].as_str().unwrap_or("").into(),
                    text: task["text"].as_str().unwrap_or("").into(),
                    at: at.map(i64::from),
                    far,
                    done: ticked,
                    event: None,
                });
            }
        }
    }
    let mut all = Vec::new();
    walk(pins, now, &mut all);
    let today = days_of(now.year.into(), now.month.into(), now.day.into());
    let minute = i64::from(now.hour) * 60 + i64::from(now.minute);
    for one in agenda {
        let far = one.day - today;
        let ends = one.at.map_or(1440, |(at, ends)| ends.max(at + 1));
        // What is over is no longer of the day.
        if !(0..=1).contains(&far) || (far == 0 && ends <= minute) {
            continue;
        }
        all.push(Thing {
            widget: String::new(),
            id: String::new(),
            text: one.text.clone(),
            at: one.at.map(|(at, _)| at),
            far,
            done: false,
            event: Some((ends, one.place.clone())),
        });
    }
    all.sort_by_key(|one| (one.done, one.far.max(0), one.at.is_none(), one.far, one.at));
    all
}

/// "In 40 min", "17:30", "Late", "Any time", "Tomorrow 9:00".
pub(crate) fn when(one: &Thing, now: &Now, words: &Words) -> String {
    let Some(at) = one.at else {
        return match (&one.event, one.far) {
            (Some(_), 0) => words.get("agenda.allDay").into(),
            (Some(_), _) => words.get("remind.tomorrow").into(),
            _ => words.get("day.anytime").into(),
        };
    };
    let clock = format!("{}:{:02}", at / 60, at % 60);
    let left = at - i64::from(now.hour) * 60 - i64::from(now.minute);
    match one.far {
        0 if one.done => clock,
        0 if left <= 0 && one.event.is_some() => until(one, words),
        0 if left < 0 => format!("{} · {clock}", words.get("day.late")),
        0 if left <= 90 => format!(
            "{clock} · {}",
            words.with("day.inMin", "n", &left.to_string())
        ),
        0 => clock,
        far if far < 0 => format!("{} · {clock}", words.get("day.late")),
        _ => format!("{} {clock}", words.get("remind.tomorrow")),
    }
}

const DONE: crate::colour::Rgb = [63, 169, 95];

fn until(one: &Thing, words: &Words) -> String {
    let ends = one.event.as_ref().map_or(0, |(ends, _)| ends % 1440);
    let clock = format!("{}:{:02}", ends / 60, ends % 60);
    words.with("agenda.until", "time", &clock)
}

/// What is said of it beside its hour.
fn how(one: &Thing, now: &Now, words: &Words) -> String {
    let Some((_, place)) = &one.event else {
        return own(one, now, words);
    };
    let minutes = i64::from(now.hour) * 60 + i64::from(now.minute);
    let says = match (one.far, one.at) {
        (0, None) => words.get("agenda.allDay").into(),
        (0, Some(at)) if at <= minutes => until(one, words),
        _ => own(one, now, words),
    };
    match place.as_str() {
        "" => says,
        // The link of a call says nothing here.
        link if link.contains("://") => says,
        place => format!("{says} · {place}"),
    }
}
fn own(one: &Thing, now: &Now, words: &Words) -> String {
    let minutes = i64::from(now.hour) * 60 + i64::from(now.minute);
    let left = one.at.map(|at| at - minutes);
    match (one.far, left) {
        _ if one.done => words.get("day.done").into(),
        (0, None) => words.get("day.anytime").into(),
        (0, Some(left)) if left < 0 => words.get("day.late").into(),
        (0, Some(left)) if left <= 90 => words.with("day.inMin", "n", &left.to_string()),
        (0, _) => words.get("day.today").into(),
        (far, _) if far < 0 => words.get("day.late").into(),
        _ => words.get("day.tomorrow").into(),
    }
}

/// The most that are shown at once: a day is not a list to scroll.
const MOST: usize = 6;

impl Day {
    /// Its cells from `y` down; says where they end. `written` is what is in
    /// its line.
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        [x, mut y, wide]: [f32; 3],
        written: &str,
        (now, words): (&Now, &Words),
    ) -> f32 {
        let said = |size: f32, bold: bool, quiet: bool| Look::Words {
            size,
            bold,
            quiet,
            middle: false,
        };
        for (glyph, text, page) in &self.asides {
            let row = Cell::new([x - 4.0, y, wide + 8.0, 30.0], Look::Plate, &**text);
            cells.push(row.does(Act::Open(page.clone())));
            cells.push(Cell::new(
                [x + 8.0, y + 7.0, 16.0, 16.0],
                Look::Mark(glyph, Kind::Quiet),
                "",
            ));
            let at = [x + 34.0, y, wide - 42.0, 30.0];
            cells.push(Cell::new(at, said(12.5, false, false), &**text));
            y += 34.0;
        }
        if !self.asides.is_empty() {
            y += 4.0;
        }
        if self.things.is_empty() {
            let at = [x + 2.0, y, wide - 4.0, 26.0];
            cells.push(Cell::new(
                at,
                said(12.5, false, true),
                words.get("day.free"),
            ));
            y += 30.0;
        }
        if let Some(clock) = &self.offers {
            let row = Cell::new([x - 4.0, y, wide + 8.0, 30.0], Look::Plate, "");
            let row = row.says(words.get("agenda.offer"));
            cells.push(row.does(Act::Settings(Some(format!("widget:{clock}#agenda")))));
            let mark = [x + 8.0, y + 7.0, 16.0, 16.0];
            cells.push(Cell::new(mark, Look::Mark("calendar", Kind::Quiet), ""));
            let at = [x + 34.0, y, wide - 42.0, 30.0];
            let look = said(12.5, false, true);
            cells.push(Cell::new(at, look, words.get("agenda.offer")));
            y += 34.0;
        }
        // What was done goes first when there is no room for all.
        let left = self.things.iter().filter(|one| !one.done).count();
        let shown = self.things.iter().take(MOST.max(left.min(MOST)));
        for (nth, one) in shown.enumerate() {
            // Its hour, its colour, what it is, and whether it is done.
            let hour = one.at.map(|at| format!("{}:{:02}", at / 60, at % 60));
            let look = Look::Words {
                size: 12.5,
                bold: true,
                quiet: one.done,
                middle: false,
            };
            let place = [x, y, 42.0, 38.0];
            cells.push(Cell::new(place, look, hour.unwrap_or_default()));
            let colour = if one.done {
                DONE
            } else {
                super::forms::hue(nth, one, now)
            };
            let strip = [x + 46.0, y + 5.0, 3.0, 28.0];
            cells.push(Cell::new(strip, Look::Hued(colour), ""));
            let text = [x + 58.0, y + 2.0, wide - 92.0, 18.0];
            let look = said(13.0, !one.done, one.done);
            cells.push(Cell::new(text, look, &*one.text));
            let at = [x + 58.0, y + 20.0, wide - 92.0, 15.0];
            cells.push(Cell::new(at, said(11.5, false, true), how(one, now, words)));
            if one.event.is_some() {
                let mark = [x + wide - 24.0, y + 11.0, 16.0, 16.0];
                cells.push(Cell::new(mark, Look::Mark("calendar", Kind::Quiet), ""));
                y += 40.0;
                continue;
            }
            let act = Act::Task(one.widget.clone(), one.id.clone(), !one.done);
            let tick = [x + wide - 26.0, y + 9.0, 20.0, 20.0];
            let tick = Cell::new(tick, Look::Tick, &*one.text);
            cells.push(tick.chosen(one.done).does(act));
            y += 40.0;
        }
        if self.things.len() > MOST {
            let more = words.with("day.more", "n", &(self.things.len() - MOST).to_string());
            let first = self.things.iter().find(|one| one.event.is_none());
            let cell = Cell::new([x, y, wide, 26.0], said(12.0, false, true), more);
            cells.push(match first {
                Some(first) => cell.does(Act::Open(first.widget.clone())),
                None => cell,
            });
            y += 28.0;
        }
        y += 4.0;
        if self.thinks {
            let at = [x + 2.0, y, wide - 4.0, 34.0];
            cells.push(Cell::new(
                at,
                said(12.5, false, true),
                words.get("day.thinks"),
            ));
            return y + 42.0;
        }
        let asks = self.asks && written.trim().chars().count() > 12;
        let tools = if asks { 72.0 } else { 38.0 };
        let field = [x, y, wide - tools, 34.0];
        cells.push(Cell::new(field, Look::Field, words.get("day.add")));
        let mut end = x + wide - 34.0;
        let add = Cell::new(
            [end, y, 34.0, 34.0],
            Look::Icon("plus"),
            words.get("wish.add"),
        );
        cells.push(add.does(Act::DayAdd(false)));
        if asks {
            end -= 34.0;
            let several = [end, y, 34.0, 34.0];
            let several = Cell::new(several, Look::Icon("sparkles"), words.get("day.split"));
            cells.push(several.does(Act::DayAdd(true)));
        }
        y += 38.0;
        // When it would be, before it is added.
        if let Some((when, what)) = sense::moment(written, now).filter(|(_, what)| !what.is_empty())
        {
            let when = super::chores::when(&when.bell(), now, words);
            let at = [x + 2.0, y, wide - 4.0, 18.0];
            cells.push(Cell::new(
                at,
                said(11.5, false, true),
                format!("{what} · {when}"),
            ));
            y += 20.0;
        }
        y
    }
}

pub(crate) const RULES: &str = "\"text\" holds one or several things the person has to do, said in \
    a row. Put them apart. Answer {\"tasks\": [{\"title\": \"short, as they would write it, with no \
    hour in it\", \"date\": \"YYYY-MM-DD\", \"at\": \"HH:MM\"}]}: at most 12, in the order they were \
    said; leave \"at\" out when no hour is said nor meant (\"in the afternoon\" is 17:00, \"in the \
    morning\" 09:00, \"at night\" 21:00), and \"date\" out when no day is. \"now\" is their clock: \
    nothing is before it. Add nothing they did not say.";

/// What was written, put apart: what to do and when.
pub(crate) fn apart(answer: &Value, now: &Now) -> Vec<(String, Option<Value>)> {
    let tasks = answer["tasks"].as_array().into_iter().flatten().take(12);
    let one = |task: &Value| {
        let one = serde_json::json!({
            "act": "task", "title": task["title"], "date": task["date"], "at": task["at"],
        });
        match super::wishes::answered(&one, now, &[])? {
            super::wishes::Wish::Task(text, when) => Some((text, when.map(|when| when.bell()))),
            _ => None,
        }
    };
    tasks.filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;
    use serde_json::json;

    /// It is Wednesday the 23rd of December of 2026, at 16:05.
    fn pins() -> Vec<PinnedApp> {
        let bell =
            |at: &str, date: &str, days: &[u8]| json!({ "at": at, "date": date, "days": days });
        serde_json::from_value(
            json!([{ "id": "f", "kind": "widget", "widget": "focus", "style": { "tasks": [
            { "id": "1", "text": "Buy bread" },
            { "id": "2", "text": "Call Ana", "remind": bell("17:00", "2026-12-23", &[]) },
            { "id": "3", "text": "Dentist", "remind": bell("09:00", "2026-12-24", &[]) },
            { "id": "4", "text": "Gym", "remind": bell("20:00", "", &[3]) },
            { "id": "5", "text": "Long gone", "done": true, "doneOn": "2026-12-20" },
            { "id": "6", "text": "Forgotten", "remind": bell("10:00", "2026-12-23", &[]) },
            { "id": "7", "text": "Next week", "remind": bell("10:00", "2026-12-30", &[]) },
            { "id": "8", "text": "Done today", "done": true, "doneOn": "2026-12-23" }
        ] } }]),
        )
        .unwrap()
    }

    fn event(day: i64, at: Option<(i64, i64)>, text: &str, place: &str) -> Event {
        Event {
            day: days_of(2026, 12, 23) + day,
            at,
            text: text.into(),
            place: place.into(),
        }
    }

    #[test]
    fn a_calendar_is_seen_among_the_tasks_and_never_ticked() {
        let agenda = [
            event(-1, Some((600, 660)), "Yesterday", ""),
            event(0, Some((540, 600)), "Over", ""),
            event(0, Some((930, 1020)), "Class", "Room 3"),
            event(
                0,
                Some((1080, 1140)),
                "Meeting",
                "https://meet.example.com/a",
            ),
            event(0, None, "Birthday", ""),
            event(1, Some((600, 660)), "Tomorrow's", "Office"),
            event(2, Some((600, 660)), "Later", ""),
        ];
        let all = things(&[], &agenda, &NOW);
        let words = words("en");
        let told: Vec<(&str, String)> = all
            .iter()
            .map(|one| (one.text.as_str(), how(one, &NOW, words)))
            .collect();
        assert_eq!(
            told,
            [
                ("Class", "Now · until 17:00 · Room 3".into()),
                ("Meeting", "Today".into()),
                ("Birthday", "All day".into()),
                ("Tomorrow's", "Tomorrow · Office".into()),
            ]
        );
        let day = Day {
            things: all,
            ..Default::default()
        };
        let mut cells = Vec::new();
        day.cells(&mut cells, [12.0, 0.0, 300.0], "", (&NOW, words));
        assert!(!cells.iter().any(|cell| matches!(cell.look, Look::Tick)));
        assert!(!cells
            .iter()
            .any(|cell| matches!(cell.act, Some(Act::Task(..)))));
    }

    #[test]
    fn who_gave_no_calendar_is_told_where_it_goes() {
        let day = Day {
            offers: Some("k".into()),
            ..Default::default()
        };
        let mut cells = Vec::new();
        day.cells(&mut cells, [12.0, 0.0, 300.0], "", (&NOW, words("en")));
        let to = Act::Settings(Some("widget:k#agenda".into()));
        assert!(cells.iter().any(|cell| cell.act == Some(to.clone())));
    }

    #[test]
    fn the_day_has_what_is_of_it_in_its_order() {
        let all = things(&pins(), &[], &NOW);
        let names: Vec<&str> = all.iter().map(|one| one.text.as_str()).collect();
        assert_eq!(
            names,
            [
                "Forgotten",
                "Call Ana",
                "Gym",
                "Buy bread",
                "Dentist",
                "Done today"
            ]
        );
        let told: Vec<String> = all.iter().map(|one| when(one, &NOW, words("en"))).collect();
        assert_eq!(
            told[..5],
            [
                "Late · 10:00",
                "17:00 · In 55 min",
                "20:00",
                "Any time",
                "Tomorrow 9:00"
            ]
        );
    }

    #[test]
    fn it_is_laid_out_with_its_line_and_when_that_would_be() {
        for lang in ["en", "es", "pt", "fr", "de"] {
            for written in ["", "gym at 8", "dentist tomorrow at 10, bread and call Ana"] {
                let day = Day {
                    things: things(&pins(), &[], &NOW),
                    offers: None,
                    asides: vec![("cloud", "Madrid 12°".into(), "w".into())],
                    asks: true,
                    thinks: false,
                };
                let mut cells = Vec::new();
                let end = day.cells(&mut cells, [14.0, 0.0, 292.0], written, (&NOW, words(lang)));
                for cell in &cells {
                    let [x, y, w, h] = cell.at;
                    assert!(x >= 9.9 && x + w <= 310.1 && y + h <= end + 0.1, "{cell:?}");
                }
                let splits = cells.iter().any(|cell| cell.act == Some(Act::DayAdd(true)));
                assert_eq!(splits, written.len() > 12, "{written}");
                assert_eq!(
                    cells
                        .iter()
                        .any(|cell| cell.name.contains("20:00") && cell.name.contains("gym")),
                    written == "gym at 8"
                );
            }
        }
        let mut cells = Vec::new();
        Day::default().cells(&mut cells, [14.0, 0.0, 292.0], "", (&NOW, words("en")));
        assert!(cells
            .iter()
            .any(|cell| cell.name == "Nothing planned for today"));
    }

    #[test]
    fn several_things_are_put_apart_and_checked() {
        let answer = json!({ "tasks": [
            { "title": "Dentista", "date": "2026-12-24", "at": "10:00" },
            { "title": "Pan" },
            { "title": "Ayer", "date": "2026-12-01", "at": "10:00" },
            { "title": "" }, { "no": 1 }
        ] });
        let all = apart(&answer, &NOW);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].1.as_ref().unwrap()["date"], "2026-12-24");
        assert_eq!(
            (all[1].1.is_none(), all[2].1.is_none()),
            (true, true),
            "nothing rings in the past"
        );
        assert!(apart(&json!({ "no": "x" }), &NOW).is_empty());
    }
}
