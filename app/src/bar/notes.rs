//! What Booki says beside the bar, one line at a time: what was just done and
//! how to undo it, a question, or something that happened. What answers the
//! person comes at once; news wait for it, and for a quiet moment to end.
use super::cards::Device;
use super::sheet::{Act, Cell, Joint, Kind, Look, Sheet, Side};
use super::tiles::{Picture, Stand};
use super::words::Words;
use crate::colour::Rgb;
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

/// What it is, seen before it is read.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tone {
    /// Something is thrown away, or went wrong.
    Danger,
    Done,
    News,
    /// It is for the person to do something.
    Yours,
}
impl Tone {
    pub(crate) fn colour(self) -> Rgb {
        match self {
            Self::Danger => [229, 72, 77],
            Self::Done => [63, 169, 95],
            Self::News => [80, 140, 240],
            Self::Yours => [223, 170, 117],
        }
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
    /// It is only of this moment: later it would say what is over.
    pub passing: bool,
    /// Written in place of the text.
    pub field: Option<String>,
    /// What it is, when that is not told by the rest of it.
    pub tone: Option<Tone>,
    /// Several of the same are said as one: which sort they are, and of what.
    pub batch: Option<(Batch, Vec<String>)>,
}

/// What was done to files.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Batch {
    Binned,
    Tabled,
}
impl Batch {
    /// How it is told, of one of them or of many.
    pub(crate) fn note(self, names: Vec<String>, undo: Act, words: &Words) -> Note {
        let (glyph, one, many) = match self {
            Self::Binned => ("trash", "files.inBin", "files.inBinN"),
            Self::Tabled => ("check", "files.onTable", "files.onTableN"),
        };
        let count = names.len();
        let text = match count {
            1 => words.get(one).to_string(),
            _ => words.with(many, "n", &count.to_string()),
        };
        let shown = names.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
        let detail = match count {
            0..=2 => shown,
            _ => words
                .with("files.andMore", "names", &shown)
                .replace("{n}", &(count - 2).to_string()),
        };
        let undo = Button::new("undo", words.get("act.undo"), undo);
        Note {
            batch: Some((self, names)),
            ..Note::done(glyph, text).says(detail).with(undo)
        }
    }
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

