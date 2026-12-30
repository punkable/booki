//! Settings, drawn by Rust: which page is open, what is looked for and the
//! frame around the pages. What each page has is in `pages.rs`; the window
//! and what its controls do, in `prefs_stage.rs`.
pub(crate) mod apps;
pub(crate) mod ask;
pub(crate) mod build;
pub(crate) mod carry;
pub(crate) mod home;
mod keys;
pub(crate) mod look;
pub(crate) mod mind;
mod pages;
pub(crate) mod parts;
pub(crate) mod profiles;
pub(crate) mod rules;
pub(crate) mod start;
mod strip;
mod studio;
pub(crate) mod themes;
pub(crate) mod told;
pub(crate) mod tools;
pub(crate) mod update;
pub(crate) mod widgets;

use super::field::Field;
use super::sheet::{Act, Cell, Kind, Look, Sheet};
use super::skin::World;
use super::tiles::Around;
use super::words::{Now, Words};
use crate::colour::{parse, Rgb};
use crate::config::PinnedApp;
pub(crate) use crate::util::plain;
use build::{words as text, Build, Measure};
#[cfg_attr(not(windows), allow(unused_imports))]
pub(crate) use keys::accelerator;
use keys::spoken;
#[cfg_attr(not(windows), allow(unused_imports))]
pub(crate) use pages::coin;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::OnceLock;
pub(crate) use update::Update;

