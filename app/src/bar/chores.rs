//! The panel of focus: a while to work in, and what there is to do.
use super::cards::{done, left, Style};
use super::gauge::{button, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::{civil, days_of, Now, Words};
use serde_json::{json, Value};

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Chore {
    /// The timer begins, or waits.
    Toggle,
    Reset,
    /// Five minutes more of what is left.
    More,
    Longer,
    Shorter,
    /// "dnd" or "tuckDuringFocus".
    Flag(&'static str, bool),
    Done(String, bool),
    Gone(String),
    /// What was written is one more.
    Add,
    /// Its name is written again.
    Name(String),
    /// When it rings: there, or away.
    Bell(String),
    /// Ring on that weekday too, or not (0 is Sunday).
    Day(u8),
    Keep,
    NoBell,
}

/// What is being written, when it is not a new one.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) enum Writing {
    #[default]
    New,
    Name(String),
    /// The time of its bell, and the days it repeats on.
    Bell(String, Vec<u8>),
}

#[derive(Default)]
pub(crate) struct Chores {
    pub writing: Writing,
}

/// "9:5", "9.30", "21h15" → "09:05", "09:30", "21:15".
pub(crate) fn time_of(text: &str) -> Option<String> {
    let (hours, minutes) = text.trim().split_once([':', '.', 'h', 'H'])?;
    let number = |text: &str| {
        let text = text.trim();
        let digits = (1..=2).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| text.parse::<u32>().ok()).flatten()
    };
    let (hours, minutes) = (number(hours)?, number(minutes)?);
    (hours < 24 && minutes < 60).then(|| format!("{hours:02}:{minutes:02}"))
}

fn today_of(now: &Now) -> i64 {
    days_of(now.year.into(), now.month.into(), now.day.into())
}

/// A bell for that time: today if it is still ahead, or the next day.
fn bell(at: &str, days: &[u8], now: &Now) -> Value {
    let ahead = crate::clock::minutes_of(at)
        .is_some_and(|at| at > u32::from(now.hour) * 60 + u32::from(now.minute));
    let (year, month, day) = civil(today_of(now) + i64::from(!ahead));
    let mut days = days.to_vec();
    days.sort_unstable();
    json!({ "at": at, "days": days, "date": format!("{year:04}-{month:02}-{day:02}") })
}

/// "Call Ana tomorrow at 5" → what to do, and when to be told.
fn split(text: &str, now: &Now) -> (String, Option<Value>) {
    match super::sense::moment(text, now) {
        Some((when, what)) if !what.is_empty() => (what, Some(when.bell())),
        _ => (text.trim().into(), None),
    }
}

/// "Today 09:30", "Mon Wed · 09:30", "Every day · 09:30".
pub(crate) fn when(bell: &Value, now: &Now, words: &Words) -> String {
    let at = bell["at"].as_str().unwrap_or("");
    let days: Vec<u8> = bell["days"].as_array().map_or_else(Vec::new, |all| {
        all.iter()
            .filter_map(|day| Some(day.as_u64()? as u8))
            .collect()
    });
    if days.len() == 7 {
        return format!("{} · {at}", words.get("remind.everyDay"));
    }
    if !days.is_empty() {
        let week = (1..8).map(|day| day % 7).filter(|day| days.contains(day));
        let names: Vec<&str> = week.map(|day| words.weekday_name(day)).collect();
        return format!("{} · {at}", names.join(" "));
    }
    let date = bell["date"].as_str().unwrap_or("");
    let part = |range: std::ops::Range<usize>| date.get(range)?.parse::<i64>().ok();
    let day = (|| Some(days_of(part(0..4)?, part(5..7)?, part(8..10)?)))();
    match day.map(|day| day - today_of(now)) {
        Some(0) => format!("{} {at}", words.get("focus.today")),
        Some(1) => format!("{} {at}", words.get("remind.tomorrow")),
        Some(_) => format!("{} {at}", words.day_of(day.unwrap_or(0))),
        None => at.into(),
    }
}

