//! The shapes a widget can have on the bar. Each says the same in its own way,
//! and has the widths it can be read in: pulled out of them, it is the shape
//! that is made for that width.
use super::cards::{self, widget_of, Body, Card, Push, Ring, Sight, Style};
use super::day::{things, Thing};
use super::sky::sort;
use super::words::{days_of, Now};
use crate::colour::Rgb;
use crate::config::PinnedApp;
use serde_json::Value;

/// How it is known, what it is called (`form.*`) and how many icons wide it
/// is: when it is chosen, and the least and the most.
#[derive(PartialEq, Debug)]
pub(crate) struct Form {
    pub key: &'static str,
    pub word: &'static str,
    pub span: u8,
    from: u8,
    to: u8,
}
const fn form(key: &'static str, word: &'static str, span: u8, [from, to]: [u8; 2]) -> Form {
    Form {
        key,
        word,
        span,
        from,
        to,
    }
}

static CLOCK: [Form; 9] = [
    form("date", "form.date", 2, [2, 3]),
    form("hands", "form.hands", 1, [1, 1]),
    form("night", "form.night", 1, [1, 1]),
    form("time", "form.time", 2, [1, 2]),
    form("leaf", "form.leaf", 1, [1, 1]),
    form("sky", "form.sky", 3, [3, 3]),
    form("next", "form.next", 3, [2, 3]),
    form("three", "form.three", 3, [3, 3]),
    form("week", "form.week", 3, [3, 3]),
];
static CALENDAR: [Form; 3] = [
    form("date", "form.date", 2, [2, 3]),
    form("leaf", "form.leaf", 1, [1, 1]),
    form("week", "form.week", 3, [3, 3]),
];
static FOCUS: [Form; 3] = [
    form("go", "form.go", 2, [2, 3]),
    form("hoop", "form.hoop", 1, [1, 1]),
    form("edge", "form.edge", 2, [2, 3]),
];
static WEATHER: [Form; 4] = [
    form("now", "form.now", 2, [2, 2]),
    form("small", "form.small", 1, [1, 1]),
    form("more", "form.more", 3, [3, 3]),
    form("hours", "form.hours", 3, [3, 3]),
];
static MEDIA: [Form; 4] = [
    form("song", "form.song", 3, [2, 3]),
    form("cover", "form.cover", 1, [1, 1]),
    form("buttons", "form.controls", 3, [3, 3]),
    form("track", "form.track", 3, [3, 3]),
];
static SYSTEM: [Form; 2] = [
    form("hoops", "form.hoops", 0, [0, 9]),
    form("graph", "form.graph", 2, [2, 3]),
];
static DEVICES: [Form; 2] = [
    form("hoops", "form.hoops", 2, [1, 3]),
    form("name", "form.name", 2, [2, 3]),
];
static VOLUME: [Form; 3] = [
    form("level", "form.level", 1, [1, 1]),
    form("bar", "form.bar", 2, [2, 3]),
    form("hoop", "form.hoop", 1, [1, 1]),
];
static BATTERY: [Form; 3] = [
    form("hoop", "form.hoop", 1, [1, 1]),
    form("level", "form.level", 1, [1, 1]),
    form("name", "form.name", 2, [2, 3]),
];
static NOTES: [Form; 2] = [
    form("text", "form.text", 3, [2, 3]),
    form("sheet", "form.sheet", 1, [1, 1]),
];
static COPIED: [Form; 2] = [
    form("text", "form.last", 3, [2, 3]),
    form("sheet", "form.icon", 1, [1, 1]),
];
static STATE: [Form; 2] = [
    form("name", "form.name", 2, [2, 3]),
    form("icon", "form.icon", 1, [1, 1]),
];
static COUNT: [Form; 2] = [
    form("hoop", "form.hoop", 1, [1, 1]),
    form("name", "form.name", 2, [2, 3]),
];