/// What a control of Settings does.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Pref {
    Go(&'static str),
    /// Keep this value, at its place inside the settings.
    Set(&'static str, Value),
    /// A theme: all that it changes, and its name.
    Wear(Value, String),
    /// Dragged along: from, to and by how much.
    Slide(&'static str, [f32; 3]),
    /// Fold a part away, or open it.
    Fold(&'static str),
    /// Write in this field.
    Write(&'static str),
    /// Listen for a shortcut, or keep none.
    Keys(&'static str),
    NoKeys(&'static str),
    /// Something else, by its name, and about what.
    Do(&'static str, String),
    /// A setting that was looked for.
    Found(String, &'static str),
}

/// A screen of this PC.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Screen {
    pub index: i32,
    pub name: String,
    pub size: [u32; 2],
    pub primary: bool,
}
/// A program that has a window, for the lists of apps.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Program {
    pub id: String,
    pub name: String,
    pub path: String,
}

/// What Windows says, once it does.
#[derive(Default)]
pub(crate) struct Facts {
    pub autostart: Option<bool>,
    pub screens: Vec<Screen>,
    pub programs: Vec<Program>,
    /// Shortcuts another program has.
    pub taken: Vec<String>,
    pub version: String,
    pub update: Update,
    /// When it was looked for last, in milliseconds; 0: not yet.
    pub looked: i64,
    /// What Booki did by itself, and what it has learned.
    pub deeds: Option<Vec<told::Deed>>,
    pub learned: told::Learned,
    /// Whether Windows lets it hear other apps, and those that speak.
    pub access: Option<String>,
    pub senders: Vec<Program>,
    /// Cities that were found: their name and where they are.
    pub cities: Vec<(String, String)>,
    /// The apps of this PC, and the pins whose file is gone.
    pub shelf: Option<Shelf>,
    pub missing: HashSet<String>,
    pub ideas: Vec<home::Idea>,
    /// What OpenCode would be told to think of some more; whether it is
    /// thinking, and what it came to.
    pub summary: Option<crate::rhythms::Summary>,
    pub thinking: bool,
    pub thought: Option<&'static str>,
    /// What of the dock is used the most, on how many days, and how many are
    /// known; 0: too few.
    pub most: Option<Most>,
    pub weight: Option<crate::metrics::AppUsage>,
    /// What it took before this window was open, in megabytes.
    pub rest: Option<u64>,
    pub profiles: Option<Vec<profiles::Profile>>,
    /// The profiles of the lights, with OpenRGB; and a mouse whose speed can be
    /// told, with OpenLogi.
    pub lights: Option<Vec<String>>,
    pub mice: bool,
    pub copy: crate::keeper::How,
    /// Profiles that were deleted: what brings them back, and their name.
    pub deleted: Vec<(String, String)>,
    /// Programs of others, those at work, and what went wrong with one.
    /// None: it is not known yet what there is.
    pub tools: Option<Vec<tools::Tool>>,
    pub camera_models: Option<Vec<String>>,
    pub endpoints: Vec<(String, String, String)>,
    pub levels: [u16; 2],
    pub busy: Vec<String>,
    pub trouble: Vec<(String, String)>,
    /// The settings could not be read: what happened, and whether nothing is
    /// saved until someone chooses.
    pub recovery: Option<(String, bool)>,
    /// What was copied could not be kept.
    pub clip_failed: bool,
}

/// Apps by their name and path, with the days they were used on; and how many
/// days are known.
pub(crate) type Most = (Vec<(String, String, usize)>, usize);

/// The apps of this PC, and what each path opens.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Shelf {
    pub apps: Vec<apps::Offer>,
    pub keys: std::collections::HashMap<String, String>,
    /// How many days Booki has seen; 0: too few.
    pub known: usize,
    /// The person's own folders: which one, and where it is.
    pub folders: Vec<(String, String)>,
}

pub(crate) struct Prefs {
    /// How much of the window is under the dock, at its end.
    pub under: f32,
    pub page: &'static str,
    /// The parts that are not folded away.
    pub open: HashSet<&'static str>,
    /// The field that is written in: "search", or one of the page.
    pub writing: &'static str,
    pub written: String,
    /// The shortcut that is being listened for.
    pub listens: Option<&'static str>,
    /// The settings were put back as they came, and it can be undone.
    pub undoes: bool,
    /// What was pressed once and has to be pressed again.
    pub armed: Option<&'static str>,
    pub facts: Facts,
    /// What was just done, or did not go well.
    pub told: Option<(u8, String)>,
    /// The setting that was looked for, until it was brought into sight.
    pub sought: Option<String>,
    /// What is worn while the hand is on it, and its name.
    pub trying: Option<(Value, String)>,
    /// Something that moves is seen in the viewer now.
    pub shows: bool,
    /// What was changed last in Appearance.
    pub changed: Option<look::Changed>,
    /// How it looked before another theme was put on.
    pub before: Option<Value>,
    /// A colour of one's own is being made; the last one, and its hue.
    pub making: bool,
    pub mine: String,
    pub hue: f32,
    /// The pin whose own page is open, or one that is not on the dock yet.
    pub pin: Option<String>,
    pub draft: Option<PinnedApp>,
    /// Several pins at once, and the group that is open.
    pub chosen: Vec<String>,
    pub opened: Option<String>,
    /// The group that the next one is added to, and which list is seen.
    pub aims: Option<String>,
    pub list: &'static str,
    /// How many changes of the dock can be taken back.
    pub steps: usize,
    /// A shortcut that could not be given: to which pin, why and which.
    pub refused: Option<(String, String, String)>,
    /// What each version brought is open.
    pub news: bool,
    /// First steps were sent away; which tip is told.
    pub setup_seen: bool,
    /// Which of the first steps.
    pub step: usize,
    /// The menu that is being changed.
    pub kind: &'static str,
    /// What the dock is seen with: nothing, a window or all the screen taken;
    /// and which news the notch is seen with.
    pub at_what: u8,
    pub heard: String,
    /// The profile that is being named.
    pub about: String,
    pub review: Option<profiles::Review>,
    /// The rule that is open, whether what was said is being understood, and
    /// why it was not.
    pub rule: Option<String>,
    pub rule_thinks: bool,
    pub rule_wrong: Option<String>,
    /// Something waits for a yes: installing one of the plugins, or "far".
    pub asks: Option<String>,
    pub talk: ask::Talk,
    pub carry: carry::Carry,
    /// The password of the automatic copy, while it is written.
    pub copy_word: String,
}

impl Prefs {
    /// The pin whose name is written: of its own page, or picked on the dock.
    pub(crate) fn subject(&self) -> Option<&str> {
        let picked = self.opened.as_deref().filter(|_| self.page == "apps");
        self.pin.as_deref().or(picked)
    }
}

/// What the pages need to see of the rest.
#[derive(Clone, Copy)]
pub(crate) struct Eyes<'a> {
    pub world: &'a World,
    pub around: &'a Around,
    pub now: Now,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            page: "home",
            under: 0.0,
            open: HashSet::new(),
            writing: "search",
            written: String::new(),
            listens: None,
            armed: None,
            undoes: false,
            facts: Facts::default(),
            told: None,
            sought: None,
            trying: None,
            shows: false,
            changed: None,
            before: None,
            making: false,
            mine: String::new(),
            hue: 0.0,
            pin: None,
            draft: None,
            chosen: Vec::new(),
            opened: None,
            aims: None,
            list: "",
            steps: 0,
            refused: None,
            news: false,
            setup_seen: false,
            step: 0,
            kind: "app",
            at_what: 1,
            heard: "notchLive.song".into(),
            about: String::new(),
            review: None,
            rule: None,
            rule_thinks: false,
            rule_wrong: None,
            asks: None,
            talk: ask::Talk::default(),
            carry: carry::Carry::default(),
            copy_word: String::new(),
        }
    }
}

/// A page: what it is called by, its name, its glyph and its colour.
pub(crate) type Page = (&'static str, &'static str, &'static str, &'static str);
const GROUPS: [(&str, &[Page]); 4] = [
    ("", &[("home", "overhaul.home", "home", "#c8763a")]),
    (
        "nav.yours",
        &[
            ("apps", "overhaul.appsFolders", "grid", "#2f74d0"),
            ("dock", "tab.dock", "dock", "#0c8387"),
            ("notch", "notch.section", "notch", "#5b61c4"),
            ("appearance", "tab.appearance", "palette", "#c2487f"),
            ("profiles", "tab.profiles", "copy", "#2c7a9c"),
        ],
    ),
    (
        "nav.helps",
        &[
            ("mind", "mind.page", "sparkles", "#a97a08"),
            ("assistant", "assist.title", "lib:chat", "#8a55c8"),
            ("rules", "rules.title", "zap", "#c06a2a"),
            ("plugins", "plugins.title", "plugins", "#3a8a4d"),
            ("pulso", "w.pulso", "pulso-pulso", "#2e5549"),
            ("estudio", "pulso.editor", "pulso-estudio", "#353343"),
        ],
    ),
    (
        "nav.booki",
        &[
            ("updates", "updates.title", "refresh", "#4a7f86"),
            ("system", "overhaul.system", "settings", "#66707d"),
        ],
    ),
];
/// Pages that hang from another one, and are not in the list at the side.
const UNDER: [(&str, Page); 7] = [
    ("home", ("parts", "parts.title", "grid", "#5b61c4")),
    ("parts", ("menus", "menus.title", "list", "#0c8387")),
    ("home", ("start", "start.title", "sparkles", "#c8763a")),
    ("home", ("activity", "activity.title", "clock", "#cf6a1c")),
    ("apps", ("widgets", "tab.widgets", "widgets", "#7b5cc9")),
    (
        "assistant",
        ("learning", "learn.title", "lightbulb", "#a97a08"),
    ),
    ("system", ("about", "ab.title", "info", "#a8683a")),
];
/// The page another one hangs from.
pub(crate) fn over(page: &str) -> Option<&'static Page> {
    let (parent, _) = UNDER.iter().find(|(_, (id, ..))| *id == page)?;
    all_pages().find(|(id, ..)| id == parent)
}

fn all_pages() -> impl Iterator<Item = &'static Page> {
    let under = UNDER.iter().map(|(_, page)| page);
    GROUPS
        .iter()
        .flat_map(|(_, pages)| pages.iter())
        .chain(under)
}
/// The page a name stands for now; older builds had others.
pub(crate) fn page_of(name: &str) -> Option<&'static str> {
    let name = match name {
        "pulse" | "estudio" if crate::pulse::AVAILABLE => "pulso",
        "autohide" => "dock",
        "general" | "shortcuts" => "system",
        "faq" => "about",
        "notices" => "notch",
        "clipboard" => "widgets",
        "apps:add" => "apps",
        name if name.starts_with("menus:") => "menus",
        name if name.starts_with("widget:") || name == "widgets:add" => "widgets",
        name => name,
    };
    all_pages().find(|(id, ..)| *id == name).map(|(id, ..)| *id)
}
/// What a page is called.
pub(crate) fn title_of(page: &str) -> Option<&'static str> {
    let mut all = all_pages();
    all.find(|(id, ..)| *id == page).map(|(_, name, ..)| *name)
}
pub(crate) fn hue(page: &str) -> Rgb {
    let found = all_pages().find(|(id, ..)| *id == page);
    found
        .and_then(|(.., hue)| parse(hue))
        .unwrap_or([102, 112, 125])
}