fn minutes(style: &Style) -> i64 {
    let asked = style.number("minutes").filter(|many| *many != 0.0);
    asked.unwrap_or(25.0).clamp(1.0, 180.0).round() as i64
}

/// Begin to count that long, from now.
pub(crate) fn begin(style: &mut Value, minutes: i64, now: &Now) {
    style["minutes"] = minutes.clamp(1, 180).into();
    style["remaining"] = Value::Null;
    style["endsAt"] = (now.ms + minutes.clamp(1, 180) * 60_000).into();
}

/// One more to do. False when it says nothing, or there are too many.
pub(crate) fn put(style: &mut Value, text: &str, bell: Option<Value>, id: String) -> bool {
    let many = style["tasks"].as_array().map_or(0, Vec::len);
    if text.is_empty() || many >= 100 {
        return false;
    }
    let mut one = json!({ "id": id, "done": false, "text": text });
    if let Some(bell) = bell {
        one["remind"] = bell;
    }
    match style["tasks"].as_array_mut() {
        Some(all) => all.push(one),
        None => style["tasks"] = json!([one]),
    }
    true
}

/// It was ticked by mistake: it is to be done, and rings when it did.
pub(crate) fn undone(pins: &mut [crate::config::PinnedApp], widget: &str, task: &str) {
    for pin in pins {
        undone(&mut pin.children, widget, task);
        if pin.id != widget {
            continue;
        }
        let tasks = pin.style.as_mut().and_then(|style| style.get_mut("tasks"));
        for one in tasks.and_then(Value::as_array_mut).into_iter().flatten() {
            if one["id"] == task {
                one["done"] = false.into();
                one["doneOn"] = "".into();
                if one["remind"]["snooze"].is_number() {
                    one["remind"]["snooze"] = 0.into();
                }
            }
        }
    }
}

/// These are not wanted after all.
pub(crate) fn forget(pins: &mut [crate::config::PinnedApp], ids: &[String]) {
    for pin in pins {
        forget(&mut pin.children, ids);
        let tasks = pin.style.as_mut().and_then(|style| style.get_mut("tasks"));
        if let Some(tasks) = tasks.and_then(Value::as_array_mut) {
            tasks.retain(|one| !ids.iter().any(|id| one["id"] == id.as_str()));
        }
    }
}