    pub(crate) fn toned(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
    pub(crate) fn tone(&self) -> Tone {
        let gone = |one: &Button| one.kind == Kind::Danger;
        match self.tone {
            Some(tone) => tone,
            None if self.error || self.buttons.iter().any(gone) => Tone::Danger,
            None if self.asks() || self.urgent => Tone::Yours,
            None if self.news => Tone::News,
            None => Tone::Done,
        }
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
    /// How many were put off to see the next one.
    skipped: usize,
}

/// It waits to be answered.
fn waits(note: &Note) -> bool {
    note.news && (note.urgent || !note.buttons.is_empty())
}

impl Notes {
    fn show(&mut self, note: Note, now: Instant) {
        // One that waits to be answered was not answered by this: a reminder is
        // there again after what was just done is said.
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

    /// Which one is on the screen, and how many there are to see now.
    pub(crate) fn count(&self, quiet: bool) -> (usize, usize) {
        let ready = |note: &&Note| note.urgent || !quiet;
        let all = usize::from(self.now.is_some()) + self.waiting.iter().filter(ready).count();
        (self.skipped % all.max(1) + 1, all)
    }

    /// On to the next one. What still waits for an answer is the last of them
    /// then; the rest was read, and is given back.
    pub(crate) fn skip(&mut self, quiet: bool, now: Instant) -> Option<Note> {
        let next = self.waiting.iter().position(|note| note.urgent || !quiet)?;
        let next = self.waiting.remove(next)?;
        let old = self.now.take();
        self.until = next.stays.map(|stays| now + stays);
        self.now = Some(next);
        let old = old?;
        if waits(&old) {
            self.waiting.push_back(old);
            self.skipped += 1;
            return None;
        }
        Some(old)
    }

    /// What is on the screen was answered, or its time is over.
    pub(crate) fn end(&mut self) {
        self.now = None;
        self.until = None;
        if self.waiting.is_empty() {
            self.skipped = 0;
        }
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

/// In the notch: one line, always this high, and as long as it has to be.
pub(crate) const LINE: f32 = 30.0;
const SIDE: f32 = 13.0;
const CHIP: f32 = 34.0;
const BUTTON: f32 = 32.0;

/// Where it is said.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Place {
    /// The notch itself, that is as wide as what it says.
    Line(Joint),
    /// A part of what is open, as wide as it is; or by itself beside the bar.
    Tab(Option<f32>, Joint),
}

/// How many there are, and what leads to the next one.
pub(crate) struct More {
    pub says: String,
    pub next: String,
}

type Measure<'a> = &'a dyn Fn(&str, f32, i32) -> f32;

fn words(size: f32, bold: bool, quiet: bool) -> Look {
    Look::Words {
        size,
        bold,
        quiet,
        middle: false,
    }
}

pub(crate) fn sheet(
    note: &Note,
    place: Place,
    most: f32,
    more: Option<&More>,
    measure: Measure,
) -> Sheet {
    let (size, cells, joint) = match place {
        Place::Line(joint) => {
            let (size, cells) = line(note, most, more, measure);
            (size, cells, joint)
        }
        Place::Tab(wide, joint) => {
            let (mut size, mut cells) = tab(note, wide, most, more, measure);
            if let Joint::Under(side, lap) = joint {
                // It goes on under what it is a part of.
                size[1] += lap;
                if side == Side::Top {
                    cells.iter_mut().for_each(|cell| cell.at[1] += lap);
                }
            }
            (size, cells, joint)
        }
    };
    Sheet {
        title: [note.text.as_str(), &note.detail]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        size,
        cells,
        field: note
            .field
            .as_ref()
            .map(|text| super::field::Field::new(text, 80)),
        tone: Some(note.tone().colour()),
        joint,
        ..Default::default()
    }
}

/// Its picture or its glyph, this large. False when it has none.
fn face(note: &Note, at: [f32; 4], plate: bool, cells: &mut Vec<Cell>) -> bool {
    let look = match &note.picture {
        Some((picture, stand)) => Look::Face(picture.clone(), stand.clone()),
        None if note.glyph.starts_with("brand:") => Look::Logo(note.glyph),
        None if note.glyph.is_empty() => return false,
        None => Look::Inked(note.glyph, note.tone().colour(), plate),
    };
    cells.push(Cell::new(at, look, ""));
    true
}

fn button_widths(note: &Note, measure: Measure, air: f32) -> Vec<f32> {
    let wide = |one: &Button| {
        let glyph = if one.glyph.is_empty() { 0.0 } else { 20.0 };
        (measure(&one.label, 13.0, 600) + glyph + air).ceil()
    };
    note.buttons.iter().map(wide).collect()
}

/// All in one line. What does not fit loses its detail first.
fn line(note: &Note, most: f32, more: Option<&More>, measure: Measure) -> ([f32; 2], Vec<Cell>) {
    const AIR: f32 = 8.0;
    let mut cells = Vec::new();
    let mut x = 12.0;
    let mark = (LINE - 17.0) / 2.0;
    if face(note, [x, mark, 17.0, 17.0], false, &mut cells) {
        x += 17.0 + AIR;
    }
    let widths = button_widths(note, measure, 22.0);
    let counts = more.map_or(0.0, |more| measure(&more.says, 12.0, 400).ceil() + 2.0);
    let after = widths.iter().map(|wide| wide + 5.0).sum::<f32>()
        + if more.is_some() { counts + 28.0 } else { 0.0 };
    let end = if after > 0.0 { AIR + 2.0 } else { 14.0 };
    let room = (most - x - after - end).max(60.0);
    if note.field.is_some() {
        cells.push(Cell::new([x, 1.0, 220.0, 28.0], Look::Field, &*note.text));
        x += 220.0;
    } else {
        let text = (measure(&note.text, 12.5, 600).ceil() + 2.0).min(room);
        cells.push(Cell::new(
            [x, 0.0, text, LINE],
            words(12.5, true, false),
            &*note.text,
        ));
        x += text;
        let left = room - text - AIR;
        if !note.detail.is_empty() && left > 34.0 {
            let detail = (measure(&note.detail, 12.0, 400).ceil() + 2.0).min(left);
            let at = [x + AIR, 0.0, detail, LINE];
            cells.push(Cell::new(at, words(12.0, false, true), &*note.detail));
            x += AIR + detail;
        }
    }
    x += end;
    for (one, wide) in note.buttons.iter().zip(&widths) {
        let look = Look::Button {
            glyph: one.glyph,
            kind: one.kind,
        };
        cells.push(Cell::new([x, 4.0, *wide, 22.0], look, &*one.label).does(one.act.clone()));
        x += wide + 5.0;
    }
    if let Some(more) = more {
        let at = [x + 2.0, 0.0, counts, LINE];
        cells.push(Cell::new(at, words(12.0, false, true), &*more.says));
        x += counts + 2.0;
        let next = Cell::new(
            [x, 3.0, 24.0, 24.0],
            Look::Icon("chevron-right"),
            &*more.next,
        );
        cells.push(next.does(Act::NextNote));
        x += 26.0;
    }
    ([x.ceil(), LINE], cells)
}

/// Two lines with what it is about at their side. Where there is little room
/// its buttons are under them.
fn tab(
    note: &Note,
    wide: Option<f32>,
    most: f32,
    more: Option<&More>,
    measure: Measure,
) -> ([f32; 2], Vec<Cell>) {
    const TOP: f32 = 12.0;
    let mut widths = button_widths(note, measure, 26.0);
    let gaps = 6.0 * widths.len().saturating_sub(1) as f32;
    let buttons = widths.iter().sum::<f32>() + gaps;
    let counts = more.map_or(0.0, |more| measure(&more.says, 12.0, 400).ceil() + 2.0);
    let aside = if more.is_some() { counts + 34.0 } else { 0.0 };
    let title = measure(&note.text, 13.0, 600).ceil() + 2.0;
    let detail = match note.detail.as_str() {
        "" => 0.0,
        detail => measure(detail, 12.0, 400).ceil() + 2.0,
    };
    let has_face = note.picture.is_some() || !note.glyph.is_empty();
    let chip = if has_face { CHIP + 11.0 } else { 0.0 };
    let longest = match note.field {
        Some(_) => 220.0,
        None => title.max(detail),
    };
    let after = if buttons > 0.0 { 14.0 + buttons } else { 0.0 };
    let full = wide.unwrap_or_else(|| {
        let all = SIDE * 2.0 + chip + longest + after + aside;
        all.max(200.0).min(most.max(200.0)).ceil()
    });
    let room = full - SIDE * 2.0 - chip - aside;
    let below = buttons > 0.0 && room - after < longest.min(150.0);
    let copy = (if below { room } else { room - after }).max(60.0);
    // Words do not fill their lines to the end.
    let lines = |long: f32| match long {
        0.0 => 0.0,
        long if long <= copy => 1.0,
        long => (long * 1.1 / copy).ceil().min(4.0),
    };
    let (first, second) = (lines(title), lines(detail));
    let said = match note.field {
        Some(_) => 32.0,
        None => 18.0 * first + 17.0 * second,
    };
    let least = if chip > 0.0 { CHIP } else { 20.0 };
    let high = said
        .max(least)
        .max(if below || buttons == 0.0 { 0.0 } else { BUTTON });
    let mut cells = Vec::new();
    let mark = [SIDE, TOP + (high - CHIP) / 2.0, CHIP, CHIP];
    face(note, mark, true, &mut cells);
    let x = SIDE + chip;
    let mut y = TOP + (high - said) / 2.0;
    if note.field.is_some() {
        cells.push(Cell::new([x, y, copy, 32.0], Look::Field, &*note.text));
    } else {
        let at = [x, y, copy, 18.0 * first];
        cells.push(Cell::new(at, words(13.0, true, false), &*note.text));
        y += 18.0 * first;
        if second > 0.0 {
            let at = [x, y, copy, 17.0 * second];
            cells.push(Cell::new(at, words(12.0, false, true), &*note.detail));
        }
    }
    let mut right = full - SIDE;
    if let Some(more) = more {
        let middle = TOP + high / 2.0;
        let at = [right - 24.0, middle - 13.0, 26.0, 26.0];
        let next = Cell::new(at, Look::Icon("chevron-right"), &*more.next);
        let at = [right - 26.0 - counts, middle - 10.0, counts, 20.0];
        cells.push(Cell::new(at, words(12.0, false, true), &*more.says));
        cells.push(next.does(Act::NextNote));
        right -= aside;
    }
    let mut tall = TOP * 2.0 + high;
    let mut top = TOP + (high - BUTTON) / 2.0;
    if below {
        top = TOP + high + 8.0;
        tall += BUTTON + 8.0;
        right = full - SIDE;
        let each = (full - SIDE * 2.0 - gaps) / widths.len().max(1) as f32;
        if buttons > full - SIDE * 2.0 {
            widths.iter_mut().for_each(|wide| *wide = wide.min(each));
        }
    }
    let mut x = right - widths.iter().sum::<f32>() - gaps;
    for (one, wide) in note.buttons.iter().zip(&widths) {
        let look = Look::Button {
            glyph: one.glyph,
            kind: one.kind,
        };
        cells.push(Cell::new([x, top, *wide, BUTTON], look, &*one.label).does(one.act.clone()));
        x += wide + 6.0;
    }
    ([full, tall.ceil()], cells)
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
                    let note = note.toned(Tone::Danger);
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
            let says = words.get("start.readyHint");
            let add = Button::new("plus", words.get("overhaul.addWidget"), Act::Close);
            let note = Note::ask("brand:front", words.get("start.readyTitle")).says(says);
            let ok = Button::new("", words.get("cl.ok"), Act::Close);
            let free = Place::Tab(None, Joint::Free);
            let sheet = sheet(&note.with(add).with(ok), free, 520.0, None, &measure);
            let cell = sheet.cells.iter().find(|cell| cell.name == says).unwrap();
            let [_, y, wide, tall] = cell.at;
            let lines = (tall / 17.0).floor();
            assert!(measure(says, 12.0, 400) <= lines * wide, "{lang}");
            assert!(y + tall <= sheet.size[1], "{lang}");
        }
        let free = Place::Tab(None, Joint::Free);
        let long = sheet(&news(&"word ".repeat(30)), free, 400.0, None, &measure);
        assert!(long.size[1] > 60.0, "one text alone grows too");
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

    fn all_inside(sheet: &Sheet) {
        for cell in &sheet.cells {
            let [x, y, w, h] = cell.at;
            let [wide, tall] = sheet.size;
            assert!(x >= 0.0 && y >= 0.0 && w > 0.0, "{cell:?}");
            assert!(
                x + w <= wide + 0.5 && y + h <= tall + 0.5,
                "{cell:?} in {wide}×{tall}"
            );
        }
        for (at, cell) in sheet.cells.iter().enumerate() {
            for other in &sheet.cells[at + 1..] {
                let apart = |side: usize| {
                    cell.at[side] + cell.at[side + 2] <= other.at[side] + 0.5
                        || other.at[side] + other.at[side + 2] <= cell.at[side] + 0.5
                };
                assert!(apart(0) || apart(1), "{cell:?} over {other:?}");
            }
        }
    }

    #[test]
    fn what_is_open_has_all_of_it_inside_however_narrow_it_is() {
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.52;
        let more = More {
            says: "1 de 3".into(),
            next: "Next".into(),
        };
        let button = |says: &str| Button::new("", says, Act::Close);
        let ask = Note::ask("trash", "¿A la papelera?").says("Playa de este verano.jpg");
        let ask = ask
            .with(button("Eliminar").kind(Kind::Danger))
            .with(button("Cancelar"));
        let done = Note::done("check", "En el escritorio").with(button("Deshacer"));
        for note in [
            ask,
            done,
            news(&"word ".repeat(12)),
            news("Mail").says("a ".repeat(90)),
        ] {
            for wide in [232.0, 300.0, 384.0, 520.0] {
                for more in [None, Some(&more)] {
                    for side in [Side::Bottom, Side::Top] {
                        let place = Place::Tab(Some(wide), Joint::Under(side, 18.0));
                        let sheet = sheet(&note, place, 520.0, more, &measure);
                        assert_eq!(sheet.size[0], wide, "it is as wide as what is open");
                        all_inside(&sheet);
                        let on = |cell: &Cell| match side {
                            Side::Top => cell.at[1] >= 18.0,
                            _ => cell.at[1] + cell.at[3] <= sheet.size[1] - 18.0,
                        };
                        assert!(sheet.cells.iter().all(on), "nothing is under it");
                    }
                }
            }
        }
    }

    #[test]
    fn the_notch_is_one_line_as_long_as_it_has_to_be() {
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.52;
        let more = More {
            says: "1 de 3".into(),
            next: "Next".into(),
        };
        let line = |note: &Note, more| sheet(note, Place::Line(Joint::Free), 640.0, more, &measure);
        let short = line(&news("Buds").says("15%"), None);
        let opens = Button::new("", "Open", Act::Close);
        let ready = news("Work.docx").says("Downloaded").with(opens);
        let long = line(&ready, Some(&more));
        let full = line(&ready.clone().says("word ".repeat(80)), Some(&more));
        for sheet in [&short, &long, &full] {
            assert_eq!(sheet.size[1], LINE, "it never grows but along its edge");
            assert!(sheet.size[0] <= 641.0);
            all_inside(sheet);
        }
        assert!(short.size[0] < 140.0 && long.size[0] > short.size[0]);
        let next = long.cells.last().unwrap();
        assert_eq!(next.act, Some(Act::NextNote));
    }

    #[test]
    fn what_it_is_is_told_by_its_colour() {
        let thrown = Button::new("", "Delete", Act::Close).kind(Kind::Danger);
        let tones = [
            (Note::ask("trash", "To the bin?").with(thrown), Tone::Danger),
            (Note::failed("No"), Tone::Danger),
            (Note::done("check", "Saved"), Tone::Done),
            (news("Mail"), Tone::News),
            (Note::ask("folder", "Move it?"), Tone::Yours),
            (news("Call Ana").toned(Tone::Yours), Tone::Yours),
        ];
        for (note, tone) in tones {
            assert_eq!(note.tone(), tone, "{}", note.text);
        }
    }

    #[test]
    fn the_ones_that_wait_are_counted_and_gone_through() {
        let (mut notes, start) = (Notes::default(), Instant::now());
        let opens = |text: &str| news(text).with(Button::new("", "Open", Act::Close));
        notes.say(opens("One"), false, start);
        assert_eq!(notes.count(false), (1, 1));
        notes.say(opens("Two"), false, start);
        notes.say(news("Three"), false, start);
        assert_eq!(notes.count(false), (1, 3));
        assert_eq!(notes.count(true), (1, 1), "news wait for the quiet to end");
        assert_eq!(
            notes.skip(false, start),
            None,
            "it is not answered: it is kept"
        );
        assert_eq!((shown(&notes), notes.count(false)), ("Two", (2, 3)));
        notes.skip(false, start);
        assert_eq!((shown(&notes), notes.count(false)), ("Three", (3, 3)));
        let read = notes.skip(false, start).unwrap();
        assert_eq!(read.text, "Three", "it had nothing to answer");
        assert_eq!((shown(&notes), notes.count(false).1), ("One", 2));
        notes.end();
        assert!(notes.due(false, false, start));
        notes.end();
        assert_eq!(notes.count(false), (1, 0));
        assert_eq!(notes.skip(false, start), None);
    }

    #[test]
    fn several_files_are_told_as_one() {
        let named = |many: usize| {
            (0..many)
                .map(|nth| format!("{nth}.txt"))
                .collect::<Vec<_>>()
        };
        for lang in ["en", "es", "pt", "fr", "de"] {
            for (many, has) in [(1, "0.txt"), (2, "0.txt, 1.txt"), (4, "2")] {
                let note = Batch::Binned.note(named(many), Act::Close, words(lang));
                assert!(note.detail.contains(has), "{lang}: {}", note.detail);
                let all = format!("{} {}", note.text, note.detail);
                assert!(!all.contains(['{', '}']), "{lang}: {all}");
                assert_eq!(note.text.contains(&many.to_string()), many > 1);
            }
        }
    }

    #[test]
    fn a_line_that_does_not_fit_has_its_detail_below() {
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.5;
        let undo = Button::new("undo", "Undo", Act::Undo);
        let note = Note::done("trash", "Notes removed")
            .with(undo)
            .says("3 things");
        let free = Place::Tab(None, Joint::Free);
        let one = sheet(&note, free, 560.0, None, &measure);
        all_inside(&one);
        assert!(one.size[0] < 400.0 && one.size[1] < 62.0, "{:?}", one.size);
        let long = sheet(&note.says("word ".repeat(40)), free, 560.0, None, &measure);
        all_inside(&long);
        assert!(long.size[1] > one.size[1] && long.size[0] <= 561.0);
    }
}