/// What can be looked for: its text, its page and more words for it.
#[derive(serde::Deserialize)]
struct Sought {
    index: Vec<(String, String, String)>,
    parents: std::collections::HashMap<String, String>,
}
fn sought() -> &'static Sought {
    static ALL: OnceLock<Sought> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str(include_str!("../search.json")).expect("the search is well written")
    })
}

/// How well the letters of a word are in a text, in their order.
fn loosely(text: &str, term: &str) -> i32 {
    let mut rest = text.char_indices();
    let mut gaps = 0;
    for letter in term.chars() {
        let mut gone = 0;
        loop {
            match rest.next() {
                Some((_, c)) if c == letter => break,
                Some(_) => gone += 1,
                None => return 0,
            }
        }
        gaps += gone;
    }
    (22 - gaps).max(1)
}

/// The settings a query is about, the likeliest first: name and page.
pub(crate) fn find(query: &str, words: &Words) -> Vec<(String, &'static str)> {
    let query = plain(query);
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(i32, &str, &'static str)> = Vec::new();
    // Pulse belongs to Booki even when the third-party catalogue is hidden.
    if crate::pulse::AVAILABLE {
        let aliases = plain(&format!(
            "pulse pulso whatsapp webcam usb camera camara kamera microphone microfono mikrofon \
             blur desenfoque fondo ruido broadcast {} {}",
            words.get("pulse.lab"),
            words.get("pulse.welcome")
        ));
        if terms
            .iter()
            .all(|term| aliases.split_whitespace().any(|s| s.starts_with(term)))
        {
            found.push((
                if query == "pulse" || query == "pulso" {
                    400
                } else {
                    120
                },
                "Pulse",
                "pulso",
            ));
        }
    }
    for (key, page, more) in &sought().index {
        let Some((id, title, ..)) = all_pages().find(|(id, ..)| id == page) else {
            continue;
        };
        let label = words.get(key);
        let bare = plain(label);
        let whole = format!("{bare} {} {}", plain(words.get(title)), plain(more));
        let mut score = match () {
            () if bare == query => 200,
            () if bare.starts_with(&query) => 140,
            () => 0,
        };
        let every = terms.iter().all(|term| {
            let one = match whole.find(term) {
                Some(at) => 70 - (at as i32).min(45),
                // A slip is forgiven in the name only.
                None if term.len() > 2 => loosely(&bare, term),
                None => 0,
            };
            score += one;
            one > 0
        });
        if every {
            found.push((score, label, id));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    found.truncate(8);
    let found = found.into_iter();
    found
        .map(|(_, label, page)| (label.to_string(), page))
        .collect()
}

/// Settings that only show under another one: where to go instead.
fn parent(label: &str, words: &Words) -> Option<String> {
    let found = sought().parents.iter();
    let mut found = found.filter(|(key, _)| words.get(key) == label);
    found
        .next()
        .map(|(_, parent)| words.get(parent).to_string())
}

/// Pages of parts that say something each by itself.
const COLUMNS: [&str; 10] = [
    "home",
    "dock",
    "notch",
    "appearance",
    "profiles",
    "notices",
    "learning",
    "plugins",
    "system",
    "about",
];

pub(crate) const SIDE: f32 = 236.0;
/// The least it can be, in units.
pub(crate) const LEAST: [f32; 2] = [720.0, 560.0];

impl Prefs {
    /// All of it, in a window of this size, and how far down what was looked
    /// for is.
    pub(crate) fn sheet(
        &self,
        size: [f32; 2],
        (now, words, eyes): (&Value, &Words, Eyes),
        measure: Measure,
    ) -> (Sheet, Option<f32>) {
        // The dock may be over the end of it.
        let [w, h] = [size[0], size[1] - self.under];
        let room = w - SIDE;
        // A line longer than this is lost by the eye: with more room there are
        // two columns, or more things beside each other.
        let all = (room - 56.0).min(1240.0);
        let two = all >= 1040.0 && COLUMNS.contains(&self.page) && self.pin.is_none();
        let wide = match self.page {
            _ if two => all,
            "apps" | "widgets" | "assistant" if self.pin.is_none() => all,
            _ => all.min(760.0),
        };
        let x = SIDE + ((room - all) / 2.0).max(20.0);
        let mut page = Build::new([x, 26.0, wide], (words, now, self), (measure, eyes));
        page.column = two.then_some((wide - build::GAP) / 2.0);
        page.high = h;
        if let Some((kind, blocked)) = &self.facts.recovery {
            let _ = kind;
            let (says, more, act, what) = if *blocked {
                let sure = self.armed == Some("fresh");
                let act = if sure {
                    "integral.startFreshConfirm"
                } else {
                    "integral.startFresh"
                };
                (
                    "integral.recoveryBlocked",
                    "integral.recoveryKeep",
                    act,
                    "fresh",
                )
            } else {
                (
                    "integral.recoveryRestored",
                    "integral.recoveryBackup",
                    "w.done",
                    "recovered",
                )
            };
            let says = format!("{} {}", words.get(says), words.get(more));
            let act = (words.get(act), Act::Pref(Pref::Do(what, String::new())));
            page.notice(2, &says, Some(act));
        }
        if let Some((tone, says)) = &self.told {
            let says = says.clone();
            page.notice(*tone, &says, None);
        }
        pages::page(&mut page);
        page.end("");
        page.settle();
        let (head, foot) = (page.head, page.foot);
        let long = page.y + 20.0 - head;
        let place = |label: &str| {
            let found = page.places.iter().find(|(name, _)| name == label);
            found.map(|(_, y)| *y - head)
        };
        let mut wanted = self.sought.clone();
        let mut there = None;
        for _ in 0..3 {
            let Some(label) = &wanted else { break };
            there = place(label);
            if there.is_some() {
                break;
            }
            wanted = parent(label, words);
        }
        let mut cells = page.cells;
        let field = cells.iter().find(|cell| cell.writes());
        let cells_hint = field.map_or(String::new(), |cell| cell.name.clone());
        let mut hidden = parts::hidden(&now["parts"]);
        if crate::pulse::AVAILABLE {
            hidden.push("estudio");
        } else {
            for page in ["pulso", "estudio"] {
                if now["mediaTools"][page] != true || hidden.contains(&"plugins") {
                    hidden.push(page);
                }
            }
        }
        self.side(&mut cells, h, (words, &hidden));
        let sheet = Sheet {
            title: words.get("m.settings").trim_end_matches('…').into(),
            size,
            cells,
            view: [head, h - head - foot],
            long,
            field: Some(match self.writing {
                "key" | "carry.word" | "copy.word" => Field::new(&self.written, 400).hidden(),
                "ask" | "agenda" => Field::new(&self.written, 2000),
                _ => Field::new(&self.written, 200),
            }),
            hint: match self.writing {
                "search" => words.get("search.placeholder").into(),
                _ => cells_hint,
            },
            tint: None,
            letters: false,
            tone: None,
            joint: Default::default(),
            comes: Default::default(),
            place: self.place(),
        };
        (sheet, there)
    }

    /// Which page it is: the ones of the list go up and down as the list does,
    /// and what hangs from one of them is further in.
    fn place(&self) -> super::walks::Place {
        let (mut root, mut deep) = (self.page, 0);
        while let Some((id, ..)) = over(root) {
            (root, deep) = (id, deep + 1);
        }
        let mut all = GROUPS.iter().flat_map(|(_, pages)| pages.iter());
        let line = all.position(|(id, ..)| *id == root).unwrap_or(0);
        let more = self.open.contains(ask::MORE) && self.page == "assistant";
        let inside = [self.pin.is_some(), self.news, more, self.review.is_some()];
        let inside = inside.into_iter().filter(|one| *one).count();
        let step = if self.page == "start" { self.step } else { 0 };
        super::walks::Place {
            of: "settings".into(),
            deep: (deep + inside + step) as i32,
            line: line as i32,
        }
    }

    /// The pages, and the place to look for a setting.
    fn side(&self, cells: &mut Vec<Cell>, h: f32, (words, hidden): (&Words, &[&str])) {
        let x = 14.0;
        let wide = SIDE - 24.0;
        let mut here = self.page;
        while let Some((id, ..)) = over(here) {
            here = id;
        }
        let mut all = Vec::new();
        // Its name leads to what it is.
        let about = Cell::new([x, 11.0, wide, 36.0], Look::Line2, words.get("ab.title"));
        all.push(about.does(Act::Pref(Pref::Go("about"))));
        all.push(Cell::new(
            [x + 4.0, 16.0, 26.0, 26.0],
            Look::Logo("brand:front"),
            "Booki",
        ));
        let name = [x + 38.0, 14.0, 90.0, 30.0];
        all.push(Cell::new(name, text(17.0, true, false), "Booki"));
        let version = [x + 90.0, 15.0, wide - 90.0, 30.0];
        let says = format!("v{}", self.facts.version);
        all.push(Cell::new(version, text(11.5, false, true), says));
        let field = [x, 54.0, wide, 34.0];
        let hint = words.get("search.placeholder");
        all.push(if self.writing == "search" {
            Cell::new(field, Look::Field, hint)
        } else {
            let act = Act::Pref(Pref::Write("search"));
            Cell::new(field, Look::Shut(String::new()), hint).does(act)
        });
        let mut y = 98.0;
        let query = if self.writing == "search" {
            self.written.as_str()
        } else {
            ""
        };
        if query.trim().is_empty() {
            // On a low window they are closer to each other.
            let low = h < 730.0;
            // And on a lower one as close as it takes: all of them are there.
            let many = GROUPS
                .iter()
                .flat_map(|(_, pages)| pages.iter())
                .filter(|(id, ..)| !hidden.contains(id))
                .count() as f32;
            let parts = GROUPS.iter().filter(|(group, _)| !group.is_empty());
            let room = h - 50.0 - y - parts.count() as f32 * 6.0;
            let step = (room / many).clamp(19.0, 31.0);
            let (tall, step, head) = if low {
                (step - 1.0, step, 0.0)
            } else {
                (34.0, 36.0, 24.0)
            };
            for (group, pages) in GROUPS {
                if !group.is_empty() {
                    if head > 0.0 {
                        let place = [x + 10.0, y + 4.0, wide, 20.0];
                        all.push(Cell::new(place, Look::Label, words.get(group)));
                    }
                    y += head + 6.0;
                }
                for (id, name, glyph, hue) in pages {
                    if hidden.contains(id) {
                        continue;
                    }
                    let hue = parse(hue).unwrap_or_default();
                    let look = Look::Nav(glyph, hue);
                    let cell = Cell::new([x, y, wide, tall], look, words.get(name));
                    let cell = cell.chosen(*id == here);
                    all.push(cell.does(Act::Pref(Pref::Go(id))));
                    y += step;
                }
            }
        } else {
            let mut found = find(query, words);
            found.retain(|(_, page)| !hidden.contains(page));
            if found.is_empty() {
                let place = [x + 8.0, y, wide - 16.0, 40.0];
                all.push(Cell::new(
                    place,
                    text(12.5, false, true),
                    words.get("search.none"),
                ));
            }
            for (label, page) in found {
                if y + 44.0 > h - 48.0 {
                    break;
                }
                let page_name = all_pages().find(|(id, ..)| *id == page);
                let says = page_name.map_or("", |(_, name, ..)| words.get(name));
                let act = Act::Pref(Pref::Found(label.clone(), page));
                let cell = Cell::new([x, y, wide, 44.0], Look::Two, label).says(says);
                all.push(cell.does(act));
                y += 46.0;
            }
        }
        let quit = Look::Row {
            glyph: "exit",
            kind: Kind::Plain,
            next: false,
        };
        let place = [x, h - 44.0, wide, 34.0];
        let act = Act::Pref(Pref::Do("quit", String::new()));
        let sure = self.armed == Some("quit");
        let says = words.get(if sure { "act.quitSure" } else { "act.quit" });
        all.push(Cell::new(place, quit, says).does(act));
        cells.extend(all.into_iter().map(Cell::stays));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::words::words;
    use super::*;
    use crate::config::Config;
    use serde_json::json;

    /// A world to look at, with nothing in it.
    pub(crate) fn see<T>(with: impl FnOnce(Eyes) -> T) -> T {
        let (world, around) = (World::default(), Around::default());
        with(Eyes {
            world: &world,
            around: &around,
            now: super::super::words::tests::NOW,
        })
    }

    pub(crate) fn drawn(prefs: &Prefs, now: &Value, width: f32, lang: &str) -> Sheet {
        let measure = |text: &str, size: f32, _| text.chars().count() as f32 * size * 0.52;
        let sheet = see(|eyes| {
            prefs
                .sheet([width, 760.0], (now, words(lang), eyes), &measure)
                .0
        });
        // One that is not among the drawings would leave a hole.
        for cell in &sheet.cells {
            let glyph = match &cell.look {
                Look::Icon(glyph) | Look::Mark(glyph, _) | Look::Flag(glyph) => *glyph,
                Look::Emblem(glyph, _) | Look::Nav(glyph, _) => *glyph,
                Look::Button { glyph, .. } => *glyph,
                _ => "",
            };
            let there = super::super::words::glyph(glyph).is_some();
            assert!(glyph.is_empty() || there, "no drawing is called {glyph}");
        }
        sheet
    }
    fn usual() -> Value {
        serde_json::to_value(Config::default()).unwrap()
    }

    #[test]
    fn pulse_is_visible_and_searchable_before_install_even_with_plugins_hidden() {
        if !crate::pulse::AVAILABLE {
            return;
        }
        let mut now = usual();
        now["parts"] = json!({"plugins":false});
        now["mediaTools"] = json!({"pulso":true,"estudio":true});
        for lang in ["es", "en", "de", "fr", "pt"] {
            let prefs = Prefs {
                page: "pulso",
                ..Default::default()
            };
            let sheet = drawn(&prefs, &now, LEAST[0], lang);
            for query in ["Pulse", "pulso", "WhatsApp", "webcam", "cámara"] {
                assert!(
                    find(query, words(lang))
                        .iter()
                        .any(|(_, page)| *page == "pulso"),
                    "query {query} in {lang}"
                );
            }
            assert!(sheet
                .cells
                .iter()
                .any(|c| matches!(c.act, Some(Act::Pref(Pref::Go("pulso"))))));
            assert!(!sheet
                .cells
                .iter()
                .any(|c| matches!(c.act, Some(Act::Pref(Pref::Go("estudio" | "plugins"))))));
            assert!(sheet.cells.iter().any(
                |c| matches!(&c.act,Some(Act::Pref(Pref::Set("mediaTools.pulse",v))) if *v==true)
            ));
            assert!(sheet
                .cells
                .iter()
                .any(|c| matches!(c.act, Some(Act::Pref(Pref::Do("pulse-camera", _))))));
            assert!(!sheet
                .cells
                .iter()
                .any(|c| matches!(c.act, Some(Act::Pref(Pref::Do("pulse-test", _))))));
        }
    }
    #[test]
    fn media_pages_share_one_widget_and_fit_small_windows() {
        let mut now = usual();
        now["mediaTools"] =
            json!({"pulso":true,"estudio":true,"mic":true,"vertical":true,"pulse":true});
        for (page, built) in [
            (
                "pulso",
                crate::media_update::status(false).version.is_some(),
            ),
            (
                "estudio",
                crate::media_update::status(true).version.is_some(),
            ),
        ] {
            let mut prefs = Prefs {
                page,
                ..Default::default()
            };
            prefs.facts.tools = Some(vec![tools::Tool {
                id: "ffmpeg".into(),
                installed: true,
                ..Default::default()
            }]);
            if crate::pulse::AVAILABLE {
                let empty = drawn(&prefs, &now, LEAST[0], "es");
                let has = |expected: &str| {
                    empty.cells.iter().any(|c| {
                    matches!(&c.act, Some(Act::Pref(Pref::Do("pulse-test", cmd))) if cmd == expected)
                })
                };
                assert!(has("refresh") && has("preview"));
                assert!(!has("mic") && !has("afx"));
                assert!(!has("meter") && !has("start"));
                prefs.facts.endpoints = vec![("3".into(), "b".repeat(64), "USB microphone".into())];
            }
            for lang in ["en", "es", "fr", "pt", "de"] {
                for width in [LEAST[0], 1100.] {
                    let sheet = drawn(&prefs, &now, width, lang);
                    let pins: Vec<_> = sheet
                        .cells
                        .iter()
                        .filter_map(|c| match &c.act {
                            Some(Act::Pref(Pref::Do("media-pin", id))) => Some(id.as_str()),
                            _ => None,
                        })
                        .collect();
                    if crate::pulse::AVAILABLE {
                        assert_eq!(pins, ["pulso"]);
                        for expected in ["meter", "preview"] {
                            assert!(sheet.cells.iter().any(|c|matches!(&c.act,Some(Act::Pref(Pref::Do("pulse-test",cmd))) if cmd==expected)));
                        }
                        assert!(!sheet.cells.iter().any(|c| matches!(
                            c.act,
                            Some(Act::Pref(Pref::Do("media-command", _)))
                        )));
                    } else if built {
                        assert_eq!(pins, ["pulso"]);
                    } else {
                        assert!(pins.is_empty());
                    }
                    for c in &sheet.cells {
                        let [x, _, w, h] = c.at;
                        assert!(x >= 0. && x + w <= width + 0.5, "{lang} {page} {:?}", c.at);
                        if matches!(c.look, Look::Card) {
                            assert!(h > 0.)
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_leaves_its_place_on_any_page_in_any_language() {
        let now = usual();
        for lang in ["en", "es", "pt", "fr", "de"] {
            for (page, ..) in all_pages() {
                for width in [LEAST[0], 960.0, 1600.0] {
                    let mut prefs = Prefs {
                        page,
                        ..Default::default()
                    };
                    prefs
                        .open
                        .extend(["dock.more", "notch.more", "faq", "donate"]);
                    let sheet = drawn(&prefs, &now, width, lang);
                    for cell in &sheet.cells {
                        let [x, y, w, h] = cell.at;
                        let name = &cell.name;
                        let all = format!("{lang} {page} {width} {name} {:?}", cell.at);
                        assert!(x >= 0.0 && y >= 0.0 && w >= 0.0 && h >= 0.0, "{all}");
                        assert!(x + w <= width + 0.5, "{all}");
                        assert!(cell.fixed || x >= SIDE, "{all}");
                        assert!(
                            cell.fixed || y + h <= sheet.long + sheet.view[0] + 0.5,
                            "{all}"
                        );
                        assert!(cell.act.is_none() || !name.is_empty(), "nameless: {all}");
                    }
                }
            }
        }
    }

    /// Each page as somebody has it who uses everything, and each of the pages
    /// that open from them: their name, what is known, and the settings.
    fn every_page() -> Vec<(String, Prefs, Value)> {
        let app = |id: &str, name: &str| json!({ "id": id, "name": name, "kind": "app", "path": format!("C:/{id}.exe") });
        let mut pins = vec![
            app("one", "Explorador"),
            json!({ "id": "group", "name": "Trabajo", "kind": "group", "children": [app("two", "Notas"), app("three", "Pintura")] }),
            json!({ "id": "folder", "name": "Descargas", "kind": "folder", "path": "C:/Users/me/Downloads" }),
            json!({ "id": "web", "name": "Un sitio", "kind": "web", "path": "https://example.com" }),
        ];
        let widgets = widgets::SHELVES.iter().flat_map(|(_, all)| *all);
        let widgets: Vec<&str> = widgets.copied().collect();
        for widget in &widgets {
            pins.push(json!({ "id": format!("w-{widget}"), "name": "", "kind": "widget", "path": "", "widget": widget }));
        }
        let mut now = usual();
        now["pinned"] = pins.into();
        now["menus"] = Value::Null;
        let now = serde_json::to_value(serde_json::from_value::<Config>(now).unwrap()).unwrap();
        let program = |name: &str| Program {
            id: name.into(),
            name: name.into(),
            path: format!("C:/{name}.exe"),
        };
        let deed = |id, mine| told::Deed {
            id,
            glyph: "sliders",
            app: None,
            title: "Posición".into(),
            detail: "De abajo a la izquierda".into(),
            when: "hace 2 h".into(),
            undone: false,
            back: true,
            mine,
        };
        let offer = |name: &str, used| apps::Offer {
            name: name.into(),
            path: format!("C:/{name}.exe"),
            key: name.into(),
            days: 9,
            minutes: 400,
            used,
            ..Default::default()
        };
        let tool = |id: &str, installed, outdated| tools::Tool {
            id: id.into(),
            installed,
            outdated,
            version: installed.then(|| "1.2".into()),
            source: installed.then(|| "booki".into()),
            latest: "1.3".into(),
            license: "MIT".into(),
            page: "https://example.com".into(),
            ..Default::default()
        };
        let facts = || Facts {
            autostart: Some(true),
            screens: (0..2)
                .map(|index| Screen {
                    index,
                    name: format!("Pantalla {index}"),
                    size: [1920, 1080],
                    primary: index == 0,
                })
                .collect(),
            programs: vec![program("Uno"), program("Dos")],
            taken: vec!["Ctrl+Alt+Space".into()],
            version: "2.5.0".into(),
            update: Update::There(update::Offer {
                version: "2.6.0".into(),
                size: 3_000_000,
                own: true,
                ..Default::default()
            }),
            looked: 1,
            deeds: Some(vec![deed(1, true), deed(2, false), deed(3, true)]),
            learned: told::Learned {
                days: 20,
                hours: vec![("Notas".into(), "C:/two.exe".into(), 9)],
                pairs: vec![("Notas".into(), "Pintura".into(), "C:/three.exe".into())],
                dismissed: 3,
                score: Some((7, 9)),
            },
            access: Some("denied".into()),
            senders: vec![program("Correo")],
            cities: vec![("Madrid".into(), "España".into())],
            shelf: Some(Shelf {
                apps: vec![offer("Correo", Some(0)), offer("Mapas", None)],
                known: 14,
                folders: vec![("documents".into(), "C:/Users/me/Documents".into())],
                ..Default::default()
            }),
            ideas: vec![home::Idea {
                kind: "add",
                apps: vec![("Correo".into(), "C:/Correo.exe".into(), String::new())],
                days: [9, 14],
                ..Default::default()
            }],
            most: Some((vec![("Notas".into(), "C:/two.exe".into(), 12)], 14)),
            weight: Some(crate::metrics::AppUsage {
                memory: 50,
                cpu: 0.2,
            }),
            rest: Some(9),
            profiles: Some(vec![
                profiles::Profile {
                    name: "Trabajo".into(),
                    now: Some(now.clone()),
                    recovered: false,
                },
                profiles::Profile {
                    name: "Juegos".into(),
                    now: None,
                    recovered: true,
                },
            ]),
            deleted: vec![("x".into(), "Viejo".into())],
            tools: Some(vec![
                tool("yt-dlp", true, true),
                tool("winget", true, false),
                tool("openrgb", false, false),
            ]),
            trouble: vec![("openrgb".into(), "tools.failed".into())],
            recovery: Some(("BOOKI_CONFIG".into(), true)),
            clip_failed: true,
            ..Default::default()
        };
        let mut all = Vec::new();
        let mut add = |what: String, page: &'static str, with: &dyn Fn(&mut Prefs)| {
            let mut prefs = Prefs {
                page,
                facts: facts(),
                steps: 2,
                ..Default::default()
            };
            prefs.open.extend([
                "dock.more",
                "notch.more",
                "faq",
                "donate",
                "sends",
                "blip",
                "yt-dlp",
                "winget",
                ask::MORE,
            ]);
            with(&mut prefs);
            all.push((what, prefs, now.clone()));
        };
        for (page, ..) in all_pages() {
            add(page.to_string(), page, &|_| {});
            add(format!("{page}, connected"), page, &|prefs| {
                prefs.talk.ready = Some(true);
                prefs.talk.said = vec![(false, "Hola".into()), (true, "Dime".into())];
                prefs.talk.past = vec![(1, 7)];
                prefs.talk.quota = vec![("5 h".into(), 40.0, String::new())];
                prefs.setup_seen = true;
            });
            add(format!("{page}, not connected"), page, &|prefs| {
                prefs.talk.ready = Some(false)
            });
        }
        for id in ["one", "group", "folder", "web"] {
            add(format!("pin {id}"), "apps", &|prefs| {
                prefs.pin = Some(id.into())
            });
            add(format!("picked {id}"), "apps", &|prefs| {
                prefs.opened = Some(id.into())
            });
        }
        for widget in &widgets {
            add(format!("widget {widget}"), "widgets", &|prefs| {
                prefs.pin = Some(format!("w-{widget}"));
            });
        }
        for (kind, _) in super::super::menus::KINDS {
            add(format!("menu {kind}"), "menus", &|prefs| prefs.kind = kind);
        }
        for step in 0..3 {
            add(format!("step {step}"), "start", &|prefs| prefs.step = step);
        }
        for list in ["", "all", "widgets"] {
            add(format!("list {list}"), "apps", &|prefs| prefs.list = list);
        }
        add("news".into(), "about", &|prefs| prefs.news = true);
        all
    }

    /// In a card, what is at the right of each row ends at the same line,
    /// whatever it is and on whatever page.
    #[test]
    fn what_is_at_the_right_of_a_card_ends_at_the_same_line() {
        let mut odd = std::collections::BTreeSet::new();
        for (what, prefs, now) in every_page() {
            for width in [LEAST[0], 960.0, 1600.0] {
                let sheet = drawn(&prefs, &now, width, "es");
                let cards = sheet.cells.iter().filter(|cell| cell.look == Look::Card);
                for card in cards.map(|card| card.at) {
                    let [cx, cy, cw, ch] = card;
                    let edge = cx + cw;
                    let inside = |cell: &&Cell| {
                        let [x, y, w, h] = cell.at;
                        x >= cx && x + w <= edge + 0.5 && y >= cy - 0.5 && y + h <= cy + ch + 0.5
                    };
                    let words = |look: &Look| matches!(look, Look::Words { .. } | Look::Mark(..));
                    let bare = |look: &Look| matches!(look, Look::Line | Look::Card);
                    // Where each sort of thing begins and ends, from the edge.
                    let line = |cell: &Cell| {
                        Some(match cell.look {
                            Look::Toggle(_) | Look::Leads | Look::Fold(_) => 0.0,
                            Look::Icon(_) => super::build::TIP,
                            Look::Two => 4.0,
                            // Where a hand is seen over it; what it says begins inside.
                            Look::Line2 => return None,
                            Look::Logo(_) => super::build::IN - 6.0,
                            // A picture in its card, as near its sides as its top.
                            Look::Stage(_) => 8.0,
                            _ => super::build::IN,
                        })
                    };
                    // In something that has a line of its own.
                    let within = |look: &Look| matches!(look, Look::Segment | Look::Spot(..));
                    let on = || {
                        sheet.cells.iter().filter(inside).filter(|cell| {
                            !bare(&cell.look) && !within(&cell.look) && cell.at[2] > 0.0
                        })
                    };
                    for cell in on() {
                        let [x, y, w, h] = cell.at;
                        let middle = y + h / 2.0;
                        let beside = |other: &&Cell| {
                            let [_, oy, _, oh] = other.at;
                            oy < middle && oy + oh > middle
                        };
                        let mut note = |side: &str, far: f32| {
                            let look = format!("{:?}", cell.look);
                            let look = look.split([' ', '(', '{']).next().unwrap_or("").to_string();
                            let wants = line(cell).unwrap_or(0.0);
                            odd.insert(format!(
                                "{what} {width}: {look}/{side} «{}» {far:.0} and not {wants:.0}",
                                cell.name
                            ));
                        };
                        // The one that clears a shortcut is in its box, and the
                        // drawings to choose from go one after another.
                        let many = on()
                            .filter(beside)
                            .filter(|other| matches!(other.look, Look::Icon(_)))
                            .count();
                        let boxed = on().filter(beside).any(|other| other.look == Look::Keys);
                        if cell.look != Look::Keys
                            && matches!(cell.look, Look::Icon(_))
                            && (boxed || many > 2)
                        {
                            continue;
                        }
                        let last = !on()
                            .filter(beside)
                            .any(|other| !words(&other.look) && other.at[0] >= x + w - 1.0);
                        let far = edge - x - w;
                        // What goes one after another ends where it ends.
                        let near = if matches!(cell.look, Look::Keys | Look::Drop | Look::Tray) {
                            80.0
                        } else {
                            34.0
                        };
                        let flows = matches!(cell.look, Look::Swatch(..) | Look::Way);
                        if last
                            && !words(&cell.look)
                            && !flows
                            && far < near
                            && line(cell).is_some_and(|line| (far - line).abs() > 1.0)
                        {
                            note("right", far);
                        }
                        let first = !on().filter(beside).any(|other| other.at[0] + 1.0 < x);
                        let far = x - cx;
                        // A drawing is in the middle of what a face takes.
                        let far = if matches!(cell.look, Look::Mark(..)) {
                            far - (28.0 - w).max(0.0) / 2.0 * f32::from(u8::from(far > 20.0))
                        } else {
                            far
                        };
                        if first
                            && !matches!(cell.look, Look::Icon(_))
                            && far < 30.0
                            && line(cell).is_some_and(|line| (far - line).abs() > 1.0)
                        {
                            note("left", far);
                        }
                    }
                }
            }
        }
        let all: Vec<_> = odd.into_iter().collect();
        assert!(
            all.is_empty(),
            "{} out of line:\n{}",
            all.len(),
            all.join("\n")
        );
    }

    /// Values nobody would choose, the same ones each time.
    pub(crate) struct Dice(pub u64);
    impl Dice {
        pub(crate) fn roll(&mut self, sides: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (self.0 >> 33) as usize % sides
        }
        pub(crate) fn text(&mut self) -> String {
            let long = "a very long name ".repeat(40);
            let all = [
                "",
                " ",
                "\u{0}",
                "ñandú",
                "👩‍👩‍👧‍👦🏳️‍🌈",
                "مرحبا",
                "e\u{301}\u{301}\u{301}",
                "#12",
                "#zzzzzz",
                "é#12345",
                "auto",
                "video",
                "C:\\",
                "\\\\x\\y",
                "{n}",
                "ß→ﬀ",
                "25:99",
                "-1",
                &long,
            ];
            all[self.roll(all.len())].into()
        }
        pub(crate) fn value(&mut self, deep: usize) -> Value {
            match self.roll(if deep == 0 { 5 } else { 7 }) {
                0 => Value::Null,
                1 => json!(self.roll(2) == 0),
                2 => json!([-1e12, -1.0, 0.0, 0.3, 7.0, 1e12][self.roll(6)]),
                3 | 4 => json!(self.text()),
                5 => (0..self.roll(4)).map(|_| self.value(deep - 1)).collect(),
                _ => json!({ "id": self.text(), "text": self.value(0), "at": self.value(0) }),
            }
        }
        /// Another value of the same sort, as far as a file would be read.
        fn shake(&mut self, value: &mut Value) {
            match value {
                Value::String(text) if self.roll(2) == 0 => *text = self.text(),
                Value::Bool(on) => *on = self.roll(2) == 0,
                Value::Number(number) if self.roll(2) == 0 => {
                    let wild = [0, 1, 7, 100, 255];
                    *number = wild[self.roll(5)].into();
                }
                Value::Array(all) => all.iter_mut().for_each(|one| self.shake(one)),
                Value::Object(all) => all.values_mut().for_each(|one| self.shake(one)),
                _ => {}
            }
        }
    }

    /// Settings of a file someone wrote by hand, a profile of another version,
    /// names in any script: a page is drawn all the same, and never ends Booki.
    #[test]
    fn no_page_falls_over_strange_settings() {
        const STYLES: [&str; 21] = [
            "color",
            "cities",
            "city",
            "latitude",
            "longitude",
            "tasks",
            "notes",
            "note",
            "minutes",
            "endsAt",
            "remaining",
            "variant",
            "span",
            "icon",
            "shows",
            "metrics",
            "format",
            "device",
            "zones",
            "glyph",
            "view",
        ];
        let widgets: Vec<&str> = widgets::SHELVES
            .iter()
            .flat_map(|(_, all)| *all)
            .copied()
            .collect();
        let mut read_well = 0;
        for seed in 0..600 {
            let mut dice = Dice(seed * 7919 + 1);
            let mut now = usual();
            dice.shake(&mut now);
            let pins: Vec<Value> = (0..dice.roll(6))
                .map(|nth| {
                    let kind = ["app", "folder", "group", "widget", "separator", "action", "?"][dice.roll(7)];
                    let mut style = json!({});
                    for _ in 0..dice.roll(6) {
                        style[STYLES[dice.roll(STYLES.len())]] = dice.value(2);
                    }
                    json!({
                        "id": format!("p{nth}"), "kind": kind, "name": dice.text(), "path": dice.text(),
                        "widget": widgets[dice.roll(widgets.len())], "style": style,
                        "children": [{ "id": format!("c{nth}"), "kind": "app", "name": dice.text() }],
                    })
                })
                .collect();
            now["pinned"] = pins.into();
            // As it would come from the file.
            let Ok(read) = serde_json::from_value::<Config>(now) else {
                continue;
            };
            read_well += 1;
            let now = serde_json::to_value(read).unwrap();
            let lang = ["en", "es", "pt", "fr", "de"][dice.roll(5)];
            for (page, ..) in all_pages() {
                let about = format!("p{}", dice.roll(6));
                let writing = [
                    "search",
                    "pin.name",
                    "key",
                    "ask",
                    "city",
                    "own.code",
                    "profile.new",
                ];
                let mut prefs = Prefs {
                    page,
                    writing: writing[dice.roll(7)],
                    written: dice.text(),
                    news: dice.roll(3) == 0,
                    asks: (dice.roll(4) == 0).then(|| dice.text()),
                    pin: (dice.roll(2) == 0).then_some(about),
                    ..Default::default()
                };
                prefs.open.extend([
                    "dock.more",
                    "notch.more",
                    "faq",
                    "sends",
                    "sends-raw",
                    "blip",
                ]);
                prefs.talk.ready = [None, Some(true), Some(false)][dice.roll(3)];
                prefs.talk.said = vec![(dice.roll(2) == 0, dice.text())];
                prefs.talk.sends = Some(dice.value(3));
                let changed = [
                    (dice.text(), dice.value(2)),
                    ("iconSize".into(), dice.value(1)),
                ];
                prefs.talk.draft = Some((Some(dice.value(2)), changed.into_iter().collect()));
                if dice.roll(4) == 0 {
                    prefs.review = Some(profiles::Review {
                        from: profiles::From::File(dice.text()),
                        next: dice.value(3),
                    });
                }
                let sheet = drawn(&prefs, &now, 720.0, lang);
                for cell in &sheet.cells {
                    let sound = cell.at.iter().all(|side| side.is_finite());
                    assert!(
                        sound && cell.at[2] >= 0.0,
                        "{seed} {page} {} {:?}",
                        cell.name,
                        cell.at
                    );
                }
            }
        }
        assert!(read_well > 300, "most of them are read: {read_well}");
    }

    #[test]
    fn the_menu_at_the_side_fits_in_a_low_window() {
        let measure = |text: &str, size: f32, _| text.chars().count() as f32 * size * 0.52;
        for (h, written) in [
            (420.0, ""),
            (450.0, "a"),
            (560.0, ""),
            (700.0, "e"),
            (1000.0, ""),
        ] {
            let prefs = Prefs {
                page: "about",
                writing: "search",
                written: written.into(),
                ..Default::default()
            };
            let sheet = see(|eyes| {
                let with = (&usual(), words("en"), eyes);
                prefs.sheet([640.0, h], with, &measure).0
            });
            let side = sheet
                .cells
                .iter()
                .filter(|cell| cell.fixed && cell.act.is_some());
            let mut side: Vec<_> = side.map(|cell| cell.at).collect();
            side.sort_by(|a, b| a[1].total_cmp(&b[1]));
            for pair in side.windows(2) {
                assert!(pair[0][1] + pair[0][3] <= pair[1][1] + 0.1, "{h} {pair:?}");
            }
        }
    }

    #[test]
    fn a_setting_is_found_by_its_name_its_other_names_and_a_slip() {
        let en = words("en");
        let first = |query: &str| find(query, en).first().cloned();
        assert_eq!(first("language").unwrap().1, "system");
        assert_eq!(first("fullscreen").unwrap().1, "dock");
        assert_eq!(first("mica").unwrap().1, "appearance");
        assert!(first("zzzzzz").is_none());
        assert!(find("  ", en).is_empty());
        assert_eq!(plain("  Órbita Ñandú "), "orbita nandu");
        assert!(loosely("language", "langage") > 0, "a letter was missed");
    }

    #[test]
    fn older_names_of_pages_still_lead_somewhere() {
        assert_eq!(page_of("shortcuts"), Some("system"));
        assert_eq!(page_of("widget:abc"), Some("widgets"));
        assert_eq!(page_of("about"), Some("about"));
        assert_eq!(page_of("nowhere"), None);
    }

    #[test]
    fn what_was_looked_for_says_where_it_is_or_where_its_parent_is() {
        let measure = |text: &str, size: f32, _| text.chars().count() as f32 * size * 0.52;
        let en = words("en");
        let place = |now: &Value, sought: &str| {
            let prefs = Prefs {
                page: "dock",
                sought: Some(en.get(sought).into()),
                ..Default::default()
            };
            see(|eyes| prefs.sheet([960.0, 760.0], (now, en, eyes), &measure).1)
        };
        let mut now = usual();
        assert!(place(&now, "be.edgeGap").is_some());
        now["autoHideMode"] = "off".into();
        assert!(
            place(&now, "be.hideDelay").is_some(),
            "the part it is under"
        );
    }
}