/// Do it on what the widget keeps. False when there is nothing to change.
pub(crate) fn apply(
    chore: &Chore,
    style: &mut Value,
    written: &str,
    writing: &Writing,
    (now, id): (&Now, String),
) -> bool {
    if !style.is_object() {
        *style = json!({});
    }
    let kept = style.clone();
    let seen = Style::from(&kept);
    let long = |style: &mut Value, many: i64| {
        style["minutes"] = many.clamp(1, 180).into();
        style["endsAt"] = Value::Null;
        style["remaining"] = Value::Null;
    };
    let now_long = minutes(&seen);
    let edit = |style: &mut Value, id: &str, with: &mut dyn FnMut(&mut Value)| {
        let tasks = style["tasks"].as_array_mut();
        let one = tasks.and_then(|all| all.iter_mut().find(|one| one["id"] == id));
        one.map(with).is_some()
    };
    match chore {
        Chore::Toggle => {
            let seconds = left(&seen, now.ms);
            let runs = seen.number("endsAt").is_some_and(|end| end != 0.0) && seconds > 0;
            if runs {
                style["remaining"] = seconds.into();
                style["endsAt"] = Value::Null;
            } else {
                let seconds = if seconds > 0 { seconds } else { now_long * 60 };
                style["remaining"] = Value::Null;
                style["endsAt"] = (now.ms + seconds * 1000).into();
            }
        }
        Chore::More => {
            const FIVE: i64 = 5 * 60;
            let runs = seen.number("endsAt").is_some_and(|end| end != 0.0);
            let seconds = (left(&seen, now.ms) + FIVE).min(180 * 60);
            if runs {
                style["endsAt"] = (now.ms + seconds * 1000).into();
            } else {
                style["remaining"] = seconds.into();
            }
        }
        Chore::Reset => long(style, now_long),
        Chore::Longer if now_long < 5 => long(style, 5),
        Chore::Longer => long(style, now_long / 5 * 5 + 5),
        Chore::Shorter if now_long <= 5 => long(style, 1),
        Chore::Shorter => long(style, (now_long + 4) / 5 * 5 - 5),
        Chore::Flag(name, on) => style[*name] = (*on).into(),
        Chore::Done(id, on) => {
            let day = if *on { now.date() } else { String::new() };
            return edit(style, id, &mut |one| {
                one["done"] = (*on).into();
                one["doneOn"] = day.clone().into();
                if one["remind"]["snooze"].is_number() {
                    one["remind"]["snooze"] = 0.into();
                }
            });
        }
        Chore::Gone(id) => {
            if let Some(all) = style["tasks"].as_array_mut() {
                all.retain(|one| one["id"] != **id);
            }
        }
        Chore::Add => {
            let (text, bell) = split(written, now);
            return put(style, &text, bell, id);
        }
        Chore::Keep => match writing {
            Writing::Name(id) => {
                let text = written.trim();
                return !text.is_empty() && edit(style, id, &mut |one| one["text"] = text.into());
            }
            Writing::Bell(id, days) => {
                let Some(at) = time_of(written) else {
                    return false;
                };
                return edit(style, id, &mut |one| {
                    one["done"] = false.into();
                    one["doneOn"] = "".into();
                    one["remind"] = bell(&at, days, now);
                });
            }
            Writing::New => return false,
        },
        Chore::NoBell => {
            let Writing::Bell(id, _) = writing else {
                return false;
            };
            return edit(style, id, &mut |one| {
                if let Some(one) = one.as_object_mut() {
                    one.remove("remind");
                }
            });
        }
        Chore::Name(_) | Chore::Bell(_) | Chore::Day(_) => return false,
    }
    true
}

