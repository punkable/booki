//! What Booki says beside the bar, one line at a time: what was just done and
//! how to undo it, a question, or something that happened. What answers the
//! person comes at once; news wait for it, and for a quiet moment to end.
use super::cards::Device;
use super::sheet::{Act, Cell, Kind, Look, Sheet};
use super::tiles::{Picture, Stand};
use super::words::Words;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

/// More than a few at once would be a pile to go through.
const WAIT: usize = 5;
/// Going over it gives it at least this much more.
const MORE: Duration = Duration::from_millis(1500);
const BRIEF: Duration = Duration::from_millis(4500);
/// What was just done: read at a glance, or long enough to take it back.
const DONE: Duration = Duration::from_millis(3000);
const SOME: Duration = Duration::from_secs(5);
const LONG: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Button {
    pub label: String,
    pub glyph: &'static str,
    pub kind: Kind,
    pub act: Act,
}

impl Button {
    pub(crate) fn new(glyph: &'static str, label: impl Into<String>, act: Act) -> Self {
        Self {
            label: label.into(),
            glyph,
            kind: Kind::Plain,
            act,
        }
    }
    pub(crate) fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Note {
    pub glyph: &'static str,
    pub picture: Option<(Picture, Stand)>,
    pub error: bool,
    pub text: String,
    pub detail: String,
    pub buttons: Vec<Button>,
    /// None: until it is answered.
    pub stays: Option<Duration>,
    /// The sort of news it is, which can be turned off.
    pub sort: &'static str,
    /// It is said whatever is going on.
    pub urgent: bool,
    /// News, and not the answer to what someone just did.
    pub news: bool,
    /// Written in place of the text.
    pub field: Option<String>,
}

impl Note {
    /// What was just done.
    pub(crate) fn done(glyph: &'static str, text: impl Into<String>) -> Self {
        Self {
            glyph,
            text: text.into(),
            stays: Some(DONE),
            ..Default::default()
        }
    }
    pub(crate) fn failed(text: impl Into<String>) -> Self {
        Self {
            error: true,
            stays: Some(SOME),
            ..Self::done("alert", text)
        }
    }
    /// It waits for an answer.
    pub(crate) fn ask(glyph: &'static str, text: impl Into<String>) -> Self {
        Self {
            stays: None,
            ..Self::done(glyph, text)
        }
    }
    pub(crate) fn news(glyph: &'static str, text: impl Into<String>, buttons: Vec<Button>) -> Self {
        Self {
            stays: Some(if buttons.is_empty() { BRIEF } else { LONG }),
            buttons,
            news: true,
            ..Self::done(glyph, text)
        }
    }
    pub(crate) fn says(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
    pub(crate) fn of(mut self, sort: &'static str) -> Self {
        self.sort = sort;
        self
    }
    pub(crate) fn with(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self.stays = self.stays.map(|stays| stays.max(SOME));
        self
    }
    /// It needs the keyboard, or an answer.
    pub(crate) fn asks(&self) -> bool {
        self.stays.is_none()
    }

    /// Whether the person wants this sort of news.
    pub(crate) fn wanted(&self, notices: &serde_json::Map<String, serde_json::Value>) -> bool {
        let usual = self.sort != "updates";
        let said = notices.get(self.sort).and_then(serde_json::Value::as_bool);
        self.sort.is_empty() || said.unwrap_or(usual)
    }
}

#[derive(Default)]
pub(crate) struct Notes {
    pub now: Option<Note>,
    until: Option<Instant>,
    waiting: VecDeque<Note>,
}

impl Notes {
    fn show(&mut self, note: Note, now: Instant) {
        // One that waits to be answered was not answered by this: a reminder is
        // there again after what was just done is said.
        let waits = |old: &Note| old.news && (old.urgent || !old.buttons.is_empty());
        if let Some(old) = self.now.take().filter(waits) {
            if old != note {
                self.waiting.push_front(old);
            }
        }
        self.until = note.stays.map(|stays| now + stays);
        self.now = Some(note);
    }