/// The shapes of a widget, the usual one of each width first.
pub(crate) fn forms(widget: &str) -> &'static [Form] {
    match widget {
        "clock" => &CLOCK,
        "calendar" => &CALENDAR,
        "focus" => &FOCUS,
        "weather" => &WEATHER,
        "media" => &MEDIA,
        "system" => &SYSTEM,
        "devices" => &DEVICES,
        "volume" => &VOLUME,
        "battery" => &BATTERY,
        "notes" => &NOTES,
        "clipboard" => &COPIED,
        "pulso" | "wifi" | "bluetooth" | "winsettings" | "lighting" | "meetings" => &STATE,
        "ai" | "updates" | "collector" | "mail" | "messages" => &COUNT,
        "assistant" => &STATE,
        _ => &[],
    }
}

/// The one the person chose, whatever the width.
pub(crate) fn chosen(pin: &PinnedApp) -> Option<&'static Form> {
    let key = Style::of(pin).text("form");
    forms(widget_of(pin)).iter().find(|form| form.key == key)
}

/// The one it has at this width.
pub(crate) fn form_of(pin: &PinnedApp, span: u8) -> &'static str {
    let fits = |form: &&Form| (form.from..=form.to).contains(&span);
    let mut all = forms(widget_of(pin)).iter();
    chosen(pin)
        .filter(fits)
        .or_else(|| all.find(fits))
        .map_or("", |form| form.key)
}

/// The same, for a dock that stands up: there a widget has the place of an
/// icon, whatever it has lying down.
pub(crate) fn narrow(pin: &PinnedApp) -> PinnedApp {
    let mut worn = pin.clone();
    let widget = widget_of(pin).to_string();
    let fits = chosen(pin).is_some_and(|form| (form.from..=form.to).contains(&1));
    let mut style = worn.style.take().filter(serde_json::Value::is_object);
    let style = style.get_or_insert_with(|| serde_json::json!({}));
    if widget == "system" {
        // It has as many rings as it is asked for, one under another.
        style["form"] = "hoops".into();
    } else {
        style["span"] = 1.into();
        if widget == "clock" && !fits {
            // What was read there is still read.
            style["form"] = "time".into();
        }
    }
    worn.style = Some(std::mem::take(style));
    worn
}