impl Chores {
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        (style, written): (&Style, &str),
        (now, week_start): (&Now, u8),
        words: &Words,
    ) -> f32 {
        let does = |chore: Chore| Act::Chore(chore);
        let seconds = left(style, now.ms);
        let runs = style.number("endsAt").is_some_and(|end| end != 0.0) && seconds > 0;
        let whole = minutes(style) * 60;
        let dial = [PAD + (INNER - 128.0) / 2.0, y, 128.0, 128.0];
        let part = (seconds as f32 / whole.max(1) as f32).min(1.0);
        let text = format!("{:02}:{:02}", seconds / 60, seconds % 60);
        cells.push(Cell::new(dial, Look::Dial(part, runs), text));
        y += 140.0;
        // What it does, and what it keeps quiet, in one row.
        let (dnd, tuck) = (style.on("dnd"), style.on("tuckDuringFocus"));
        let start = [PAD + 40.0, y, INNER - 160.0, 36.0];
        let look = Look::Button {
            glyph: if runs { "pause" } else { "play" },
            kind: Kind::Primary,
        };
        let says = words.get(if runs { "focus.pause" } else { "focus.start" });
        cells.push(Cell::new(start, look, says).does(does(Chore::Toggle)));
        let reset = [PAD, y, 36.0, 36.0];
        let again = Cell::new(reset, Look::Icon("refresh"), words.get("focus.reset"));
        cells.push(again.does(does(Chore::Reset)));
        let mut x = PAD + INNER - 114.0;
        for (glyph, says, on, flag) in [
            ("moon", "focus.dnd", dnd, "dnd"),
            ("eye-off", "focus.tuck", tuck, "tuckDuringFocus"),
        ] {
            let place = [x, y, 36.0, 36.0];
            let cell = Cell::new(place, Look::Icon(glyph), words.get(says)).chosen(on);
            cells.push(cell.does(does(Chore::Flag(flag, !on))));
            x += 40.0;
        }
        y += 46.0;
        let look = said(12.5, false, true, false);
        let place = [PAD, y, INNER - 120.0, 32.0];
        cells.push(Cell::new(place, look, words.get("focus.duration")));
        let from = PAD + INNER - 112.0;
        let less = Cell::new([from, y, 32.0, 32.0], Look::Icon("minus"), "−5");
        cells.push(less.does(does(Chore::Shorter)));
        let value = [from + 32.0, y, 48.0, 32.0];
        let look = said(13.5, true, false, true);
        cells.push(Cell::new(value, look, minutes(style).to_string()));
        let more = Cell::new([from + 80.0, y, 32.0, 32.0], Look::Icon("plus"), "+5");
        cells.push(more.does(does(Chore::Longer)));
        y += 40.0;
        cells.push(Cell::new([PAD, y, INNER, 1.0], Look::Line, ""));
        y += 8.0;

        let tasks = style.list("tasks");
        let today = now.date();
        let title = [PAD, y, INNER - 60.0, 28.0];
        let look = said(13.0, true, false, false);
        cells.push(Cell::new(title, look, words.get("w.tasks")));
        if !tasks.is_empty() {
            let many = tasks.iter().filter(|one| done(one, &today)).count();
            let place = [PAD + INNER - 60.0, y, 58.0, 28.0];
            let says = format!("{many}/{}", tasks.len());
            cells.push(Cell::new(place, Look::Side, says));
        }
        y += 32.0;
        for one in tasks {
            y = self.row(cells, y, one, written, (now, &today, week_start), words);
        }
        if tasks.is_empty() {
            y = nothing(cells, y, words.get("remind.hint"));
        }
        if self.writing == Writing::New {
            let field = [PAD, y, INNER - 42.0, 34.0];
            cells.push(Cell::new(field, Look::Field, words.get("focus.newTask")));
            let go = [PAD + INNER - 34.0, y, 34.0, 34.0];
            let add = Cell::new(go, Look::Icon("plus"), words.get("focus.newTask"));
            cells.push(add.does(does(Chore::Add)));
            y += 42.0;
        }
        y
    }

    fn row(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        one: &Value,
        written: &str,
        (now, today, week_start): (&Now, &str, u8),
        words: &Words,
    ) -> f32 {
        let does = |chore: Chore| Act::Chore(chore);
        let text = one["text"].as_str().unwrap_or("");
        let id = one["id"].as_str().unwrap_or("").to_string();
        let ticked = done(one, today);
        let box4 = [PAD, y + 8.0, 20.0, 20.0];
        let tick = Cell::new(box4, Look::Tick, text).chosen(ticked);
        cells.push(tick.does(does(Chore::Done(id.clone(), !ticked))));
        let from = PAD + 30.0;
        if self.writing == Writing::Name(id.clone()) {
            let field = [from, y + 1.0, INNER - 72.0, 34.0];
            cells.push(Cell::new(field, Look::Field, words.get("apps.rename")));
            let keep = [PAD + INNER - 34.0, y + 1.0, 34.0, 34.0];
            let keep = Cell::new(keep, Look::Icon("check"), words.get("remind.save"));
            cells.push(keep.does(does(Chore::Keep)));
            return y + 42.0;
        }
        let bell = one.get("remind").filter(|bell| bell.is_object());
        let room = INNER - 30.0 - 60.0;
        let tall = if bell.is_some() { 20.0 } else { 36.0 };
        let look = said(13.0, false, ticked, false);
        let name = Cell::new([from, y, room, tall], look, text);
        let name = name.says(words.get("apps.rename"));
        cells.push(name.does(does(Chore::Name(id.clone()))));
        if let Some(bell) = bell {
            let look = said(11.5, false, true, false);
            let place = [from, y + 19.0, room, 16.0];
            cells.push(Cell::new(place, look, when(bell, now, words)));
        }
        let ring = [PAD + INNER - 60.0, y + 4.0, 28.0, 28.0];
        let ring = Cell::new(ring, Look::Icon("bell"), words.get("remind.add")).says(text);
        let ring = ring.does(does(Chore::Bell(id.clone())));
        cells.push(ring.chosen(bell.is_some()));
        let gone = [PAD + INNER - 30.0, y + 4.0, 28.0, 28.0];
        let gone = Cell::new(gone, Look::Icon("x"), words.get("apps.remove")).says(text);
        cells.push(gone.does(does(Chore::Gone(id.clone()))));
        y += 40.0;
        let days = match &self.writing {
            Writing::Bell(of, days) if *of == id => days,
            _ => return y,
        };
        // Like a phone's alarm: a time, and the days it repeats on.
        cells.push(Cell::new([PAD, y, INNER, 118.0], Look::Plate, ""));
        let field = [PAD + 10.0, y + 10.0, 76.0, 32.0];
        cells.push(Cell::new(field, Look::Field, words.get("remind.time")));
        let look = said(11.5, false, true, false);
        let at = time_of(written);
        let says = match &at {
            Some(at) => when(&self::bell(at, days, now), now, words),
            None => words.get("remind.badTime").into(),
        };
        let place = [PAD + 96.0, y + 10.0, INNER - 106.0, 32.0];
        cells.push(Cell::new(place, look, says));
        let wide = (INNER - 20.0) / 7.0;
        for nth in 0..7_u8 {
            let day = (week_start + nth) % 7;
            let name = words.weekday_name(day);
            let letter = name.chars().next().map_or(String::new(), |letter| {
                letter.to_uppercase().collect::<String>()
            });
            let x = PAD + 10.0 + f32::from(nth) * wide;
            let place = [x, y + 48.0, wide - 4.0, 26.0];
            let on = days.contains(&day);
            let kind = if on { Kind::Primary } else { Kind::Plain };
            let cell = button(place, "", kind, &letter).says(name).chosen(on);
            cells.push(cell.does(does(Chore::Day(day))));
        }
        let keep = [PAD + INNER - 100.0, y + 82.0, 90.0, 28.0];
        let keep = button(keep, "", Kind::Primary, words.get("remind.save"));
        cells.push(if at.is_some() {
            keep.does(does(Chore::Keep))
        } else {
            keep
        });
        if bell.is_some() {
            let gone = [PAD + INNER - 196.0, y + 82.0, 90.0, 28.0];
            let gone = button(gone, "", Kind::Quiet, words.get("apps.remove"));
            cells.push(gone.does(does(Chore::NoBell)));
        }
        y + 126.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;

    fn doing(style: &mut Value, chore: Chore, written: &str, writing: &Writing) -> bool {
        apply(&chore, style, written, writing, (&NOW, "new".into()))
    }

    #[test]
    fn five_minutes_more_are_of_what_is_left() {
        let more = |style: &mut Value| {
            apply(&Chore::More, style, "", &Writing::New, (&NOW, "x".into()));
            left(&Style::from(&style.clone()), NOW.ms)
        };
        let mut runs = json!({ "minutes": 25, "endsAt": NOW.ms + 90_000 });
        assert_eq!(more(&mut runs), 390);
        assert!(runs["endsAt"].as_i64().unwrap() > NOW.ms, "it goes on");
        let mut waits = json!({ "minutes": 25, "remaining": 60 });
        assert_eq!(more(&mut waits), 360);
        assert!(waits["endsAt"].is_null());
        let mut most = json!({ "minutes": 180 });
        assert_eq!(more(&mut most), 180 * 60);
    }

    #[test]
    fn a_task_that_ends_with_a_time_rings_then() {
        let mut style = json!({});
        let new = &Writing::New;
        assert!(doing(&mut style, Chore::Add, " Call Ana 17:30 ", new));
        assert!(doing(&mut style, Chore::Add, "Breakfast 9.05", new));
        assert!(doing(&mut style, Chore::Add, "Read version 2.0", new));
        assert!(!doing(&mut style, Chore::Add, "  ", new));
        let tasks = style["tasks"].as_array().unwrap();
        assert_eq!(tasks[0]["text"], "Call Ana");
        // It is 16:05 of the 23rd: one is still ahead, the other is for tomorrow.
        assert_eq!(tasks[0]["remind"]["date"], "2026-12-23");
        assert_eq!(
            tasks[1]["remind"],
            json!({ "at": "09:05", "days": [], "date": "2026-12-24" })
        );
        assert_eq!(tasks[2]["text"], "Read version 2.0");
        assert!(tasks[2].get("remind").is_none());
    }

    #[test]
    fn the_timer_waits_and_goes_on_where_it_was() {
        let new = &Writing::New;
        let mut style = json!({ "minutes": 10 });
        doing(&mut style, Chore::Toggle, "", new);
        assert_eq!(style["endsAt"], NOW.ms + 600_000);
        style["endsAt"] = (NOW.ms + 90_000).into();
        doing(&mut style, Chore::Toggle, "", new);
        assert_eq!(
            (&style["remaining"], &style["endsAt"]),
            (&json!(90), &Value::Null)
        );
        doing(&mut style, Chore::Toggle, "", new);
        assert_eq!(style["endsAt"], NOW.ms + 90_000);
        for (chore, want) in [
            (Chore::Longer, 15),
            (Chore::Shorter, 10),
            (Chore::Shorter, 5),
            (Chore::Shorter, 1),
            (Chore::Longer, 5),
        ] {
            doing(&mut style, chore, "", new);
            assert_eq!(style["minutes"], want);
        }
        assert_eq!(style["endsAt"], Value::Null, "another length begins again");
    }

    #[test]
    fn a_bell_is_put_changed_and_taken_off() {
        let mut style = json!({ "tasks": [{ "id": "a", "text": "Water", "done": true }] });
        let bell = Writing::Bell("a".into(), vec![3, 1]);
        assert!(
            !doing(&mut style, Chore::Keep, "25:00", &bell),
            "no such time"
        );
        assert!(doing(&mut style, Chore::Keep, "9h5", &bell));
        let one = &style["tasks"][0];
        assert_eq!(one["done"], false);
        assert_eq!(one["remind"]["days"], json!([1, 3]));
        assert_eq!(when(&one["remind"], &NOW, words("en")), "Mon Wed · 09:05");
        assert!(doing(&mut style, Chore::NoBell, "", &bell));
        assert!(style["tasks"][0].get("remind").is_none());
        let name = Writing::Name("a".into());
        assert!(doing(&mut style, Chore::Keep, " Plants ", &name));
        assert_eq!(style["tasks"][0]["text"], "Plants");
        assert!(!doing(&mut style, Chore::Keep, " ", &name));
    }

    #[test]
    fn only_one_thing_is_written_at_a_time() {
        let style =
            json!({ "tasks": [{ "id": "a", "text": "Water" }, { "id": "b", "text": "Read" }] });
        for (writing, looks) in [
            (Writing::New, "Add task"),
            (Writing::Name("a".into()), "Rename"),
            (Writing::Bell("b".into(), vec![]), "Time"),
        ] {
            let mut cells = Vec::new();
            let chores = Chores { writing };
            let seen = (&Style::from(&style), "9:30");
            chores.cells(&mut cells, 0.0, seen, (&NOW, 1), words("en"));
            let fields: Vec<_> = cells
                .iter()
                .filter(|cell| cell.look == Look::Field)
                .collect();
            assert_eq!(fields.len(), 1);
            assert_eq!(fields[0].name, looks);
        }
    }

    #[test]
    fn no_task_can_end_the_dock() {
        crate::util::batter::texts(&["Call Ana 09:30 · 2026-12-28", "7pm", "25:61"], |text| {
            time_of(text);
        });
    }
}
