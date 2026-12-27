//! The gallery over the dock: each widget in all its shapes, as it would be on
//! the dock, by subject. What is pressed is put on at once.
use super::cards::{self, card, Sight};
use super::forms::{chosen, forms, Form};
use super::sheet::{Act, Cell, Look, Sheet};
use super::words::Words;
use crate::colour::{parse, Rgb};
use crate::config::PinnedApp;

/// A subject: how it is known, its name, its glyph, its colour and the widgets
/// in it.
type Theme = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);
const THEMES: [Theme; 9] = [
    ("clock", "w.clock", "clock", "#c8763a", &["clock"]),
    ("day", "day.title", "check", "#b0563f", &["clock"]),
    ("focus", "w.focus", "timer", "#a97a08", &["focus"]),
    ("weather", "w.weather", "cloud-sun", "#2f8fb5", &["weather"]),
    ("media", "w.media", "music", "#c2487f", &["media", "volume"]),
    (
        "system",
        "w.system",
        "cpu",
        "#2f74d0",
        &["system", "battery"],
    ),
    (
        "devices",
        "w.devices",
        "headphones",
        "#3a8a4d",
        &["devices", "wifi", "bluetooth"],
    ),
    (
        "notes",
        "w.notes",
        "note",
        "#8a6d1c",
        &["notes", "clipboard"],
    ),
    (
        "others",
        "gallery.others",
        "grid",
        "#66707d",
        &[
            "messages",
            "mail",
            "meetings",
            "ai",
            "updates",
            "collector",
            "lighting",
            "winsettings",
            "assistant",
        ],
    ),
];
/// The shapes of the clock that tell the day, which are a subject of their own.
const DAY: [&str; 3] = ["next", "three", "week"];

const SIDE: f32 = 172.0;
const WIDE: f32 = 748.0;
const PAD: f32 = 14.0;
/// How high a widget is here, and what is under it.
const TALL: f32 = 48.0;
const GAP: f32 = 8.0;

/// What is being looked at.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Gallery {
    pub theme: &'static str,
    /// The widget of the dock that is changed; None: the first of its kind.
    pub pin: Option<String>,
    /// What is pressed is one more, and changes none.
    pub adds: bool,
    pub query: String,
}
impl Default for Gallery {
    fn default() -> Self {
        Self {
            theme: "clock",
            pin: None,
            adds: false,
            query: String::new(),
        }
    }
}

/// The subject a widget is in, with the shape it has.
pub(crate) fn theme_of(pin: &PinnedApp) -> &'static str {
    let widget = cards::widget_of(pin);
    let form = chosen(pin).map_or("", |form| form.key);
    if widget == "clock" && DAY.contains(&form) {
        return "day";
    }
    let mut all = THEMES.into_iter().rev();
    all.find(|(id, .., own)| *id != "day" && own.contains(&widget))
        .map_or("clock", |(id, ..)| id)
}
pub(crate) fn theme(id: &str) -> Option<&'static str> {
    THEMES.iter().map(|(own, ..)| *own).find(|own| *own == id)
}

pub(crate) fn plain(text: &str) -> String {
    super::prefs::plain(text)
}

/// What is seen: each widget with its shapes.
fn shown(gallery: &Gallery, words: &Words) -> Vec<(&'static str, &'static Form)> {
    let query = plain(gallery.query.trim());
    let mut all: Vec<(&'static str, &'static Form)> = Vec::new();
    for (id, name, _, _, widgets) in THEMES {
        for widget in widgets {
            for form in forms(widget) {
                let own = DAY.contains(&form.key) && *widget == "clock";
                let there = own == (id == "day") || *widget != "clock";
                let names = [words.get(name), words.widget(widget), words.get(form.word)];
                let fits = match query.is_empty() {
                    true => id == gallery.theme,
                    false => names.iter().any(|name| plain(name).contains(&query)),
                };
                if there && fits && !all.contains(&(widget, form)) {
                    all.push((widget, form));
                }
            }
        }
    }
    all
}

/// The widget of the dock that a press would change.
pub(crate) fn target<'a>(
    gallery: &Gallery,
    pins: &'a [PinnedApp],
    widget: &str,
) -> Option<&'a PinnedApp> {
    let all = pins.iter();
    let all = all.flat_map(|pin| std::iter::once(pin).chain(&pin.children));
    let mut all = all.filter(|pin| pin.kind == "widget" && cards::widget_of(pin) == widget);
    let own = gallery.pin.as_deref();
    let first = all.clone().next();
    all.find(|pin| Some(pin.id.as_str()) == own).or(first)
}