/// What is drawn in a card, when it is not only a line of words.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Art {
    /// A face with hands.
    Dial {
        minutes: u16,
        night: bool,
    },
    /// A figure over a line, and beside them the sky and how warm it is.
    Two {
        value: String,
        label: String,
        aside: Option<(&'static str, String)>,
    },
    Alone(String),
    /// The day, as a leaf of a calendar.
    Leaf {
        top: String,
        day: u8,
    },
    Hoop(Ring),
    Hoops(Vec<Ring>),
    /// The edge of the card is what fills.
    Edge {
        part: f32,
        tint: Rgb,
        value: String,
        label: String,
        glyph: &'static str,
    },
    /// With what is done with it in sight.
    Go {
        value: String,
        label: String,
        glyph: &'static str,
    },
    Sky {
        glyph: &'static str,
        degrees: String,
        says: String,
    },
    Hours(Vec<(String, &'static str, String)>),
    /// The card itself fills, from below.
    Level {
        part: f32,
        glyph: String,
        tint: Rgb,
    },
    Bar {
        part: f32,
        glyph: String,
        text: String,
        tint: Rgb,
    },
    Graph {
        name: String,
        text: String,
        points: Vec<f32>,
        tint: Rgb,
    },
    /// One thing, with its colour before it.
    Next {
        tint: Rgb,
        text: String,
        says: String,
        dim: bool,
    },
    Three(Vec<(Rgb, String, String)>),
    /// Each day by its letter and its number; which is today, and which has
    /// something.
    Week(Vec<(String, u8, bool, bool)>),
    /// A leaf that is written.
    Sheet(bool),
    /// A glyph in its own colour while it is on, what it is and how it is.
    Named {
        glyph: &'static str,
        tint: Rgb,
        on: bool,
        value: String,
        label: String,
    },
    /// Only the glyph of that.
    Icon {
        glyph: &'static str,
        tint: Rgb,
        on: bool,
    },
}

const CARAMEL: Rgb = [223, 170, 117];
/// So that one thing is told from the next.
const HUES: [Rgb; 4] = [CARAMEL, [232, 99, 155], [75, 155, 236], [63, 194, 122]];
const LATE: Rgb = [229, 72, 77];

pub(crate) fn hue(nth: usize, one: &Thing, now: &Now) -> Rgb {
    let minutes = i64::from(now.hour) * 60 + i64::from(now.minute);
    match one.at {
        Some(_) if one.event.is_some() => HUES[nth % HUES.len()],
        Some(at) if one.far < 0 || (one.far == 0 && at < minutes) => LATE,
        _ => HUES[nth % HUES.len()],
    }
}
/// What is to do, and not what is done.
fn to_do(on: &Sight) -> Vec<Thing> {
    let mut all = things(on.pins, &on.seen.agenda, &on.now);
    all.retain(|one| !one.done);
    all
}
fn hour_of(one: &Thing, on: &Sight) -> String {
    let clock = one.at.map(|at| format!("{}:{:02}", at / 60, at % 60));
    match (clock, one.far) {
        (Some(clock), 0) => clock,
        (Some(clock), far) if far > 0 => {
            format!("{} {clock}", on.words.get("remind.tomorrow"))
        }
        (Some(clock), _) => clock,
        (None, _) => String::new(),
    }
}

/// The week with this day in it, from the day it begins with.
fn week(on: &Sight, starts: u8) -> Vec<(String, u8, bool, bool)> {
    let now = &on.now;
    let today = days_of(now.year.into(), now.month.into(), now.day.into());
    let back = i64::from((now.weekday + 7 - starts) % 7);
    let rings = |day: i64| {
        let weekday = (day + 4).rem_euclid(7) as u64;
        let all = on.pins.iter();
        let all = all.flat_map(|pin| std::iter::once(pin).chain(&pin.children));
        let tasks = all.filter_map(|pin| pin.style.as_ref()?["tasks"].as_array());
        on.seen.agenda.iter().any(|one| one.day == day)
            || tasks.flatten().any(|task| {
                let bell = &task["remind"];
                let (year, month, of) = super::words::civil(day);
                let days = bell["days"].as_array().filter(|days| !days.is_empty());
                match days {
                    _ if bell["at"].as_str().unwrap_or("").is_empty() => false,
                    Some(days) => days.iter().any(|one| one.as_u64() == Some(weekday)),
                    None => bell["date"] == format!("{year:04}-{month:02}-{of:02}").as_str(),
                }
            })
    };
    let one = |nth: i64| {
        let day = today - back + nth;
        let name = on.words.weekday_name((day + 4).rem_euclid(7) as u8);
        let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
        let (_, _, of) = super::words::civil(day);
        (letter, of as u8, day == today, rings(day))
    };
    (0..7).map(one).collect()
}

/// What is drawn in this card at this width. None: its words are enough.
pub(crate) fn art(pin: &PinnedApp, card: &Card, on: &Sight) -> Option<Art> {
    let style = Style::of(pin);
    let widget = widget_of(pin);
    let form = form_of(pin, cards::cells(pin));
    let lines = || match &card.body {
        Body::Lines { value, label } => (value.clone(), label.clone()),
        _ => Default::default(),
    };
    let rings = || match &card.body {
        Body::Rings { rings, .. } => rings.clone(),
        _ => Vec::new(),
    };
    let minutes = u16::from(on.now.hour) * 60 + u16::from(on.now.minute);
    let named = |tint: Rgb| {
        let ring = rings().into_iter().next()?;
        let Body::Rings { name, .. } = &card.body else {
            return None;
        };
        let name = name.clone().unwrap_or_default();
        Some(match ring.part > 0.0 {
            true => Art::Two {
                value: format!("{}%", ring.text.trim_end_matches('%')),
                label: name,
                aside: Some(("", ring.glyph)),
            },
            false => Art::Named {
                glyph: card.glyph,
                tint,
                on: !card.dim,
                value: name,
                label: ring.text,
            },
        })
    };
    Some(match (widget, form) {
        ("clock" | "calendar", "date") => {
            let (value, label) = lines();
            Art::Two {
                value,
                label,
                aside: None,
            }
        }
        ("clock", "hands" | "night") => Art::Dial {
            minutes,
            night: form == "night",
        },
        ("clock", "time") => Art::Alone(lines().0),
        ("clock" | "calendar", "leaf") => {
            let name = on.words.weekday_name(on.now.weekday);
            let name = name.trim_end_matches('.');
            Art::Leaf {
                top: name.chars().take(3).flat_map(char::to_uppercase).collect(),
                day: on.now.day,
            }
        }
        ("clock", "sky") => {
            let (value, label) = lines();
            Art::Two {
                value,
                label,
                aside: air(on),
            }
        }
        ("clock", "next") => {
            let all = to_do(on);
            match all.first() {
                Some(one) => Art::Next {
                    tint: hue(0, one, &on.now),
                    text: one.text.clone(),
                    says: super::day::when(one, &on.now, on.words),
                    dim: false,
                },
                None => Art::Next {
                    tint: CARAMEL,
                    text: on.words.get("day.none").into(),
                    says: on.words.date(&on.now),
                    dim: true,
                },
            }
        }
        ("clock", "three") => {
            let all = to_do(on);
            let some = all.iter().take(3).enumerate();
            let some: Vec<_> = some
                .map(|(nth, one)| (hue(nth, one, &on.now), one.text.clone(), hour_of(one, on)))
                .collect();
            if some.is_empty() {
                return Some(Art::Next {
                    tint: CARAMEL,
                    text: on.words.get("day.none").into(),
                    says: on.words.date(&on.now),
                    dim: true,
                });
            }
            Art::Three(some)
        }
        ("clock" | "calendar", "week") => {
            let starts = style.number("weekStart").map(|day| day as u8);
            Art::Week(week(on, starts.unwrap_or(on.week_start) % 7))
        }
        ("focus", "go") => {
            let (value, label) = lines();
            let runs = card.buttons.first() == Some(&Push::Wait);
            Art::Go {
                value,
                label,
                glyph: if runs { "media:pause" } else { "media:play" },
            }
        }
        ("focus", _) => {
            let whole = style.number("minutes").filter(|m| *m != 0.0);
            let whole = whole.unwrap_or(25.0).clamp(1.0, 180.0) * 60.0;
            let left = cards::left(&style, on.now.ms) as f64;
            let part = (left / whole).clamp(0.0, 1.0) as f32;
            let runs = card.buttons.first() == Some(&Push::Wait);
            let tint = if card.alarm { LATE } else { CARAMEL };
            if form == "edge" {
                let (value, label) = lines();
                Art::Edge {
                    part,
                    tint,
                    value,
                    label,
                    glyph: if runs { "media:pause" } else { "media:play" },
                }
            } else {
                Art::Hoop(Ring {
                    part,
                    text: (left / 60.0).ceil().to_string(),
                    glyph: String::new(),
                    tint,
                    glyph_tint: None,
                })
            }
        }
        ("weather", _) => {
            let now = place(&style).and_then(|place| on.seen.weather.get(&place)?.as_ref().ok());
            let (value, label) = lines();
            let Some(now) = now else {
                return Some(Art::Sky {
                    glyph: "cloud-sun",
                    degrees: value,
                    says: label,
                });
            };
            let units = style.text("units");
            let glyph = sort(now.weather_code, now.is_day != Some(0)).0;
            let hours = now.hours.iter().map(|(at, code, warm, day)| {
                let at = at.get(11..13).and_then(|hour| hour.parse::<u8>().ok());
                let at = at.map_or(String::new(), |hour| on.words.hour(hour));
                let glyph = sort(*code, *day != Some(0)).0;
                (at, glyph, cards::degrees(*warm, units))
            });
            let hours: Vec<_> = hours.take(4).collect();
            match form {
                "hours" if hours.len() > 2 => Art::Hours(hours),
                "small" | "now" => Art::Sky {
                    glyph,
                    degrees: value,
                    says: String::new(),
                },
                _ => Art::Sky {
                    glyph,
                    degrees: value,
                    says: rain(now, on).unwrap_or(label),
                },
            }
        }
        ("system", "graph") => {
            let points = on.seen.past.clone();
            let load = on.seen.load.as_ref().map_or(0.0, |load| load.of("cpu"));
            Art::Graph {
                name: "CPU".into(),
                text: format!("{}%", load.round()),
                points,
                tint: cards::accent("cpu"),
            }
        }
        ("devices", "hoops") => {
            let all = rings();
            Art::Hoops(all)
        }
        ("battery" | "volume" | "devices", "name") => return named(card.tint),
        ("volume", "bar") => {
            let ring = rings().into_iter().next()?;
            Art::Bar {
                part: ring.part,
                glyph: if card.dim { "volume-x" } else { "volume" }.into(),
                text: ring.text,
                tint: ring.tint,
            }
        }
        ("volume" | "battery", "level") => {
            let ring = rings().into_iter().next()?;
            Art::Level {
                part: ring.part,
                glyph: match widget {
                    "volume" if card.dim => "volume-x".into(),
                    _ => ring.glyph,
                },
                tint: ring.tint,
            }
        }
        ("notes", "text") => {
            let Body::Note { line, empty, .. } = &card.body else {
                return None;
            };
            let rest = cards::second(&style);
            Art::Next {
                tint: card.tint,
                text: line.clone(),
                says: rest.unwrap_or_else(|| on.words.get("w.notes").into()),
                dim: *empty,
            }
        }
        ("notes", _) => Art::Sheet(matches!(&card.body, Body::Note { empty: true, .. })),
        ("clipboard", "sheet") => {
            let Body::Note {
                empty,
                picture: None,
                ..
            } = &card.body
            else {
                return None;
            };
            Art::Icon {
                glyph: "clipboard",
                tint: card.tint,
                on: !empty,
            }
        }
        ("clipboard", "text") => {
            let Body::Note {
                line,
                empty,
                picture: None,
                ..
            } = &card.body
            else {
                return None;
            };
            Art::Named {
                glyph: "clipboard",
                tint: card.tint,
                on: !empty,
                value: line.clone(),
                label: on.words.get("w.clipboard").into(),
            }
        }
        ("pulso" | "wifi" | "bluetooth" | "winsettings" | "lighting" | "meetings", _) => {
            let (value, label) = lines();
            let on = !card.dim;
            let (glyph, tint) = (card.glyph, card.tint);
            match form {
                "icon" => Art::Icon { glyph, tint, on },
                _ => Art::Named {
                    glyph,
                    tint,
                    on,
                    value: label,
                    label: value,
                },
            }
        }
        _ => return None,
    })
}

fn place(style: &Style) -> Option<String> {
    let at = [style.number("latitude")?, style.number("longitude")?];
    Some(format!("{},{}", at[0], at[1]))
}

/// The first weather that is known, for a clock that tells it.
fn air(on: &Sight) -> Option<(&'static str, String)> {
    let all = on.pins.iter();
    let mut all = all.flat_map(|pin| std::iter::once(pin).chain(&pin.children));
    let pin = all.find(|pin| pin.kind == "widget" && widget_of(pin) == "weather")?;
    let style = Style::of(pin);
    let now = on.seen.weather.get(&place(&style)?)?.as_ref().ok()?;
    let glyph = sort(now.weather_code, now.is_day != Some(0)).0;
    let warm = cards::degrees(now.temperature_2m, style.text("units"));
    Some((glyph, warm))
}

/// That it is going to rain, if it does not yet.
fn rain(now: &cards::Weather, on: &Sight) -> Option<String> {
    let wet = |code: Option<i32>| code.is_some_and(|code| code >= 51);
    if wet(now.weather_code) {
        return None;
    }
    let (at, code, ..) = now.hours.iter().find(|(_, code, ..)| wet(*code))?;
    let hour = at.get(11..13)?.parse::<u8>().ok()?;
    let snow = matches!(code, Some(71..=77 | 85 | 86));
    let key = if snow { "form.snowAt" } else { "form.rainAt" };
    Some(on.words.with(key, "time", &on.words.hour(hour)))
}

/// Put a widget in this shape: what its style keeps of it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn wear(pin: &mut PinnedApp, form: &Form) {
    let mut style = pin.style.take().unwrap_or(Value::Null);
    if !style.is_object() {
        style = serde_json::json!({});
    }
    style["form"] = form.key.into();
    if let Some(all) = style.as_object_mut() {
        match form.span {
            0 => drop(all.remove("span")),
            span => drop(all.insert("span".into(), span.into())),
        }
    }
    pin.style = Some(style);
}

#[cfg(test)]
mod tests {
    use super::super::cards::{card, cells, Readings};
    use super::super::words::{tests::NOW, words};
    use super::*;
    use serde_json::json;

    const ALL: [&str; 22] = [
        "pulso",
        "clock",
        "calendar",
        "focus",
        "weather",
        "media",
        "system",
        "devices",
        "volume",
        "battery",
        "notes",
        "clipboard",
        "wifi",
        "bluetooth",
        "winsettings",
        "lighting",
        "ai",
        "updates",
        "mail",
        "messages",
        "meetings",
        "assistant",
    ];
    fn pin(widget: &str, style: Value) -> PinnedApp {
        PinnedApp {
            id: "w".into(),
            kind: "widget".into(),
            widget: Some(widget.into()),
            style: Some(style),
            ..Default::default()
        }
    }
    fn seen() -> Readings {
        let of = |code: i32, at: &str| json!([format!("2026-12-23T{at}:00"), code, 12.0, 1]);
        let now = json!({ "temperature_2m": 13.0, "weather_code": 2, "is_day": 1,
            "hours": [of(2, "17"), of(61, "18"), of(3, "19"), of(3, "20")] });
        Readings {
            weather: [(
                "40,-3".to_string(),
                Ok(serde_json::from_value(now).unwrap()),
            )]
            .into(),
            volume: Some((40.0, false)),
            battery: Some(Some((80.0, false))),
            past: vec![0.1, 0.5, 0.3],
            ..Default::default()
        }
    }
    fn seen_as(pin: &PinnedApp, pins: &[PinnedApp], lang: &str) -> Option<Art> {
        let seen = seen();
        let on = Sight {
            now: NOW,
            words: words(lang),
            seen: &seen,
            turn: 0,
            ignored: &[],
            player: None,
            pins,
            week_start: 1,
        };
        card(pin, &on).art
    }

    #[test]
    fn on_a_dock_that_stands_up_nothing_is_wider_than_an_icon() {
        for widget in ALL {
            for form in forms(widget) {
                let style =
                    json!({ "form": form.key, "span": form.span, "latitude": 40, "longitude": -3 });
                let one = narrow(&pin(widget, style));
                if widget != "system" {
                    assert_eq!(cells(&one), 1, "{widget} {}", form.key);
                }
                let worn = form_of(&one, 1);
                let worn = forms(widget).iter().find(|form| form.key == worn).unwrap();
                assert!((worn.from..=worn.to).contains(&1), "{widget} {}", form.key);
                let art = seen_as(&one, std::slice::from_ref(&one), "es");
                let wide = matches!(
                    art,
                    Some(
                        Art::Two { .. }
                            | Art::Named { .. }
                            | Art::Next { .. }
                            | Art::Three(_)
                            | Art::Week(_)
                            | Art::Hours(_)
                            | Art::Bar { .. }
                            | Art::Graph { .. }
                            | Art::Edge { .. }
                            | Art::Go { .. }
                    )
                );
                assert!(!wide, "{widget} {}: {art:?}", form.key);
            }
        }
        // What was chosen for one place stays, and the hour is still read.
        let hands = narrow(&pin("clock", json!({ "form": "hands" })));
        assert_eq!(form_of(&hands, 1), "hands");
        assert_eq!(form_of(&narrow(&pin("clock", json!({}))), 1), "time");
    }

    #[test]
    fn each_widget_has_a_shape_for_each_width_and_one_name_for_each() {
        for widget in ALL {
            let all = forms(widget);
            assert!(all.len() > 1, "{widget}");
            for form in all {
                assert!(form.span == 0 || (form.from..=form.to).contains(&form.span));
                for lang in ["en", "es", "pt", "fr", "de"] {
                    assert!(!words(lang).get(form.word).is_empty());
                }
                let mut one = pin(widget, json!({ "latitude": 40, "longitude": -3 }));
                wear(&mut one, form);
                assert_eq!(form_of(&one, cells(&one)), form.key, "{widget}");
            }
            for span in 1..=3 {
                assert!(!form_of(&pin(widget, json!({})), span).is_empty());
            }
        }
    }

    #[test]
    fn pulled_out_of_its_widths_it_is_another_that_is_read_there() {
        let hands = pin("clock", json!({ "form": "hands", "span": 1 }));
        assert!(matches!(
            seen_as(&hands, &[], "en"),
            Some(Art::Dial { night: false, .. })
        ));
        let pulled = pin("clock", json!({ "form": "hands", "span": 2 }));
        assert!(matches!(seen_as(&pulled, &[], "en"), Some(Art::Two { .. })));
    }

    #[test]
    fn the_sky_says_when_it_will_rain_and_the_clock_what_is_next() {
        let place = |form: &str, span: u8| json!({ "latitude": 40, "longitude": -3, "city": "Madrid", "form": form, "span": span });
        let more = seen_as(&pin("weather", place("more", 3)), &[], "en");
        let Some(Art::Sky {
            glyph,
            degrees,
            says,
        }) = more
        else {
            panic!("{more:?}");
        };
        assert_eq!(
            (glyph, degrees.as_str(), says.as_str()),
            ("cloud-sun", "13°", "Rain at 6 PM")
        );
        let hours = seen_as(&pin("weather", place("hours", 3)), &[], "es");
        assert!(matches!(hours, Some(Art::Hours(all)) if all.len() == 4));

        let bell = |at: &str| json!({ "at": at, "date": "2026-12-23", "days": [] });
        let pins = [
            pin(
                "focus",
                json!({ "tasks": [
                { "id": "1", "text": "Call Ana", "remind": bell("17:00") },
                { "id": "2", "text": "Buy bread" }
            ] }),
            ),
            pin("weather", place("now", 2)),
        ];
        let next = seen_as(
            &pin("clock", json!({ "form": "next", "span": 3 })),
            &pins,
            "en",
        );
        assert!(matches!(&next, Some(Art::Next { text, dim: false, .. }) if text == "Call Ana"));
        let three = seen_as(
            &pin("clock", json!({ "form": "three", "span": 3 })),
            &pins,
            "en",
        );
        assert!(matches!(&three, Some(Art::Three(all)) if all.len() == 2 && all[0].2 == "17:00"));
        let none = seen_as(
            &pin("clock", json!({ "form": "three", "span": 3 })),
            &[],
            "en",
        );
        assert!(matches!(none, Some(Art::Next { dim: true, .. })));
        let sky = seen_as(
            &pin("clock", json!({ "form": "sky", "span": 3 })),
            &pins,
            "en",
        );
        assert!(matches!(&sky, Some(Art::Two { aside: Some((_, warm)), .. }) if warm == "13°"));
        // It is Wednesday the 23rd: the week begins on Monday the 21st.
        let week = seen_as(
            &pin("clock", json!({ "form": "week", "span": 3 })),
            &pins,
            "en",
        );
        let Some(Art::Week(days)) = week else {
            panic!("{week:?}");
        };
        assert_eq!(
            (days[0].1, days[2].2, days[2].3, days[3].3),
            (21, true, true, false)
        );
    }

    #[test]
    fn a_timer_fills_its_edge_and_a_widget_of_before_is_as_it_was_wide() {
        let half = json!({ "form": "edge", "span": 2, "minutes": 20, "remaining": 600 });
        let edge = seen_as(&pin("focus", half), &[], "en");
        assert!(matches!(edge, Some(Art::Edge { part, .. }) if (part - 0.5).abs() < 0.01));
        assert!(matches!(
            seen_as(&pin("focus", json!({})), &[], "en"),
            Some(Art::Go { .. })
        ));
        assert!(matches!(
            seen_as(&pin("volume", json!({})), &[], "en"),
            Some(Art::Level { .. })
        ));
        assert_eq!(cells(&pin("clock", json!({}))), 2);
        assert_eq!(cells(&pin("system", json!({ "form": "graph" }))), 2);
    }
}
