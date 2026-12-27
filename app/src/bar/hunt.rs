//! The launcher: type to open an app, a window or a file, to work something
//! out, or to do something by its name. What is found and in which order is
//! decided here; it learns what each person means by a few letters.
use super::field::Field;
use super::sheet::{Act, Cell, Look, Sheet};
use super::sums::{answer, Answer};
use super::tiles::{name_of, picture, stand, Picture};
use super::wishes::{self, Later, Tune, Wish};
use super::words::{Now, Words};
use super::writes::{self, Wrote};
use crate::config::PinnedApp;
pub(crate) use crate::util::plain;
use serde_json::Value;
use std::collections::HashMap;

const WIDE: f32 = 432.0;
const PAD: f32 = 12.0;
const INNER: f32 = WIDE - PAD * 2.0;
const MOST: usize = 8;
/// Windows' index is asked only for real words.
pub(crate) const FILE_LETTERS: usize = 3;
const LETTERS: usize = 12;
const QUERIES: usize = 300;
const PER_QUERY: usize = 4;

fn path_key(path: &str) -> String {
    let path = path.replace('\\', "/").to_lowercase();
    path.trim_end_matches('/').into()
}

/// One letter away, or two that changed places.
fn near(a: &[char], b: &[char]) -> bool {
    if a.len() < 4 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let (mut i, mut j, mut edits) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        edits += 1;
        if edits > 1 {
            return false;
        }
        let swapped =
            a.len() == b.len() && b.get(j + 1) == Some(&a[i]) && a.get(i + 1) == Some(&b[j]);
        let (by_a, by_b) = match a.len().cmp(&b.len()) {
            _ if swapped => (2, 2),
            std::cmp::Ordering::Greater => (1, 0),
            std::cmp::Ordering::Less => (0, 1),
            std::cmp::Ordering::Equal => (1, 1),
        };
        i += by_a;
        j += by_b;
    }
    edits + usize::from(i < a.len() || j < b.len()) <= 1
}

/// How well a name answers what was typed, from 0 to 3.
fn score(name: &str, query: &str) -> f32 {
    let name = plain(name);
    if name.starts_with(query) {
        return 3.0;
    }
    let words: Vec<&str> = name
        .split([' ', '-', '_', '.'])
        .filter(|word| !word.is_empty())
        .collect();
    let begins = |term: &str| words.iter().any(|word| word.starts_with(term));
    if begins(query) {
        return 2.0;
    }
    if name.contains(query) {
        return 1.0;
    }
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.len() > 1 && terms.iter().all(|term| begins(term)) {
        return 2.0;
    }
    if terms.iter().all(|term| name.contains(term)) {
        return 1.0;
    }
    let initials: String = words
        .iter()
        .filter_map(|word| word.chars().next())
        .collect();
    if query.len() >= 2 && terms.len() == 1 && words.len() > 1 && initials.starts_with(query) {
        return 2.0;
    }
    let letters = |text: &str| text.chars().collect::<Vec<_>>();
    let close = |term: &str| {
        begins(term)
            || words
                .iter()
                .any(|word| near(&letters(term), &letters(word)))
    };
    if terms.iter().all(|term| close(term)) {
        0.5
    } else {
        0.0
    }
}

/// Something that can be done by its name.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Deed {
    pub id: String,
    pub glyph: &'static str,
    pub name: String,
    /// Other names for it.
    pub also: String,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct FileHit {
    pub name: String,
    pub path: String,
    pub place: String,
    pub folder: bool,
}

