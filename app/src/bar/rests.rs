//! What the notch says while nothing happens, for who wants something there:
//! what comes next, the weather, or a line of their own.
use super::cards::{self, Readings, Style};
use super::day;
use super::words::{Now, Words};
use crate::config::PinnedApp;
use serde_json::{Map, Value};

/// The most letters of a line of one's own: it is a notch, and not a page.
pub(crate) const LETTERS: usize = 40;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Rest {
    pub glyph: &'static str,
    pub name: String,
    pub value: String,
    /// What its card says under it.
    pub more: String,
}

pub(crate) fn rest(
    live: &Map<String, Value>,
    pins: &[PinnedApp],
    seen: &Readings,
    now: &Now,
    words: &Words,
) -> Option<Rest> {
    let text = |key: &str| live.get(key).and_then(Value::as_str).unwrap_or("").trim();
    match text("rest") {
        "text" => own(text("restText")),
        "next" => next(pins, seen, now, words),
        "weather" => weather(pins, seen, words),
        _ => None,
    }
}

pub(crate) fn own(text: &str) -> Option<Rest> {
    let name: String = text.trim().chars().take(LETTERS).collect();
    (!name.is_empty()).then_some(Rest {
        glyph: "note",
        name,
        value: String::new(),
        more: String::new(),
    })
}

/// The first thing of today that has an hour, and has not come.
fn next(pins: &[PinnedApp], seen: &Readings, now: &Now, words: &Words) -> Option<Rest> {
    let minute = i64::from(now.hour) * 60 + i64::from(now.minute);
    let all = day::things(pins, &seen.agenda, now);
    let comes =
        |one: &&day::Thing| !one.done && one.far == 0 && one.at.is_some_and(|at| at >= minute);
    let one = all.iter().find(comes)?;
    let at = one.at?;
    Some(Rest {
        glyph: if one.event.is_some() {
            "calendar"
        } else {
            "bell"
        },
        name: one.text.chars().take(LETTERS).collect(),
        value: format!("{}:{:02}", at / 60, at % 60),
        more: day::when(one, now, words),
    })
}

/// The one of the first widget of the weather, that is asked for already.
fn weather(pins: &[PinnedApp], seen: &Readings, words: &Words) -> Option<Rest> {
    pins.iter().find_map(|pin| {
        let Some((place, ..)) = cards::weather_place(pin) else {
            return weather(&pin.children, seen, words);
        };
        let now = seen.weather.get(&place)?.as_ref().ok()?;
        let style = Style::of(pin);
        let (glyph, says) = super::sky::sort(now.weather_code, now.is_day != Some(0));
        let more = [style.text("city"), words.get(says)];
        let more: Vec<_> = more.into_iter().filter(|part| !part.is_empty()).collect();
        Some(Rest {
            glyph,
            name: cards::degrees(now.temperature_2m, style.text("units")),
            value: String::new(),
            more: more.join(" · "),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;
    use serde_json::json;

    fn says(live: &Value, pins: &Value, seen: &Readings) -> Option<Rest> {
        let pins: Vec<PinnedApp> = serde_json::from_value(pins.clone()).unwrap();
        rest(live.as_object().unwrap(), &pins, seen, &NOW, words("en"))
    }

    #[test]
    fn nothing_is_there_until_somebody_wants_it() {
        let (seen, none) = (Readings::default(), json!([]));
        let empty = json!({ "rest": "text", "restText": " " });
        for live in [json!({}), json!({ "rest": "none" }), empty] {
            assert_eq!(says(&live, &none, &seen), None);
        }
        let long = json!({ "rest": "text", "restText": "x".repeat(90) });
        assert_eq!(says(&long, &none, &seen).unwrap().name.len(), LETTERS);
    }

    #[test]
    fn what_comes_next_is_of_today_has_an_hour_and_is_not_done() {
        let task = |text: &str, at: &str, done: bool| {
            let remind = json!({ "at": at, "date": NOW.date() });
            json!({ "id": text, "text": text, "done": done, "remind": remind })
        };
        let gone = format!("{:02}:00", NOW.hour.saturating_sub(1));
        let tasks = [
            task("Gone", &gone, false),
            task("Done", "23:58", true),
            task("Call Ana", "23:59", false),
        ];
        let style = json!({ "tasks": tasks });
        let pins = json!([{ "id": "f", "kind": "widget", "widget": "focus", "style": style }]);
        let rest = says(&json!({ "rest": "next" }), &pins, &Readings::default()).unwrap();
        let told = (rest.name.as_str(), rest.value.as_str());
        assert_eq!(told, ("Call Ana", "23:59"));
    }

    #[test]
    fn the_weather_is_the_one_of_the_widget_also_in_a_group() {
        let style = json!({ "latitude": 1.5, "longitude": 2.5, "city": "Lisbon" });
        let own = json!({ "id": "w", "kind": "widget", "widget": "weather", "style": style });
        let pins = json!([{ "id": "g", "kind": "group", "children": [own] }]);
        let (live, mut seen) = (json!({ "rest": "weather" }), Readings::default());
        assert_eq!(says(&live, &pins, &seen), None);
        let now = cards::Weather {
            temperature_2m: Some(19.2),
            weather_code: Some(0),
            is_day: Some(1),
            ..Default::default()
        };
        seen.weather.insert("1.5,2.5".into(), Ok(now));
        let rest = says(&live, &pins, &seen).unwrap();
        assert_eq!(rest.name, "19°");
        assert!(rest.more.starts_with("Lisbon · "), "{}", rest.more);
    }
}