/// What the previews are made of: what there is, or what there could be.
pub(crate) struct Shelf<'a> {
    pub sight: Sight<'a>,
    pub pins: &'a [PinnedApp],
    pub tallest: f32,
    pub measure: &'a dyn Fn(&str, f32, i32) -> f32,
}

fn sample(widget: &'static str, form: &Form, mine: Option<&PinnedApp>) -> PinnedApp {
    let mut pin = mine.cloned().unwrap_or_else(|| PinnedApp {
        kind: "widget".into(),
        widget: Some(widget.into()),
        ..Default::default()
    });
    pin.children.clear();
    super::forms::wear(&mut pin, form);
    if widget == "weather" {
        // With no city yet, one is shown.
        let style = pin.style.get_or_insert_default();
        if style["latitude"].is_null() {
            style["latitude"] = 40.into();
            style["longitude"] = (-3).into();
            style["city"] = "Madrid".into();
        }
    }
    pin
}

fn words_look(size: f32, bold: bool, quiet: bool) -> Look {
    Look::Words {
        size,
        bold,
        quiet,
        middle: false,
    }
}

impl Gallery {
    pub(crate) fn sheet(&self, on: &Shelf) -> Sheet {
        let words = on.sight.words;
        let mut cells = Vec::new();
        let hue = |hex: &str| -> Rgb { parse(hex).unwrap_or_default() };
        let searching = !self.query.trim().is_empty();
        let mut y = PAD;
        for (id, name, glyph, colour, _) in THEMES {
            let place = [PAD - 4.0, y, SIDE - 10.0, 34.0];
            let cell = Cell::new(place, Look::Nav(glyph, hue(colour)), words.get(name));
            let on = id == self.theme && !searching;
            cells.push(cell.chosen(on).does(Act::Shelf(id)).stays());
            y += 36.0;
        }
        let least = y + PAD;
        let x = SIDE + 12.0;
        let room = WIDE - x - PAD;
        let find = [x, PAD, room - 42.0, 34.0];
        cells.push(Cell::new(find, Look::Field, words.get("gallery.find")).stays());
        let shut = [WIDE - PAD - 32.0, PAD + 1.0, 32.0, 32.0];
        let shut = Cell::new(shut, Look::Icon("x"), words.get("stack.close"));
        cells.push(shut.does(Act::Close).stays());
        let mut y = PAD + 46.0;
        let fixed = y;

        let all = shown(self, words);
        let has = all
            .iter()
            .any(|(widget, _)| target(self, on.pins, widget).is_some());
        if has {
            let half = 178.0;
            cells.push(Cell::new([x, y, half * 2.0 + 6.0, 34.0], Look::Tray, ""));
            for (nth, (adds, key)) in [(false, "gallery.mine"), (true, "gallery.another")]
                .into_iter()
                .enumerate()
            {
                let place = [x + 3.0 + nth as f32 * half, y + 3.0, half, 28.0];
                let cell = Cell::new(place, Look::Segment, words.get(key));
                cells.push(cell.chosen(self.adds == adds).does(Act::Another(adds)));
            }
            y += 46.0;
        }
        if all.is_empty() {
            let look = words_look(13.0, false, true);
            cells.push(Cell::new(
                [x, y, room, 30.0],
                look,
                words.get("gallery.none"),
            ));
            y += 40.0;
        }
        let mut last = "";
        let mut left = x;
        let high = TALL + 40.0;
        for (widget, form) in all {
            let mine = target(self, on.pins, widget);
            let day = widget == "clock" && DAY.contains(&form.key);
            let kind = if day { "day" } else { widget };
            if kind != last {
                if !last.is_empty() {
                    y += high + 10.0;
                }
                left = x;
                last = kind;
                let look = words_look(12.5, true, true);
                let name = if day {
                    words.get("day.title")
                } else {
                    words.widget(widget)
                };
                cells.push(Cell::new([x, y, room, 20.0], look, name));
                y += 24.0;
            }
            let pin = sample(widget, form, mine);
            let many = f32::from(cards::cells(&pin));
            let long = many * TALL + (many - 1.0) * GAP;
            let name = words.get(form.word);
            let wide = (long + 20.0).max((on.measure)(name, 12.0, 600) + 16.0);
            if left + wide > x + room && left > x {
                left = x;
                y += high + 8.0;
            }
            let worn = mine
                .filter(|_| !self.adds)
                .is_some_and(|mine| super::forms::form_of(mine, cards::cells(mine)) == form.key);
            let place = [left, y, wide, high];
            let cell = Cell::new(place, Look::Way, name).chosen(worn);
            cells.push(cell.does(Act::Shape(widget, form.key)));
            let place = [left + (wide - long) / 2.0, y + 11.0, long, TALL];
            let look = Look::Widget(Box::new(card(&pin, &on.sight)));
            cells.push(Cell::new(place, look, ""));
            left += wide + 8.0;
        }
        if !last.is_empty() {
            y += high + 14.0;
        }
        let key = if has && !self.adds {
            "gallery.how"
        } else {
            "gallery.new"
        };
        let look = words_look(12.0, false, true);
        cells.push(Cell::new([x, y, room, 34.0], look, words.get(key)));
        y += 44.0;
        // As high for all the subjects: it does not jump from one to another.
        let whole = y.max(least);
        let tall = 480.0_f32.max(least).min(on.tallest);
        let side = [SIDE - 2.0, PAD, 1.0, tall - PAD * 2.0];
        cells.insert(0, Cell::new(side, Look::Line, "").stays());
        Sheet {
            title: words.get("gallery.shapes").into(),
            size: [WIDE, tall],
            cells,
            view: [fixed, tall - fixed],
            long: whole - fixed,
            field: Some(super::field::Field::new(&self.query, 40)),
            hint: words.get("gallery.find").into(),
            comes: super::sheet::Comes::Settles,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cards::Readings;
    use super::super::words::{tests::NOW, words};
    use super::*;
    use serde_json::json;

    fn sheet(gallery: &Gallery, pins: &[PinnedApp], lang: &str) -> Sheet {
        let seen = Readings::default();
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.54;
        gallery.sheet(&Shelf {
            sight: Sight {
                now: NOW,
                words: words(lang),
                seen: &seen,
                turn: 0,
                ignored: &[],
                player: None,
                pins,
                week_start: 1,
            },
            pins,
            tallest: 700.0,
            measure: &measure,
        })
    }
    fn shapes(sheet: &Sheet) -> Vec<(&'static str, &'static str)> {
        let of = |cell: &Cell| match cell.act {
            Some(Act::Shape(widget, form)) => Some((widget, form)),
            _ => None,
        };
        sheet.cells.iter().filter_map(of).collect()
    }

    #[test]
    fn each_shape_is_in_one_subject_and_fits() {
        let mut all = Vec::new();
        for (theme, ..) in THEMES {
            for lang in ["en", "es", "pt", "fr", "de"] {
                let gallery = Gallery {
                    theme,
                    ..Default::default()
                };
                let sheet = sheet(&gallery, &[], lang);
                for cell in &sheet.cells {
                    let [x, _, w, _] = cell.at;
                    assert!(x >= 0.0 && x + w <= WIDE + 0.1, "{lang} {theme} {cell:?}");
                }
                if lang == "en" {
                    all.extend(shapes(&sheet));
                }
            }
        }
        let many = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), many, "none is there twice");
        assert!(all.contains(&("clock", "next")) && all.contains(&("weather", "hours")));
    }