    /// True when another one is to be shown. What had to be dropped is given
    /// back, to be written down.
    pub(crate) fn say(&mut self, note: Note, quiet: bool, now: Instant) -> (bool, Option<Note>) {
        let holds = quiet && !note.urgent;
        let busy = self
            .now
            .as_ref()
            .is_some_and(|now| !now.news || !note.urgent);
        if !note.news || (!holds && !busy) {
            self.show(note, now);
            return (true, None);
        }
        let same = |other: &Note| other.text == note.text && other.detail == note.detail;
        if self.waiting.iter().chain(&self.now).any(same) {
            return (false, None);
        }
        if note.urgent {
            self.waiting.push_front(note);
        } else {
            self.waiting.push_back(note);
        }
        if self.waiting.len() <= WAIT {
            return (false, None);
        }
        // The oldest goes, and what cannot wait is the last to.
        let old = self.waiting.iter().position(|note| !note.urgent);
        (false, self.waiting.remove(old.unwrap_or(0)))
    }

    /// What is on the screen was answered, or its time is over.
    pub(crate) fn end(&mut self) {
        self.now = None;
        self.until = None;
    }

    /// The bar went away: what was said of it goes too. News and questions
    /// are not about the bar, and stay.
    pub(crate) fn left(&mut self) -> bool {
        let goes = self
            .now
            .as_ref()
            .is_some_and(|now| !now.news && !now.asks());
        if goes {
            self.end();
        }
        goes
    }

    /// True when what is shown is another one, or none.
    pub(crate) fn due(&mut self, quiet: bool, over: bool, now: Instant) -> bool {
        let mut changed = false;
        if over && self.until.is_some() {
            self.until = self.until.max(Some(now + MORE));
        }
        if self.until.is_some_and(|until| now >= until) {
            self.end();
            changed = true;
        }
        if self.now.is_none() {
            let next = self.waiting.iter().position(|note| note.urgent || !quiet);
            if let Some(note) = next.and_then(|at| self.waiting.remove(at)) {
                self.show(note, now);
                changed = true;
            }
        }
        changed
    }

