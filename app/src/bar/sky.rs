//! The panel of the weather: now, the next hours, the next days, and the city.
use super::cards::{Style, Weather};
use super::gauge::{button, label, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::{days_of, Words};
use serde::Deserialize;

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Moment {
    time: String,
    temperature: Option<f64>,
    code: Option<i64>,
    precipitation: Option<f64>,
    is_day: Option<i64>,
}
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Day {
    date: String,
    code: Option<i64>,
    max: Option<f64>,
    min: Option<f64>,
    precipitation: Option<f64>,
}
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Forecast {
    now: Moment,
    today: Option<Day>,
    hours: Vec<Moment>,
    days: Vec<Day>,
}
impl Forecast {
    /// Now and today, from the card on the dock.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn early(card: &Weather) -> Self {
        Self {
            now: Moment {
                temperature: card.temperature_2m.map(f64::from),
                code: card.weather_code.map(i64::from),
                is_day: card.is_day.map(i64::from),
                ..Default::default()
            },
            today: Some(Day {
                max: card.temperature_max.map(f64::from),
                min: card.temperature_min.map(f64::from),
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    /// And back: what the card says of a whole forecast.
    pub(crate) fn card(&self) -> Option<Weather> {
        let today = self.today.as_ref();
        Some(Weather {
            temperature_2m: Some(self.now.temperature? as f32),
            temperature_max: today.and_then(|day| day.max).map(|max| max as f32),
            temperature_min: today.and_then(|day| day.min).map(|min| min as f32),
            weather_code: self.now.code.map(|code| code as i32),
            is_day: self.now.is_day.map(|day| day as i32),
            hours: self
                .hours
                .iter()
                .map(|one| {
                    (
                        one.time.clone(),
                        one.code.map(|code| code as i32),
                        one.temperature.map(|warm| warm as f32),
                        one.is_day.map(|day| day as i32),
                    )
                })
                .collect(),
        })
    }
}
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct City {
    pub name: String,
    admin1: String,
    country: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Air {
    /// The place to write another city, there or away.
    Change,
    /// Look for the city that was written.
    Find,
    City(usize),
    Units(&'static str),
    Again,
}

#[derive(Default)]
pub(crate) struct Sky {
    /// Of which place, and what was answered.
    pub place: String,
    pub forecast: Option<Result<Forecast, ()>>,
    /// What its card already knew, until the answer comes.
    pub early: Option<Forecast>,
    pub changing: bool,
    pub looking: bool,
    pub cities: Option<Result<Vec<City>, ()>>,
}

/// WMO's codes, as Open-Meteo tells them, in the few kinds that are drawn.
fn kind(code: Option<i64>, day: bool) -> (&'static str, &'static str) {
    match code.unwrap_or(3) {
        0 if !day => ("moon", "weather.clear"),
        0 => ("sun", "weather.clear"),
        1 | 2 => ("cloud-sun", "weather.partly"),
        45 | 48 => ("cloud-fog", "weather.fog"),
        51..=57 => ("cloud-drizzle", "weather.drizzle"),
        61..=67 | 80..=82 => ("cloud-rain", "weather.rain"),
        71..=77 | 85 | 86 => ("cloud-snow", "weather.snow"),
        95..=99 => ("cloud-lightning", "weather.storm"),
        _ => ("cloud", "weather.cloudy"),
    }
}

/// The same, for a card.
pub(crate) fn sort(code: Option<i32>, day: bool) -> (&'static str, &'static str) {
    match code {
        Some(1 | 2) if !day => ("cloud-moon", "weather.partly"),
        code => kind(code.map(i64::from), day),
    }
}

fn degrees(celsius: Option<f64>, units: &str) -> String {
    match celsius {
        Some(value) if units == "fahrenheit" => format!("{:.0}°", value * 9.0 / 5.0 + 32.0),
        // Never "-0".
        Some(value) => format!("{:.0}°", value.round() + 0.0),
        None => "—".into(),
    }
}
/// Under a fifth it says little.
fn rain(chance: Option<f64>) -> String {
    let chance = chance.filter(|chance| *chance >= 20.0);
    chance.map_or(String::new(), |chance| format!("{chance:.0}%"))
}

/// "2026-10-10T18:00" → "18" as this language says an hour. It is the clock of
/// the city: nothing is moved to another zone.
fn hour(time: &str, words: &Words) -> String {
    let hour = time.get(11..13).and_then(|hour| hour.parse::<u8>().ok());
    hour.map_or(String::new(), |hour| words.hour(hour))
}
fn weekday(date: &str, words: &Words) -> String {
    let part = |range: std::ops::Range<usize>| date.get(range)?.parse::<i64>().ok();
    let day = || Some(days_of(part(0..4)?, part(5..7)?, part(8..10)?));
    let Some(day) = day() else {
        return String::new();
    };
    // The first of 1970 was a Thursday.
    words.weekday_name((day + 4).rem_euclid(7) as u8).into()
}

impl Sky {
    /// Whether there is a line to write in.
    pub(crate) fn writes(&self, style: &Style) -> bool {
        self.changing || !style.has_place()
    }

    /// `top` is where the field goes, when there is one.
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        style: &Style,
        words: &Words,
    ) -> f32 {
        let placed = style.has_place();
        if !placed {
            let art = [PAD + INNER / 2.0 - 20.0, y + 6.0, 40.0, 40.0];
            cells.push(Cell::new(art, Look::Mark("cloud-sun", Kind::Quiet), ""));
            let title = [PAD, y + 52.0, INNER, 24.0];
            let look = said(14.0, true, false, true);
            cells.push(Cell::new(title, look, words.get("focus.noCity")));
            let hint = [PAD, y + 76.0, INNER, 36.0];
            let look = said(12.0, false, true, true);
            cells.push(Cell::new(hint, look, words.get("weather.emptyHint")));
            y += 122.0;
        } else {
            y = self.forecast(cells, y, style, words);
        }
        if self.writes(style) {
            let field = [PAD, y, INNER - 42.0, 34.0];
            cells.push(Cell::new(
                field,
                Look::Field,
                words.get("weather.searchCity"),
            ));
            let go = [PAD + INNER - 34.0, y, 34.0, 34.0];
            let find = Cell::new(go, Look::Icon("search"), words.get("focus.search"));
            cells.push(find.does(Act::Sky(Air::Find)));
            y += 42.0;
            y = self.cities(cells, y, style, words);
        } else {
            let look = Look::Button {
                glyph: "search",
                kind: Kind::Quiet,
            };
            let place = [PAD, y, INNER, 32.0];
            let change = Cell::new(place, look, words.get("widgetFlow.changeCity"));
            cells.push(change.does(Act::Sky(Air::Change)));
            y += 38.0;
        }
        cells.push(Cell::new([PAD, y, INNER, 1.0], Look::Line, ""));
        y += 10.0;
        for (at, (unit, says)) in [("celsius", "°C"), ("fahrenheit", "°F")]
            .into_iter()
            .enumerate()
        {
            let on = (style.text("units") == "fahrenheit") == (unit == "fahrenheit");
            let place = [PAD + at as f32 * 44.0, y, 40.0, 28.0];
            let kind = if on { Kind::Primary } else { Kind::Plain };
            let cell = button(place, "", kind, says).chosen(on);
            cells.push(cell.does(Act::Sky(Air::Units(unit))));
        }
        let privacy = [PAD + 98.0, y - 4.0, INNER - 98.0, 36.0];
        let look = said(11.0, false, true, false);
        cells.push(Cell::new(privacy, look, words.get("weather.privacy")));
        y + 38.0
    }

    fn cities(&self, cells: &mut Vec<Cell>, mut y: f32, style: &Style, words: &Words) -> f32 {
        let all = match &self.cities {
            _ if self.looking => return nothing(cells, y, "…"),
            None => return y,
            Some(Err(())) => return nothing(cells, y, words.get("focus.weatherError")),
            Some(Ok(all)) if all.is_empty() => {
                return nothing(cells, y, words.get("weather.noResults"));
            }
            Some(Ok(all)) => all,
        };
        for (at, city) in all.iter().enumerate() {
            let place = [&city.admin1, &city.country].map(String::as_str);
            let place: Vec<&str> = place.into_iter().filter(|part| !part.is_empty()).collect();
            let look = Look::Two;
            let cell = Cell::new([PAD - 4.0, y, INNER + 8.0, 44.0], look, &*city.name);
            let here = style.is_place(city.latitude, city.longitude);
            let cell = cell.says(place.join(", ")).chosen(here);
            cells.push(cell.does(Act::Sky(Air::City(at))));
            y += 46.0;
        }
        y + 4.0
    }

    fn forecast(&self, cells: &mut Vec<Cell>, mut y: f32, style: &Style, words: &Words) -> f32 {
        let known = match &self.forecast {
            None => match &self.early {
                Some(early) => early,
                None => return nothing(cells, y, words.get("overhaul.loading")),
            },
            Some(Err(())) => {
                y = nothing(cells, y, words.get("focus.weatherError"));
                let place = [PAD + INNER / 2.0 - 60.0, y, 120.0, 32.0];
                let again = button(place, "", Kind::Plain, words.get("focus.retry"));
                cells.push(again.does(Act::Sky(Air::Again)));
                return y + 42.0;
            }
            Some(Ok(known)) => known,
        };
        let units = style.text("units");
        let is_day = known.now.is_day != Some(0);
        let (_, says) = kind(known.now.code, is_day);
        let sky = |code: Option<i64>, day: bool| sort(code.map(|code| code as i32), day).0;
        let art = [PAD - 2.0, y, 56.0, 56.0];
        let look = Look::Sky(sky(known.now.code, is_day));
        cells.push(Cell::new(art, look, words.get(says)));
        let now = [PAD + 56.0, y, 92.0, 56.0];
        let look = said(34.0, true, false, false);
        cells.push(Cell::new(now, look, degrees(known.now.temperature, units)));
        let from = PAD + 146.0;
        let room = INNER - 146.0;
        let city = match style.text("city") {
            "" => words.get("w.weather"),
            city => city,
        };
        let look = said(13.5, true, false, false);
        cells.push(Cell::new([from, y + 2.0, room, 18.0], look, city));
        let look = said(12.0, false, true, false);
        cells.push(Cell::new(
            [from, y + 20.0, room, 16.0],
            look.clone(),
            words.get(says),
        ));
        if let Some(today) = &known.today {
            let range = format!(
                "↑ {} · ↓ {}",
                degrees(today.max, units),
                degrees(today.min, units)
            );
            let cell = Cell::new([from, y + 37.0, room, 16.0], look, range);
            cells.push(cell);
        }
        y += 66.0;
        if self.forecast.is_none() {
            return nothing(cells, y, words.get("overhaul.loading"));
        }
        if !known.hours.is_empty() {
            y = label(cells, y, words.get("weather.nextHours"));
            let wide = INNER / known.hours.len() as f32;
            for (at, one) in known.hours.iter().enumerate() {
                let x = PAD + at as f32 * wide;
                let quiet = said(11.0, false, true, true);
                cells.push(Cell::new([x, y, wide, 16.0], quiet, hour(&one.time, words)));
                let day = one.is_day != Some(0);
                let art = [x + wide / 2.0 - 13.0, y + 17.0, 26.0, 26.0];
                let look = Look::Sky(sky(one.code, day));
                cells.push(Cell::new(art, look, words.get(kind(one.code, day).1)));
                let value = said(12.5, true, false, true);
                let text = degrees(one.temperature, units);
                cells.push(Cell::new([x, y + 44.0, wide, 18.0], value, text));
                let wet = said(10.5, false, true, true);
                cells.push(Cell::new(
                    [x, y + 61.0, wide, 14.0],
                    wet,
                    rain(one.precipitation),
                ));
            }
            y += 84.0;
        }
        if !known.days.is_empty() {
            y = label(cells, y, words.get("weather.nextDays"));
            // Today too: the days are told by how they are against each other.
            let today = known.today.iter().filter(|day| day.max.is_some());
            let all: Vec<&Day> = today.chain(&known.days).collect();
            let ends = |of: fn(&Day) -> Option<f64>, pick: fn(f64, f64) -> f64| {
                all.iter().filter_map(|day| of(day)).reduce(pick)
            };
            let low = ends(|day| day.min, f64::min).unwrap_or(0.0);
            let high = ends(|day| day.max, f64::max).unwrap_or(1.0);
            let part = |warm: Option<f64>| {
                let all = (high - low).max(1.0);
                ((warm.unwrap_or(low) - low) / all).clamp(0.0, 1.0) as f32
            };
            let many = all.len() - known.days.len();
            for (nth, one) in all.iter().enumerate() {
                let name = match nth < many {
                    true => words.get("day.today").to_string(),
                    false => weekday(&one.date, words),
                };
                let look = said(13.0, nth < many, false, false);
                cells.push(Cell::new([PAD, y, 58.0, 30.0], look, name));
                let art = [PAD + 60.0, y + 2.0, 26.0, 26.0];
                let look = Look::Sky(sky(one.code, true));
                cells.push(Cell::new(art, look, words.get(kind(one.code, true).1)));
                let wet = said(10.5, false, true, true);
                let place = [PAD + 88.0, y, 34.0, 30.0];
                cells.push(Cell::new(place, wet, rain(one.precipitation)));
                let from = PAD + 124.0;
                let cold = said(12.5, false, true, true);
                let place = [from, y, 32.0, 30.0];
                cells.push(Cell::new(place, cold, degrees(one.min, units)));
                let bar = [from + 36.0, y + 12.5, INNER - 124.0 - 72.0, 5.0];
                let look = Look::Range([part(one.min), part(one.max)]);
                cells.push(Cell::new(bar, look, ""));
                let warm = said(12.5, true, false, true);
                let place = [PAD + INNER - 32.0, y, 32.0, 30.0];
                cells.push(Cell::new(place, warm, degrees(one.max, units)));
                y += 30.0;
            }
            y += 8.0;
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;
    use crate::config::PinnedApp;
    use serde_json::{json, Value};

    fn drawn(sky: &Sky, style: Value) -> Vec<Cell> {
        let pin = PinnedApp {
            style: Some(style),
            ..Default::default()
        };
        let mut cells = Vec::new();
        sky.cells(&mut cells, 0.0, &Style::of(&pin), words("en"));
        cells
    }
    fn has(cells: &[Cell], text: &str) -> bool {
        cells.iter().any(|cell| cell.name == text)
    }

    #[test]
    fn the_card_and_its_panel_say_the_same() {
        let forecast: Forecast = serde_json::from_value(json!({
            "now": { "temperature": 21.5, "code": 3 }, "today": { "max": 25.0, "min": -0.5 },
        }))
        .unwrap();
        let card = forecast.card().unwrap();
        assert_eq!(Forecast::early(&card), forecast);
        assert_eq!(Forecast::default().card(), None, "nothing is known");
    }

    #[test]
    fn the_forecast_is_told_in_the_units_that_were_chosen() {
        let forecast: Forecast = serde_json::from_value(json!({
            "now": { "temperature": 21.4, "code": 0, "isDay": 0 },
            "today": { "max": 25.0, "min": -0.3 },
            "hours": [{ "time": "2026-12-24T18:00", "temperature": 20.0, "code": 61, "precipitation": 55, "isDay": 1 }],
            "days": [{ "date": "2026-12-25", "code": 95, "max": 30.0, "min": 10.0, "precipitation": 5 }]
        }))
        .unwrap();
        let sky = Sky {
            forecast: Some(Ok(forecast)),
            ..Default::default()
        };
        let place = json!({ "latitude": 40.4, "longitude": -3.7, "city": "Madrid" });
        let cells = drawn(&sky, place.clone());
        for text in ["21°", "Madrid", "↑ 25° · ↓ 0°", "55%", "Fri", "10°", "30°"] {
            assert!(has(&cells, text), "{text}");
        }
        assert!(!has(&cells, "5%"), "little rain is not worth telling");
        let moon = Look::Sky("moon");
        assert!(
            cells.iter().any(|cell| cell.look == moon),
            "it is night there"
        );
        assert!(!cells.iter().any(|cell| cell.look == Look::Field));
        let mut warm = place;
        warm["units"] = "fahrenheit".into();
        assert!(has(&drawn(&sky, warm), "71°"));
    }

    #[test]
    fn without_a_city_it_asks_for_one_and_offers_what_it_finds() {
        let city = City {
            name: "León".into(),
            admin1: "Castilla y León".into(),
            country: "España".into(),
            latitude: 42.6,
            longitude: -5.6,
        };
        let mut sky = Sky::default();
        assert!(drawn(&sky, json!({}))
            .iter()
            .any(|cell| cell.look == Look::Field));
        sky.cities = Some(Ok(vec![city]));
        let cells = drawn(&sky, json!({ "latitude": 42.6, "longitude": -5.6 }));
        assert!(!has(&cells, "León"), "only while the city is being changed");
        sky.changing = true;
        let cells = drawn(&sky, json!({ "latitude": 42.6, "longitude": -5.6 }));
        let found = cells.iter().find(|cell| cell.name == "León").unwrap();
        assert_eq!(found.detail, "Castilla y León, España");
        assert_eq!(found.on, Some(true));
    }

    #[test]
    fn what_the_card_knew_is_seen_until_the_answer_comes() {
        let card = serde_json::from_value(
            json!({ "temperature_2m": 12.0, "temperature_max": 13.0, "weather_code": 0 }),
        );
        let sky = Sky {
            early: Some(Forecast::early(&card.unwrap())),
            ..Default::default()
        };
        let place = json!({ "latitude": 40.4, "longitude": -3.7, "city": "Madrid" });
        let cells = drawn(&sky, place);
        for says in ["12°", "Madrid", "Loading…"] {
            assert!(cells.iter().any(|cell| cell.name == says), "{says}");
        }
    }
}