    #[test]
    fn the_one_that_is_on_is_told_and_another_can_be_added() {
        let pin = |id: &str, style: serde_json::Value| -> PinnedApp {
            serde_json::from_value(
                json!({ "id": id, "kind": "widget", "widget": "clock", "style": style }),
            )
            .unwrap()
        };
        let pins = [
            pin("a", json!({ "form": "hands", "span": 1 })),
            pin("b", json!({ "form": "week", "span": 3 })),
        ];
        let on = |gallery: &Gallery| -> Vec<String> {
            let sheet = sheet(gallery, &pins, "en");
            let ways = sheet.cells.iter().filter(|cell| cell.look == Look::Way);
            ways.filter(|cell| cell.on == Some(true))
                .map(|cell| cell.name.clone())
                .collect()
        };
        let mut gallery = Gallery::default();
        assert_eq!(on(&gallery), ["Hands"]);
        gallery.pin = Some("b".into());
        gallery.theme = theme_of(&pins[1]);
        assert_eq!(
            (gallery.theme, on(&gallery)),
            ("day", vec!["The week".into()])
        );
        gallery.adds = true;
        assert!(on(&gallery).is_empty());
        gallery.query = "rin".into();
        let found = shapes(&sheet(&gallery, &pins, "en"));
        assert!(found.contains(&("focus", "hoop")) && !found.contains(&("clock", "hands")));
        gallery.query = "zzz".into();
        assert!(shapes(&sheet(&gallery, &pins, "en")).is_empty());
    }
}