    pub(crate) fn next(&self) -> Option<Instant> {
        self.until
    }
}

pub(crate) const HEIGHT: f32 = 44.0;
const SIDE: f32 = 14.0;

/// The line, laid out. A text that does not fit has its detail below.
pub(crate) fn sheet(note: &Note, most: f32, measure: &dyn Fn(&str, f32, i32) -> f32) -> Sheet {
    let button = 32.0;
    let widths: Vec<f32> = note
        .buttons
        .iter()
        .map(|one| {
            let glyph = if one.glyph.is_empty() { 0.0 } else { 20.0 };
            (measure(&one.label, 13.0, 600) + glyph + 26.0).ceil()
        })
        .collect();
    let buttons: f32 = widths.iter().map(|wide| wide + 6.0).sum();
    let face = if note.picture.is_some() || !note.glyph.is_empty() {
        32.0
    } else {
        0.0
    };
    let text = measure(&note.text, 13.0, 600).ceil() + 2.0;
    let detail = match note.detail.as_str() {
        "" => 0.0,
        detail => measure(detail, 12.0, 400).ceil() + 2.0,
    };
    let room = (most - SIDE * 2.0 - face - buttons - 8.0).max(120.0);
    let gap = if detail > 0.0 { 8.0 } else { 0.0 };
    let two = note.field.is_none() && detail > 0.0 && text + gap + detail > room;
    let copy = match (&note.field, two) {
        (Some(_), _) => 220.0,
        (_, true) => text.max(detail).min(room),
        _ => (text + gap + detail).min(room),
    };
    // A long message has the lines it needs; words do not fill them to the end.
    let lines = |long: f32| (long * 1.1 / copy).ceil().clamp(1.0, 4.0);
    let under = if two && detail > copy {
        lines(detail)
    } else {
        1.0
    };
    let tall = if two {
        HEIGHT + 2.0 + 16.0 * under
    } else if text > copy {
        HEIGHT.max(14.0 + 18.0 * lines(text))
    } else {
        HEIGHT
    };
    let mut cells = Vec::new();
    let mut x = SIDE;
    if let Some((picture, stand)) = &note.picture {
        let at = [x, (tall - 22.0) / 2.0, 22.0, 22.0];
        cells.push(Cell::new(
            at,
            Look::Face(picture.clone(), stand.clone()),
            "",
        ));
    } else if face > 0.0 {
        let kind = if note.error {
            Kind::Danger
        } else {
            Kind::Quiet
        };
        if note.glyph.starts_with("brand:") {
            let at = [x, (tall - 22.0) / 2.0, 22.0, 22.0];
            cells.push(Cell::new(at, Look::Logo(note.glyph), ""));
        } else {
            let at = [x + 2.0, (tall - 18.0) / 2.0, 18.0, 18.0];
            cells.push(Cell::new(at, Look::Mark(note.glyph, kind), ""));
        }
    }
    x += face;
    let words = |size, bold, quiet| Look::Words {
        size,
        bold,
        quiet,
        middle: false,
    };
    if note.field.is_some() {
        let at = [x, (tall - 32.0) / 2.0, copy, 32.0];
        cells.push(Cell::new(at, Look::Field, note.text.clone()));
    } else if two {
        let first = [x, 8.0, copy, 20.0];
        cells.push(Cell::new(
            first,
            words(13.0, true, false),
            note.text.clone(),
        ));
        let second = [x, 27.0, copy, 17.0 * under + 2.0];
        cells.push(Cell::new(
            second,
            words(12.0, false, true),
            note.detail.clone(),
        ));
    } else {
        let part = if detail > 0.0 { text.min(copy) } else { copy };
        let first = [x, 0.0, part, tall];
        cells.push(Cell::new(
            first,
            words(13.0, true, false),
            note.text.clone(),
        ));
        if detail > 0.0 {
            let rest = [x + part + gap, 0.0, copy - part - gap, tall];
            cells.push(Cell::new(
                rest,
                words(12.0, false, true),
                note.detail.clone(),
            ));
        }
    }
    x += copy + if widths.is_empty() { 0.0 } else { 14.0 };
    for (one, wide) in note.buttons.iter().zip(&widths) {
        let look = Look::Button {
            glyph: one.glyph,
            kind: one.kind,
        };
        let at = [x, (tall - button) / 2.0, *wide, button];
        cells.push(Cell::new(at, look, one.label.clone()).does(one.act.clone()));
        x += wide + 6.0;
    }
    let end = if widths.is_empty() { SIDE + 2.0 } else { 0.0 };
    Sheet {
        title: [note.text.as_str(), &note.detail]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        size: [(x + end).ceil(), tall],
        cells,
        field: note
            .field
            .as_ref()
            .map(|text| super::field::Field::new(text, 80)),
        ..Default::default()
    }
}

/// Which devices were there, and which were told to be nearly empty.
#[derive(Default)]
pub(crate) struct Devices {
    known: Option<HashMap<String, &'static str>>,
    warned: HashSet<String>,
}

impl Devices {
    /// The first reading only says how things are.
    pub(crate) fn news(&mut self, all: &[Device], words: &Words) -> Vec<Note> {
        let mut news = Vec::new();
        // AirPods are heard when they are near, whatever they are connected to.
        let now: HashMap<String, &'static str> = all
            .iter()
            .filter(|device| device.source != "airpods" && !device.away)
            .map(|device| (device.name.clone(), device.glyph()))
            .collect();
        if let Some(known) = &self.known {
            let mut say = |name: &str, glyph, key, level: Option<f32>| {
                let short = super::cards::short_name(name, 40);
                let level = level.map(|level| format!("{level:.0}%"));
                let note = Note::news(glyph, words.with(key, "name", &short), Vec::new());
                news.push(note.says(level.unwrap_or_default()).of("devices"));
            };
            for device in all.iter().filter(|one| now.contains_key(&one.name)) {
                if !known.contains_key(&device.name) {
                    let level = (!device.mute).then_some(device.level);
                    say(&device.name, device.glyph(), "dev.connectedNotice", level);
                }
            }
            for (name, glyph) in known {
                if !now.contains_key(name) {
                    say(name, glyph, "dev.disconnectedNotice", None);
                }
            }
        }
        self.known = Some(now);
        for device in all {
            // One stray reading is no alarm.
            if device.settled == Some(false) || device.away || device.mute {
                continue;
            }
            if !device.charging && (0.0..=10.0).contains(&device.level) {
                if self.warned.insert(device.name.clone()) {
                    let detail = format!("{} · {:.0}%", device.name, device.level);
                    let note = Note::news(device.glyph(), words.get("dev.low"), Vec::new());
                    news.push(Note {
                        urgent: true,
                        ..note.says(detail)
                    });
                }
            } else if device.charging || device.level > 15.0 {
                self.warned.remove(&device.name);
            }
        }
        news
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn news(text: &str) -> Note {
        Note::news("bell", text, Vec::new())
    }
    fn shown(notes: &Notes) -> &str {
        notes.now.as_ref().map_or("", |note| &note.text)
    }

    #[test]
    fn the_first_tip_has_room_for_all_of_it_in_every_language() {
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.56;
        for lang in ["en", "es", "pt", "fr", "de"] {
            let words = words(lang);
            let says = words.get("guide.firstHow");
            let add = Button::new("plus", words.get("overhaul.addWidget"), Act::Close);
            let note = Note::ask("brand:front", words.get("guide.first")).says(says);
            let ok = Button::new("", words.get("cl.ok"), Act::Close);
            let sheet = sheet(&note.with(add).with(ok), 560.0, &measure);
            let cell = sheet.cells.iter().find(|cell| cell.name == says).unwrap();
            let [_, y, wide, tall] = cell.at;
            let lines = (tall / 16.0).floor();
            assert!(measure(says, 12.0, 400) <= lines * wide, "{lang}");
            assert!(y + tall <= sheet.size[1], "{lang}");
        }
        let long = sheet(&news(&"word ".repeat(30)), 400.0, &measure);
        assert!(long.size[1] > HEIGHT, "one text alone grows too");
    }

    #[test]
    fn news_wait_for_an_answer_and_for_quiet_to_end() {
        let (mut notes, start) = (Notes::default(), Instant::now());
        assert!(notes.say(Note::done("trash", "Removed"), true, start).0);
        assert!(!notes.say(news("Mail"), false, start).0);
        assert!(!notes.say(news("Mail"), false, start).0, "once");
        assert_eq!(shown(&notes), "Removed", "its undo is not taken away");
        let later = start + SOME;
        assert!(!notes.due(false, true, later), "the pointer is on it");
        assert!(notes.due(true, false, later + MORE));
        assert_eq!(shown(&notes), "", "it is quiet: news wait");
        let low = Note {
            urgent: true,
            ..news("Low battery")
        };
        assert!(notes.say(low, true, later).0);
        assert!(notes.due(false, false, later + BRIEF));
        assert_eq!(shown(&notes), "Mail");
        assert!(notes.due(false, false, later + BRIEF * 2));
        assert_eq!((shown(&notes), notes.next()), ("", None));
    }

    #[test]
    fn what_was_done_goes_with_the_bar_and_the_rest_stays() {
        let (mut notes, start) = (Notes::default(), Instant::now());
        let undo = Button::new("undo", "Undo", Act::Undo);
        notes.say(Note::done("trash", "Removed").with(undo), false, start);
        assert_eq!(notes.next(), Some(start + SOME), "time to take it back");
        assert!(notes.left());
        assert_eq!(shown(&notes), "");
        notes.say(Note::done("check", "Saved"), false, start);
        assert_eq!(notes.next(), Some(start + DONE));
        notes.say(Note::ask("trash", "Empty it?"), false, start);
        assert!(!notes.left(), "it waits for an answer");
        notes.end();
        notes.say(news("Mail"), false, start);
        assert!(!notes.left(), "it is not about the bar");
    }

    #[test]
    fn a_question_stays_and_too_many_news_are_written_down() {
        let (mut notes, start) = (Notes::default(), Instant::now());
        notes.say(Note::ask("trash", "Empty it?"), false, start);
        assert!(!notes.due(false, false, start + LONG * 9));
        for at in 0..WAIT {
            assert_eq!(notes.say(news(&format!("{at}")), false, start).1, None);
        }
        let old = notes.say(news("more"), false, start).1.unwrap();
        assert_eq!(old.text, "0");
    }

    #[test]
    fn a_reminder_is_there_again_after_something_else_is_said() {
        let (mut notes, start) = (Notes::default(), Instant::now());
        let rings = Note {
            urgent: true,
            ..Note::news(
                "bell",
                "Call Ana",
                vec![Button::new("", "Done", Act::Close)],
            )
        };
        notes.say(rings.clone(), false, start);
        assert!(notes.say(Note::done("trash", "Removed"), false, start).0);
        assert_eq!(shown(&notes), "Removed");
        assert!(notes.due(true, false, start + SOME), "even if it is quiet");
        assert_eq!(shown(&notes), "Call Ana");
        // Answered, it does not come back.
        notes.end();
        assert!(!notes.due(false, false, start + LONG));
        // And of too many, it is not the one that goes.
        notes.say(Note::ask("trash", "Empty it?"), false, start);
        for at in 0..WAIT {
            notes.say(news(&format!("{at}")), false, start);
        }
        assert_eq!(notes.say(rings, false, start).1.unwrap().text, "0");
    }

    #[test]
    fn each_sort_of_news_can_be_turned_off() {
        let said = serde_json::json!({ "devices": false });
        let said = said.as_object().unwrap();
        assert!(!news("x").of("devices").wanted(said));
        assert!(news("x").of("downloads").wanted(said));
        assert!(!news("x").of("updates").wanted(said), "only if asked for");
        assert!(news("x").wanted(said));
    }

    #[test]
    fn devices_are_told_when_they_come_go_and_run_out() {
        let device = |name: &str, level: f32| Device {
            name: name.into(),
            level,
            kind: "mouse".into(),
            ..Default::default()
        };
        let mut all = Devices::default();
        let mut news = |list: &[Device]| -> Vec<String> {
            let notes = all.news(list, words("en"));
            let said = |note: Note| format!("{} {}", note.text, note.detail);
            notes.into_iter().map(said).collect()
        };
        assert!(news(&[device("Mouse", 80.0)]).is_empty());
        let both = [device("Mouse", 80.0), device("Buds", 60.0)];
        assert_eq!(news(&both).len(), 1);
        assert!(news(&both).is_empty());
        assert_eq!(news(&[device("Mouse", 9.0)]).len(), 2);
        assert!(news(&[device("Mouse", 12.0)]).is_empty());
        assert!(news(&[device("Mouse", 9.0)]).is_empty(), "told already");
        assert!(news(&[device("Mouse", 50.0)]).is_empty());
        assert_eq!(news(&[device("Mouse", 9.0)]).len(), 1);
    }

    #[test]
    fn a_line_that_does_not_fit_has_its_detail_below() {
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.5;
        let undo = Button::new("undo", "Undo", Act::Undo);
        let note = Note::done("trash", "Notes removed")
            .with(undo)
            .says("3 things");
        let line = sheet(&note, 560.0, &measure);
        assert_eq!(line.size[1], HEIGHT);
        let [x, _, w, _] = line.cells.last().unwrap().at;
        assert!(x + w < line.size[0] && line.size[0] < 400.0);
        let long = sheet(&note.says("word ".repeat(40)), 560.0, &measure);
        assert!(
            long.size[1] > HEIGHT && long.size[0] <= 561.0,
            "{:?}",
            long.size
        );
    }
}