/// What there is to be found.
#[derive(Default, Clone, Debug)]
pub(crate) struct Things {
    /// Name and path.
    pub installed: Vec<(String, String)>,
    pub frequent: Vec<(String, String)>,
    /// Window, title and program.
    pub windows: Vec<(isize, String, String)>,
    pub deeds: Vec<Deed>,
    /// Where each app that may well come next is, and how sure it is (0–1).
    pub likely: Vec<(String, f32)>,
    pub loaded: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Hit {
    Answer(Answer),
    Window {
        window: isize,
        name: String,
        path: String,
    },
    App {
        name: String,
        path: String,
        args: Vec<String>,
        icon: Picture,
        pinned: bool,
        folder: bool,
        /// Its first window, when it is open.
        open: Option<isize>,
    },
    Deed(Deed),
    File(FileHit),
    /// What these words ask for.
    Wish(Wish),
    /// A setting, and how it is: it is changed there.
    Tune(&'static Tune, Value),
    /// What was asked for and waits for its hour.
    Planned(Later),
    /// What is written, asked to the Assistant.
    Ask(String),
    /// It is written for them.
    Write(String),
}

impl Hit {
    /// The same app is one, opened or not.
    fn key(&self) -> String {
        match self {
            Self::Answer(_) => String::new(),
            Self::Window { window, .. } => format!("w:{window}"),
            Self::App { path, .. } => path_key(path),
            Self::Deed(deed) => format!("a:{}", deed.id),
            Self::File(file) => path_key(&file.path),
            Self::Ask(_) | Self::Write(_) | Self::Wish(_) | Self::Tune(..) | Self::Planned(_) => {
                String::new()
            }
        }
    }
    fn name(&self) -> &str {
        match self {
            Self::Answer(answer) => &answer.text,
            Self::Window { name, .. } | Self::App { name, .. } => name,
            Self::Deed(deed) => &deed.name,
            Self::File(file) => &file.name,
            Self::Ask(text) | Self::Write(text) => text,
            Self::Wish(_) | Self::Tune(..) | Self::Planned(_) => "",
        }
    }
}

/// What was opened after typing each few letters, the oldest first.
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Picks(Vec<(String, Vec<(String, f32)>)>);

impl Picks {
    /// Twice is a habit: enough to pass a better-looking match; once only
    /// settles a tie.
    fn learned(&self, query: &str, key: &str) -> f32 {
        // Of a long one its beginning is what was learned.
        let query: String = query.chars().take(LETTERS).collect();
        let known = self.0.iter().find(|(own, _)| own == query.trim());
        let times = known.and_then(|(_, all)| all.iter().find(|(own, _)| own == key));
        times.map_or(0.0, |(_, times)| (4.0 + times * 7.0).min(24.0))
    }
    /// Shorter beginnings learn it too.
    pub(crate) fn remember(&mut self, query: &str, key: &str) {
        if query.is_empty() || key.is_empty() || key.starts_with("w:") {
            return;
        }
        let letters: Vec<char> = query.chars().take(LETTERS).collect();
        for many in 1..=letters.len() {
            let part: String = letters[..many].iter().collect();
            let part = part.trim().to_string();
            let old = self.0.iter().position(|(own, _)| *own == part);
            let mut known = old.map(|at| self.0.remove(at).1).unwrap_or_default();
            let more = if many == letters.len() { 1.0 } else { 0.5 };
            for (own, times) in &mut known {
                *times = if own == key {
                    (*times + more).min(6.0)
                } else {
                    *times - 0.5
                };
            }
            if !known.iter().any(|(own, _)| own == key) {
                known.push((key.into(), more));
            }
            known.retain(|(_, times)| *times > 0.0);
            known.sort_by(|a, b| b.1.total_cmp(&a.1));
            known.truncate(PER_QUERY);
            self.0.push((part, known));
        }
        let old = self.0.len().saturating_sub(QUERIES);
        self.0.drain(..old);
    }
}

#[derive(Default)]
pub(crate) struct Hunt {
    pub query: String,
    pub things: Things,
    /// The files that were found for a query.
    pub files: (String, Vec<FileHit>),
    pub picks: Option<Picks>,
    pub hits: Vec<Hit>,
    /// The answer was copied.
    pub copied: bool,
    /// The Assistant can be asked.
    pub asks: bool,
    /// The clock, and the settings as they are.
    pub now: Option<Now>,
    pub settings: Value,
    pub laters: Vec<Later>,
    /// What OpenCode understood of these words, or that they are for a talk.
    pub minded: Option<(String, Option<Wish>)>,
    /// It is being asked now.
    pub thinks: bool,
    /// OpenCode may write here, and what it wrote.
    pub writes: bool,
    pub wrote: Option<Wrote>,
}

impl Hunt {
    pub(crate) fn wants_files(&self, words: &Words) -> bool {
        let letters = self.query.chars().filter(|c| !c.is_whitespace()).count();
        letters >= FILE_LETTERS && answer(&self.query, words).is_none()
    }

    /// Learn what was meant by what is typed.
    pub(crate) fn learn(&mut self, hit: &Hit) {
        let query = plain(self.query.trim());
        if let Some(picks) = &mut self.picks {
            if !hit.key().is_empty() && !matches!(hit, Hit::File(_)) {
                picks.remember(&query, &hit.key());
            }
        }
    }

    pub(crate) fn look(&mut self, pins: &[PinnedApp], words: &Words) {
        let query = self.query.trim();
        let mut hits: Vec<Hit> = answer(query, words).map(Hit::Answer).into_iter().collect();
        let known = self.known(pins, words);
        if query.is_empty() {
            hits.extend(self.laters.iter().cloned().map(Hit::Planned));
        }
        let minded = self.minded.as_ref().filter(|(asked, _)| asked == query);
        let minded = minded.and_then(|(_, wish)| wish.clone());
        let wish = minded.or_else(|| wishes::read(query, &self.now?, &self.openable(pins)));
        // Of a name with an hour in it the app is what is wanted more often.
        let after = matches!(wish, Some(Wish::Task(..))) && !known.is_empty();
        let mut later = Vec::new();
        if let Some(wish) = wish.map(Hit::Wish).filter(|_| hits.is_empty()) {
            if after {
                later.push(wish);
            } else {
                hits.push(wish);
            }
        }
        let tunes = wishes::tunes(query, words).into_iter();
        let tunes = tunes.map(|tune| Hit::Tune(tune, self.settings[tune.key].clone()));
        later.extend(tunes);
        if self.files.0 == query && !query.is_empty() {
            let paths: Vec<String> = known.iter().map(Hit::key).collect();
            let files = self.files.1.iter().cloned().map(Hit::File);
            let files: Vec<Hit> = files.filter(|file| !paths.contains(&file.key())).collect();
            hits.extend(known);
            hits.append(&mut later);
            // They arrive later and go last: nothing moves under the hand.
            hits.extend(files);
        } else {
            hits.extend(known);
            hits.append(&mut later);
        }
        // Several words are a request; one that finds nothing may be another.
        let many = query.split_whitespace().count();
        let letters = query.chars().count();
        let sum = matches!(hits.first(), Some(Hit::Answer(_) | Hit::Wish(_)));
        let asks = many > 2 || (letters > 3 && hits.is_empty() && self.things.loaded);
        if self.asks && asks && !sum {
            hits.push(Hit::Ask(query.into()));
        }
        if self.writes && many > 2 {
            let write = Hit::Write(query.into());
            match writes::begins(query) {
                Some(true) => hits.insert(0, write),
                // "Email to Ana at 8" is a task too, and that goes first.
                Some(false) => hits.insert(usize::from(sum), write),
                None if many > 3 && !sum => hits.push(write),
                None => {}
            }
        }
        self.hits = hits;
    }

    /// The apps that can be opened by their name, those of the dock first.
    pub(crate) fn openable(&self, pins: &[PinnedApp]) -> Vec<(String, String)> {
        fn walk(pins: &[PinnedApp], into: &mut Vec<(String, String)>) {
            for pin in pins {
                walk(&pin.children, into);
                if pin.kind == "app" && !pin.path.is_empty() {
                    into.push((pin.name.clone(), pin.path.clone()));
                }
            }
        }
        let mut all = Vec::new();
        walk(pins, &mut all);
        all.extend(self.things.frequent.iter().cloned());
        all.extend(self.things.installed.iter().cloned());
        all
    }

    /// Apps, windows and deeds. With nothing typed, what is most likely
    /// wanted: what is open, what is on the dock and what is used most.
    fn known(&self, pins: &[PinnedApp], words: &Words) -> Vec<Hit> {
        fn walk<'a>(pins: &'a [PinnedApp], into: &mut Vec<&'a PinnedApp>) {
            for pin in pins {
                match pin.kind.as_str() {
                    "group" => walk(&pin.children, into),
                    "app" | "folder" => into.push(pin),
                    _ => {}
                }
            }
        }
        let query = plain(self.query.trim());
        let query: String = query.chars().take(128).collect();
        let typed = !query.is_empty();
        let likely = self.things.likely.iter();
        let likely: HashMap<String, f32> =
            likely.map(|(path, sure)| (path_key(path), *sure)).collect();
        let mut found: HashMap<String, (f32, usize, Hit)> = HashMap::new();
        let mut order = 0;
        let mut add = |hit: Hit, path: &str, also: &str, bonus: f32| {
            let mut points = 1.0;
            if typed {
                let file = super::pins::name_of_file(path);
                points = score(hit.name(), &query).max(score(&file, &query).min(2.0));
                // "bloquear" for "lock": a whole word begins with it, so two
                // letters do not bring everything up.
                let named = plain(also).split(' ').any(|word| word.starts_with(&query));
                if query.chars().count() > 2 && named {
                    points = points.max(2.0);
                }
            }
            if points <= 0.0 || (path.is_empty() && !matches!(hit, Hit::Deed(_))) {
                return;
            }
            let key = hit.key();
            let learned = match &self.picks {
                Some(picks) if typed => picks.learned(&query, &key),
                _ => 0.0,
            };
            // Of two that are as good, the one that is usual now. It never
            // passes one that answers better what was typed.
            let likely = likely.get(&key).copied().unwrap_or(0.0);
            let total = points * 10.0 + bonus + learned + likely * 0.9;
            order += 1;
            if found.get(&key).is_none_or(|(before, ..)| *before < total) {
                found.insert(key, (total, order, hit));
            }
        };
        let app = |name: &str, path: &str| Hit::App {
            name: name.into(),
            path: path.into(),
            args: Vec::new(),
            icon: Picture::Of(path.into()),
            pinned: false,
            folder: false,
            open: None,
        };
        let mut flat = Vec::new();
        walk(pins, &mut flat);
        for pin in &flat {
            let hit = Hit::App {
                name: name_of(pin, words),
                path: pin.path.clone(),
                args: pin.args.clone(),
                icon: picture(pin),
                pinned: true,
                folder: pin.kind == "folder",
                open: None,
            };
            add(hit, &pin.path, "", 12.0);
        }
        for (at, (name, path)) in self.things.frequent.iter().enumerate() {
            add(app(name, path), path, "", 9.0 - (at as f32 / 2.0).min(6.0));
        }
        let listed: Vec<String> = flat
            .iter()
            .map(|pin| path_key(&pin.path))
            .chain(self.things.frequent.iter().map(|(_, path)| path_key(path)))
            .collect();
        for (window, title, program) in &self.things.windows {
            // With nothing typed, one that is listed goes to that window anyway.
            let known = !typed && listed.contains(&path_key(program));
            if program.is_empty() || title.is_empty() || known {
                continue;
            }
            let hit = Hit::Window {
                window: *window,
                name: title.clone(),
                path: program.clone(),
            };
            add(hit, program, "", if typed { 5.0 } else { 13.0 });
        }
        if typed {
            // One or two letters are someone reaching for an app.
            let bonus = if query.chars().count() < 3 { -8.0 } else { 3.0 };
            for deed in &self.things.deeds {
                add(Hit::Deed(deed.clone()), "", &deed.also, bonus);
            }
            for (name, path) in &self.things.installed {
                add(app(name, path), path, "", 0.0);
            }
        }
        let mut all: Vec<_> = found.into_values().collect();
        all.sort_by(|a, b| {
            let names = || plain(a.2.name()).cmp(&plain(b.2.name()));
            let tie = if typed { names() } else { a.1.cmp(&b.1) };
            b.0.total_cmp(&a.0).then(tie)
        });
        // What is on the dock is not offered again by another of its files.
        let pinned: Vec<String> = all
            .iter()
            .filter(|(.., hit)| matches!(hit, Hit::App { pinned: true, .. }))
            .map(|(.., hit)| plain(hit.name()))
            .collect();
        all.retain(|(.., hit)| {
            !matches!(hit, Hit::App { pinned: false, .. }) || !pinned.contains(&plain(hit.name()))
        });
        all.truncate(MOST);
        let mut hits: Vec<Hit> = all.into_iter().map(|(.., hit)| hit).collect();
        // One that is open carries its first window, to go to it.
        for hit in &mut hits {
            if let Hit::App {
                path,
                open,
                folder: false,
                ..
            } = hit
            {
                let key = path_key(path);
                let window = self
                    .things
                    .windows
                    .iter()
                    .find(|one| path_key(&one.2) == key);
                *open = window.map(|one| one.0);
            }
        }
        hits
    }

    /// A setting: its name, how it is, and what changes it at its side.
    fn tune(
        cells: &mut Vec<Cell>,
        place: [f32; 4],
        (at, tune, value): (usize, &'static Tune, &Value),
        words: &Words,
    ) {
        let [x, y, w, h] = place;
        let look = Look::Hit {
            face: None,
            glyph: Some("sliders"),
            kind: String::new(),
        };
        let row = Cell::new(place, look, words.get(tune.label));
        cells.push(row.does(Act::Result(at)).chosen(at == 0));
        let end = x + w - 10.0;
        let act = |by: i64| Act::Tune(tune.key, tune.step(value, by));
        match tune.kind {
            wishes::Kind::Flag => {
                let at = [end - 40.0, y + (h - 22.0) / 2.0, 40.0, 22.0];
                let mut switch = Cell::new(at, Look::Switch, words.get(tune.label));
                switch.on = Some(tune.on(value));
                cells.push(switch.does(act(1)));
            }
            wishes::Kind::Number(..) => {
                let side = 28.0;
                let top = y + (h - side) / 2.0;
                let says = Look::Words {
                    size: 13.0,
                    bold: true,
                    quiet: false,
                    middle: true,
                };
                let more = Cell::new([end - side, top, side, side], Look::Icon("plus"), "+");
                let told = [end - side - 66.0, top, 66.0, side];
                let less = [end - side * 2.0 - 66.0, top, side, side];
                cells.push(Cell::new(told, says, tune.told(value)));
                let named = |sign: &str| format!("{} {sign}", words.get(tune.label));
                let less = Cell::new(less, Look::Icon("minus"), named("−"));
                cells.push(less.does(act(-1)));
                let more = Cell {
                    name: named("+"),
                    ..more
                };
                cells.push(more.does(act(1)));
            }
        }
    }

    pub(crate) fn sheet(
        &self,
        words: &Words,
        switches: bool,
        tallest: f32,
        measure: &dyn Fn(&str, f32, i32) -> f32,
    ) -> Sheet {
        let mut cells = Vec::new();
        let title = words.get("launcher.title");
        let field = [PAD, PAD, INNER - 38.0, 34.0];
        cells.push(Cell::new(field, Look::Field, words.get("launcher.placeholder")).stays());
        let close = [WIDE - PAD - 32.0, PAD + 1.0, 32.0, 32.0];
        let close = Cell::new(close, Look::Icon("x"), words.get("stack.close"));
        cells.push(close.does(Act::Close).stays());
        let top = 56.0;
        let mut y = top;
        let query = self.query.trim();
        let wrote = self.wrote.as_ref();
        if self.hits.is_empty() && wrote.is_none() {
            let key = match (query.is_empty(), self.things.loaded) {
                (true, _) => "launcher.empty",
                (false, true) => "add.none",
                (false, false) => "overhaul.loading",
            };
            let look = Look::Words {
                size: 12.5,
                bold: false,
                quiet: true,
                middle: true,
            };
            if key == "add.none" {
                let bed = [PAD + (INNER - 64.0) / 2.0, y + 4.0, 64.0, 64.0];
                cells.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
                y += 54.0;
            }
            cells.push(Cell::new([PAD, y, INNER, 48.0], look, words.get(key)));
            y += 52.0;
        }
        let mut section = "";
        if let Some(wrote) = wrote {
            y = wrote.cells(&mut cells, y, (self.copied, words), measure);
        }
        let hits = self.hits.iter().enumerate();
        for (at, hit) in hits.filter(|_| wrote.is_none()) {
            let under = match hit {
                Hit::Window { .. } => "launcher.sectionOpen",
                Hit::App { pinned: true, .. } => "launcher.sectionPinned",
                Hit::App { .. } => "launcher.sectionFrequent",
                Hit::File(_) => "launcher.sectionFiles",
                Hit::Planned(_) => "wish.planned",
                Hit::Wish(_)
                    if self
                        .minded
                        .as_ref()
                        .is_some_and(|(asked, _)| asked == query) =>
                {
                    "wish.understood"
                }
                _ => "",
            };
            let heads = query.is_empty() || matches!(hit, Hit::File(_) | Hit::Wish(_));
            if heads && !under.is_empty() && under != section {
                section = under;
                let place = [PAD + 8.0, y, INNER - 16.0, 26.0];
                cells.push(Cell::new(place, Look::Label, words.get(under)));
                y += 26.0;
            }
            let tall = if matches!(hit, Hit::Answer(_)) {
                52.0
            } else {
                40.0
            };
            let place = [PAD - 4.0, y, INNER + 8.0, tall];
            if let Hit::Tune(tune, value) = hit {
                Self::tune(&mut cells, place, (at, tune, value), words);
                y += tall;
                continue;
            }
            let row = |glyph, name: String, kind: &str| {
                let look = Look::Hit {
                    face: None,
                    glyph: Some(glyph),
                    kind: words.get(kind).into(),
                };
                Cell::new(place, look, name)
            };
            let clock = self.now.unwrap_or_default();
            let cell = match hit {
                Hit::Wish(wish) => {
                    let (glyph, name, detail) = wish.told(words, &clock);
                    row(glyph, name, wish.verb()).says(detail)
                }
                Hit::Planned(later) => {
                    let (glyph, name) = later.does.told(words);
                    let when = wishes::when(later.at, &clock, words);
                    row(glyph, name, "wish.cancel").says(when)
                }
                Hit::Ask(_) if self.thinks => {
                    row("sparkles", words.get("wish.thinks").into(), "launcher.ask")
                }
                Hit::Answer(answer) => {
                    let key = if self.copied {
                        "launcher.copied"
                    } else {
                        "launcher.copy"
                    };
                    let look = Look::Answer(format!("{} =", answer.from), words.get(key).into());
                    Cell::new(place, look, answer.text.as_str())
                }
                hit => {
                    let (face, kind) = match hit {
                        Hit::Window { path, .. } => (
                            Some((Picture::Of(path.clone()), stand(hit.name(), path, "app"))),
                            "launcher.switch",
                        ),
                        Hit::App {
                            path,
                            icon,
                            folder,
                            open,
                            ..
                        } => {
                            let kind = if *folder { "folder" } else { "app" };
                            let says = match (open, folder) {
                                (Some(_), _) if switches => "launcher.switch",
                                (_, true) => "launcher.folder",
                                _ => "launcher.open",
                            };
                            (Some((icon.clone(), stand(hit.name(), path, kind))), says)
                        }
                        Hit::File(file) => {
                            let picture = if file.folder {
                                Picture::Of(file.path.clone())
                            } else {
                                Picture::Thumb(file.path.clone(), false)
                            };
                            let kind = if file.folder { "folder" } else { "file" };
                            let stand = stand(&file.name, &file.path, kind);
                            let says = if file.folder {
                                "launcher.folder"
                            } else {
                                "launcher.open"
                            };
                            (Some((picture, stand)), says)
                        }
                        Hit::Ask(_) => (None, "launcher.ask"),
                        Hit::Write(_) => (None, "write.does"),
                        _ => (None, "refine.actions"),
                    };
                    let glyph = match hit {
                        Hit::Deed(deed) => Some(deed.glyph),
                        Hit::Ask(_) => Some("sparkles"),
                        Hit::Write(_) => Some("pencil"),
                        _ => None,
                    };
                    let look = Look::Hit {
                        face,
                        glyph,
                        kind: words.get(kind).into(),
                    };
                    let place_of = match hit {
                        Hit::File(file) => file.place.as_str(),
                        Hit::Write(_) => words.get("write.hint"),
                        _ => "",
                    };
                    Cell::new(place, look, hit.name()).says(place_of)
                }
            };
            // Return takes the first.
            cells.push(cell.does(Act::Result(at)).chosen(at == 0));
            y += tall;
        }
        let long = y - top;
        let foot = 30.0;
        let tall = (top + long + foot + 4.0).min(tallest.min(460.0));
        let line = [0.0, tall - foot, WIDE, 1.0];
        cells.push(Cell::new(line, Look::Line, "").stays());
        let hint = Look::Words {
            size: 11.0,
            bold: false,
            quiet: true,
            middle: false,
        };
        let place = [PAD + 6.0, tall - foot + 1.0, INNER - 12.0, foot - 2.0];
        let says = match wrote {
            Some(_) => "write.sends",
            None => "launcher.hint",
        };
        cells.push(Cell::new(place, hint, words.get(says)).stays());
        Sheet {
            title: title.into(),
            size: [WIDE, tall],
            cells,
            view: [top, tall - top - foot],
            long: long + 4.0,
            field: Some(Field::new(&self.query, 256)),
            hint: words.get("launcher.placeholder").into(),
            tint: None,
            letters: false,
            tone: None,
            joint: Default::default(),
            comes: super::sheet::Comes::Settles,
            // With each letter it is another list, and it is there at once.
            place: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;
    use serde_json::json;

    fn pins() -> Vec<PinnedApp> {
        serde_json::from_value(json!([
            { "id": "f", "kind": "app", "name": "Firefox", "path": "C:/Apps/firefox.exe" },
            { "id": "g", "kind": "group", "name": "Work", "children": [{ "id": "s", "kind": "app", "name": "Slack", "path": "C:/Apps/slack.exe" }] },
            { "id": "p", "kind": "folder", "name": "Projects", "path": "C:/Users/me/Projects" },
            { "id": "w", "name": "", "kind": "widget", "widget": "clock" }
        ]))
        .unwrap()
    }
    fn hunt(query: &str) -> Hunt {
        let two = |a: &str, b: &str| (a.to_string(), b.to_string());
        Hunt {
            query: query.into(),
            things: Things {
                installed: vec![
                    two("Firefox", "c:\\apps\\firefox.exe"),
                    two("Figma", "C:/Apps/figma.exe"),
                ],
                windows: vec![(42, "Inbox - Firefox".into(), "C:/Apps/firefox.exe".into())],
                deeds: vec![Deed {
                    id: "lock".into(),
                    glyph: "lock",
                    name: "Lock the PC".into(),
                    also: "bloquear pantalla".into(),
                }],
                ..Default::default()
            },
            ..Default::default()
        }
    }
    fn names(hunt: &mut Hunt, pins: &[PinnedApp]) -> Vec<String> {
        hunt.look(pins, words("en"));
        hunt.hits.iter().map(|hit| hit.name().to_string()).collect()
    }

    #[test]
    fn who_orders_a_text_gets_it_first_and_who_names_a_task_gets_the_task() {
        let first = |query: &str, writes: bool| {
            let mut one = hunt(query);
            one.now = Some(super::super::words::tests::NOW);
            one.writes = writes;
            one.look(&[], words("es"));
            one.hits
        };
        let says = "responde que sí, pero mejor el jueves";
        assert!(matches!(first(says, true)[0], Hit::Write(_)));
        assert!(!first(says, false)
            .iter()
            .any(|hit| matches!(hit, Hit::Write(_))));
        let both = first("correo a Ana a las 8", true);
        assert!(matches!(both[0], Hit::Wish(Wish::Task(..))) && matches!(both[1], Hit::Write(_)));
        assert!(!first("abre firefox", true)
            .iter()
            .any(|hit| matches!(hit, Hit::Write(_))));
    }

    #[test]
    fn with_nothing_typed_it_offers_what_is_likely() {
        let mut empty = hunt("");
        empty.things.frequent = vec![("Code".into(), "C:/Apps/code.exe".into())];
        assert_eq!(
            names(&mut empty, &pins()),
            ["Firefox", "Slack", "Projects", "Code"]
        );
        empty
            .things
            .windows
            .push((7, "Report".into(), "C:/viewer.exe".into()));
        assert_eq!(
            names(&mut empty, &pins())[0],
            "Report",
            "what is open leads"
        );
    }

    #[test]
    fn what_is_typed_finds_each_app_once_with_its_window() {
        let mut fire = hunt("fir");
        assert_eq!(names(&mut fire, &pins()), ["Firefox", "Inbox - Firefox"]);
        assert!(matches!(
            fire.hits[0],
            Hit::App {
                open: Some(42),
                pinned: true,
                ..
            }
        ));
        assert_eq!(
            names(&mut hunt("frefox"), &pins())[0],
            "Firefox",
            "a letter short"
        );
        assert_eq!(names(&mut hunt("bloq"), &pins()), ["Lock the PC"]);
        assert!(names(&mut hunt("2+2"), &pins())[0] == "4");
    }

    #[test]
    fn several_words_can_be_asked_and_go_last() {
        let asked = |query: &str, asks: bool| {
            let mut one = hunt(query);
            (one.asks, one.things.loaded) = (asks, true);
            names(&mut one, &pins());
            matches!(one.hits.last(), Some(Hit::Ask(text)) if text == query)
        };
        assert!(asked("put my games together", true));
        assert!(!asked("put my games together", false), "with no key");
        assert!(asked("zzzqqq", true), "nothing else is called that");
        assert!(!asked("firefox", true) && !asked("2 + 2 + 3", true));
        let mut one = hunt("firefox in the dark");
        one.asks = true;
        names(&mut one, &pins());
        assert!(matches!(one.hits.last(), Some(Hit::Ask(_))));
    }

    #[test]
    fn of_two_that_are_as_good_the_usual_one_now_is_first() {
        let mut hunt = hunt("fi");
        let order = names(&mut hunt, &pins());
        let (first, second) = (order[0].clone(), order[1].clone());
        let path = |hunt: &Hunt, name: &str| {
            let hit = hunt.hits.iter().find(|hit| hit.name() == name).unwrap();
            hit.key()
        };
        let usual = path(&hunt, &second);
        hunt.things.likely = vec![(usual, 1.0)];
        let after = names(&mut hunt, &pins());
        // It settles a tie and no more: one that is better stays first.
        let place = |all: &[String], name: &str| all.iter().position(|one| one == name);
        assert!(place(&after, &second) <= place(&order, &second));
        assert!(after.contains(&first));
        hunt.query = "firefox".into();
        assert_eq!(names(&mut hunt, &pins())[0], "Firefox");
    }

    #[test]
    fn it_learns_what_a_few_letters_mean() {
        let mut hunt = hunt("fi");
        hunt.picks = Some(Picks::default());
        assert_eq!(names(&mut hunt, &pins())[0], "Firefox");
        let figma = hunt
            .hits
            .iter()
            .find(|hit| hit.name() == "Figma")
            .unwrap()
            .clone();
        for _ in 0..3 {
            hunt.learn(&figma);
        }
        assert_eq!(names(&mut hunt, &pins())[0], "Figma");
        hunt.query = "f".into();
        assert_eq!(names(&mut hunt, &pins())[0], "Figma", "its beginning too");
        let mut many = Picks::default();
        for at in 0..400 {
            many.remember(&format!("{at:03}"), "x");
        }
        assert!(many.0.len() <= QUERIES);
    }

    #[test]
    fn what_is_asked_for_goes_first_and_a_setting_is_changed_there() {
        let now = Now {
            year: 2026,
            month: 12,
            day: 27,
            hour: 16,
            minute: 20,
            ms: 1_798_388_400_000,
            ..Default::default()
        };
        let looked = |query: &str| {
            let mut one = hunt(query);
            (one.now, one.asks, one.things.loaded) = (Some(now), true, true);
            one.settings = json!({ "iconSize": 56 });
            one.look(&pins(), words("en"));
            one
        };
        let mute = looked("mute in 20 min");
        assert!(
            matches!(&mute.hits[..], [Hit::Wish(Wish::At(..))]),
            "{:?}",
            mute.hits
        );
        let open = looked("open slack at 9pm");
        assert!(
            matches!(&open.hits[0], Hit::Wish(Wish::At(wishes::Does::Open(name, _), _)) if name == "Slack")
        );
        // An app that is called that is what is wanted: the task is after it.
        let both = looked("firefox at 8");
        assert!(
            matches!(both.hits.last(), Some(Hit::Wish(Wish::Task(..)))) || both.hits.len() == 1
        );
        let size = looked("icon size");
        let Some(Hit::Tune(tune, value)) =
            size.hits.iter().find(|hit| matches!(hit, Hit::Tune(..)))
        else {
            panic!("{:?}", size.hits);
        };
        assert_eq!((tune.key, value), ("iconSize", &json!(56)));
        let sheet = size.sheet(words("en"), true, 600.0, &|text, size, _| {
            text.len() as f32 * size * 0.5
        });
        let acts: Vec<&Act> = sheet
            .cells
            .iter()
            .filter_map(|cell| cell.act.as_ref())
            .collect();
        assert!(
            acts.contains(&&Act::Tune("iconSize", json!(60)))
                && acts.contains(&&Act::Tune("iconSize", json!(52)))
        );
        for cell in &sheet.cells {
            assert!(
                cell.at[0] >= 0.0 && cell.at[0] + cell.at[2] <= WIDE,
                "{cell:?}"
            );
        }
        // What waits for its hour is there with nothing typed.
        let mut empty = looked("");
        empty.laters = vec![Later {
            id: 7,
            at: now.ms + 60_000,
            does: wishes::Does::Lock,
            warned: false,
        }];
        empty.look(&pins(), words("en"));
        assert!(matches!(empty.hits[0], Hit::Planned(_)));
        assert!(empty
            .sheet(words("en"), true, 600.0, &|text, size, _| text.len() as f32
                * size
                * 0.5)
            .cells
            .iter()
            .any(|cell| cell.name == "Planned"));
        // What OpenCode understood is one of the same, and only of those words.
        let mut asked = looked("make it quiet when I finish work");
        assert!(matches!(asked.hits.last(), Some(Hit::Ask(_))));
        asked.minded = Some((asked.query.clone(), Some(Wish::Volume(10))));
        asked.look(&pins(), words("en"));
        assert!(matches!(&asked.hits[..], [Hit::Wish(Wish::Volume(10)), ..]));
    }

    #[test]
    fn files_go_last_and_only_for_what_was_asked() {
        let mut hunt = hunt("fig");
        let file = |name: &str| FileHit {
            name: name.into(),
            path: format!("C:/{name}"),
            place: "Documents".into(),
            folder: false,
        };
        hunt.files = ("fig".into(), vec![file("figures.xlsx")]);
        assert_eq!(names(&mut hunt, &pins()), ["Figma", "figures.xlsx"]);
        let sheet = hunt.sheet(words("en"), true, 600.0, &|text, size, _| {
            text.len() as f32 * size * 0.5
        });
        assert!(sheet.cells.iter().any(|cell| cell.name == "Files"));
        hunt.query = "figm".into();
        assert_eq!(names(&mut hunt, &pins()), ["Figma"]);
    }
}
