//! The page of the assistant: ask in your own words and see it before it
//! happens. The key is only handed over here: it is kept elsewhere.
use super::super::capy::State;
use super::super::sheet::{Act, Cell, Kind, Look};
use super::build::{words, Build, IN};
use super::Pref;
use crate::assistant::{care, Also};
use crate::config::PinnedApp;
use serde_json::{json, Map, Value};

impl Talk {
    /// What it says last, whole or as far as it has come.
    pub(crate) fn last(&self) -> Option<&str> {
        if self.busy {
            return Some(self.live.as_str()).filter(|live| !live.is_empty());
        }
        let (its, text) = self.said.last()?;
        its.then_some(text.as_str())
    }

    /// What she is seen to be doing. `written`: what the person is writing.
    pub(crate) fn state(&self, written: &str) -> State {
        let long = self.last().map_or(0, |text| text.chars().count());
        let speaks = self.typed.is_some_and(|typed| typed < long);
        match () {
            () if speaks => State::Talks,
            () if self.busy && long > 0 => State::Writes,
            () if self.busy => State::Thinks,
            () if self.trouble.is_some() || self.nothing => State::Unsure,
            () if !written.trim().is_empty() => State::Listens,
            () if self.undo.is_some() || self.well.is_some() => State::Pleased,
            () if self.sleeps => State::Asleep,
            () => State::Calm,
        }
    }
}

/// The conversation. It lasts while Booki runs, also with the window shut, and
/// is never written on the disk.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Talk {
    /// None until it is known whether there is a key.
    pub ready: Option<bool>,
    /// The key was just taken away.
    pub gone: bool,
    /// Who said it (`true`: the assistant) and what.
    pub said: Vec<(bool, String)>,
    /// What it proposes: the pins, and other settings.
    pub draft: Option<(Option<Value>, Map<String, Value>)>,
    pub busy: bool,
    pub trouble: Option<String>,
    /// A request that needs the names of all the apps, and how many they are.
    pub wider: Option<(String, usize)>,
    pub models: Vec<Model>,
    pub quota: Vec<(String, f32, String)>,
    /// The pins there were when it was asked: what is done to them meanwhile
    /// is not lost.
    pub base: Option<Value>,
    /// What there was before the last proposal was accepted, and after it.
    pub undo: Option<Value>,
    pub after: Option<Value>,
    /// The docks of before: when each one was, and how much it had.
    pub past: Vec<(i64, usize)>,
    /// The answer changes nothing, though something was asked for.
    pub nothing: bool,
    /// What it says so far, while it is still being written.
    pub live: String,
    /// How many letters of what it says last are to be seen: it is written
    /// before the person's eyes. None once all of it is.
    pub typed: Option<usize>,
    /// Nobody has done anything for a while.
    pub sleeps: bool,
    /// What it has just learned of the person, and all that it knows.
    pub learned: Vec<String>,
    pub memory: Vec<String>,
    /// Where each app goes, or does not, as the person has shown it.
    pub places: Vec<(String, String, bool)>,
    /// What became of what it proposed.
    pub lately: Vec<&'static str>,
    /// What the proposal brings beyond where things are.
    pub also: Vec<Also>,
    /// The page of Settings it speaks of.
    pub page: Option<&'static str>,
    /// What may be asked next.
    pub next: Vec<String>,
    /// What Booki says of a deed that changed nothing: all was well, or why.
    pub well: Option<&'static str>,
    /// What goes with a question, as it goes.
    pub sends: Option<Value>,
}
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Model {
    pub id: String,
    pub name: String,
    /// It works far away, under other laws.
    pub far: bool,
    /// How much of the plan a question takes, beside the others.
    pub takes: Option<f64>,
}

/// "uses 6 times more" of the plan than the automatic one; nothing when it is
/// about the same.
fn weighs(one: &Model, auto: &Model, words: &super::super::words::Words) -> Option<String> {
    let times = one.takes? / auto.takes?;
    let (key, times) = match times {
        times if times >= 1.5 => ("assist.takesMore", times),
        times if times <= 1.0 / 1.5 => ("assist.takesLess", 1.0 / times),
        _ => return None,
    };
    let n = if times < 3.0 {
        (times * 2.0).round() / 2.0
    } else {
        times.round()
    };
    Some(words.with(key, "n", &n.to_string()))
}

/// What Booki does by itself, its words and its mark.
pub(crate) const DEEDS: [(&str, &str, &str); 5] = [
    ("tidy", "assist.ideaTidy", "sparkles"),
    ("group", "assist.ideaGroups", "folder"),
    ("fix", "assist.ideaFix", "check"),
    ("used", "assist.ideaUsed", "pin"),
    ("unused", "assist.ideaSmall", "trash"),
];
impl Talk {
    /// What it knows of the person, read again.
    pub(crate) fn recall(&mut self) {
        let memory = crate::assistant::memory::read();
        let places = memory.placed();
        self.places = places
            .map(|(placed, goes)| (placed.app.clone(), placed.group.clone(), goes))
            .collect();
        self.memory = memory.likes;
    }
}
/// All that this page does. One that is not here would do nothing.
pub(crate) const DOES: [&str; 22] = [
    "mind",
    "mood",
    "past-back",
    "helper-add",
    "ask-ideas",
    "memory-drop",
    "place-drop",
    "ask",
    "ask-stop",
    "ask-wide",
    "ask-narrow",
    "ask-yes",
    "ask-no",
    "ask-other",
    "ask-new",
    "ask-undo",
    "deed",
    "key-give",
    "key-gone",
    "far",
    "far-yes",
    "sends-copy",
];

fn act(what: &'static str, about: &str) -> Act {
    debug_assert!(DOES.contains(&what), "nobody does {what}");
    Act::Pref(Pref::Do(what, about.into()))
}

/// Its own name for what hangs from the conversation: what it does at once,
/// the plan, what it remembers and what is sent.
pub(crate) const MORE: &str = "assist-more";

pub(super) fn page(to: &mut Build) {
    let ready = to.state.talk.ready;
    if ready == Some(true) && !to.state.open.contains(MORE) {
        return talk(to);
    }
    to.title("sparkles", to.t("assist.title"), to.t("assist.hint"));
    if ready == Some(true) {
        let place = [to.x + to.wide, to.y - 62.0];
        side_button(to, place, "lib:chat", "assist.toTalk");
        mind(to);
        deeds(to);
        moods(to);
        helps(to);
        plan(to);
        memory(to);
        pasts(to);
        sends(to);
    } else if ready.is_some() {
        mind(to);
        if wants_ai(to) {
            // What was just chosen is what is to be done now.
            connect(to);
            deeds(to);
            moods(to);
            pasts(to);
            sends(to);
        } else {
            deeds(to);
            moods(to);
            pasts(to);
        }
    }
    to.end("");
    let hers = |pin: &Value| pin["widget"] == "assistant";
    let mut pins = to.now["pinned"].as_array().into_iter().flatten();
    if !pins.any(hers) {
        to.open();
        let says = (to.t("assist.onDock"), to.t("assist.onDockHint"));
        let add = to.t("overhaul.addWidget");
        to.button(says, add, Kind::Plain, act("helper-add", ""));
        to.end("");
    }
    to.open();
    to.leads(to.t("learn.title"), to.t("learn.hint"), "learning");
}

/// The AI was chosen, also before there is a key; until somebody says, it is
/// for who gave one.
pub(super) fn wants_ai(to: &Build) -> bool {
    let said = to.now["assistantAi"].as_bool();
    said.unwrap_or(to.state.talk.ready == Some(true))
}

/// The one choice of how clever Booki is, for all of it: what each one does,
/// side by side.
pub(super) fn mind(to: &mut Build) {
    to.section_that("sparkles", to.t("mind.title"), to.t("mind.hint"));
    let ai = wants_ai(to);
    let many = if to.wide < 480.0 { 1.0 } else { 2.0 };
    let part = (to.wide - IN * 2.0 - 10.0 * (many - 1.0)) / many;
    let all = [
        (
            "basic",
            "zap",
            !ai,
            "mind.basic",
            "mind.basicSub",
            ["mind.basic1", "mind.basic2", "mind.basic3"],
        ),
        (
            "ai",
            "sparkles",
            ai,
            "mind.ai",
            "mind.aiSub",
            ["mind.ai1", "mind.ai2", "mind.ai3"],
        ),
    ];
    let room = part - 28.0 - 24.0;
    let height = |to: &Build, lines: [&str; 3]| -> f32 {
        let lines = lines.map(|key| to.tall(to.t(key), 12.5, room) + 6.0);
        66.0 + lines.iter().sum::<f32>() + 10.0
    };
    let high = all.iter().map(|one| height(to, one.5)).fold(0.0, f32::max);
    let rows = if many > 1.0 { 1.0 } else { 2.0 };
    let [x, y, ..] = to.row(rows * (high + 10.0) + 18.0);
    for (nth, (id, glyph, on, name, sub, lines)) in all.into_iter().enumerate() {
        let nth = nth as f32;
        let (left, top) = match many > 1.0 {
            true => (x + IN + nth * (part + 10.0), y + 14.0),
            false => (x + IN, y + 14.0 + nth * (high + 10.0)),
        };
        let title = to.t(name);
        let place = Cell::new([left, top, part, high], Look::Pane, title);
        to.push(place.says(to.t(sub)).chosen(on).does(act("mind", id)));
        let mark = [left + 14.0, top + 16.0, 20.0, 20.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [left + 46.0, top + 10.0, part - 84.0, 19.0];
        to.push(Cell::new(place, words(14.5, true, false), title));
        let place = [left + 46.0, top + 29.0, part - 56.0, 17.0];
        to.push(Cell::new(place, words(12.0, false, true), to.t(sub)));
        if on {
            let mark = [left + part - 30.0, top + 14.0, 16.0, 16.0];
            to.push(Cell::new(mark, Look::Mark("check", Kind::Primary), ""));
        }
        let mut down = top + 58.0;
        for key in lines {
            let says = to.t(key);
            let tall = to.tall(says, 12.5, room);
            let mark = [left + 16.0, down + 2.0, 13.0, 13.0];
            to.push(Cell::new(mark, Look::Mark("check", Kind::Quiet), ""));
            let place = [left + 40.0, down, room, tall + 2.0];
            to.push(Cell::new(place, words(12.5, false, false), says));
            down += tall + 6.0;
        }
    }
    to.end("");
}

/// Ways of having the dock that are ready: each is put on whole.
fn moods(to: &mut Build) {
    use crate::assistant::moods::{changes, MOODS};
    to.section_that("sliders", to.t("moods.title"), to.t("moods.hint"));
    let many = if to.wide < 480.0 { 2 } else { 3 };
    let part = (to.wide - IN * 2.0 - 10.0 * (many as f32 - 1.0)) / many as f32;
    let [x, y, ..] = to.row(MOODS.len().div_ceil(many) as f32 * 50.0 + 18.0);
    for (nth, (id, key, glyph)) in MOODS.into_iter().enumerate() {
        let place = [
            x + IN + (nth % many) as f32 * (part + 10.0),
            y + 14.0 + (nth / many) as f32 * 50.0,
            part,
            42.0,
        ];
        let on = changes(id, to.now).is_empty();
        let kind = Kind::Plain;
        let cell = Cell::new(place, Look::Button { glyph, kind }, to.t(key));
        to.push(cell.chosen(on).does(act("mood", id)));
    }
    to.end("");
}

/// From the conversation to the rest of it, or back. It ends at `right`.
fn side_button(to: &mut Build, at: [f32; 2], glyph: &'static str, key: &str) -> f32 {
    beside(to, at, glyph, key, Act::Pref(Pref::Fold(MORE)))
}

/// A button that ends there; in a narrow window, only its glyph.
fn beside(to: &mut Build, [right, y]: [f32; 2], glyph: &'static str, key: &str, does: Act) -> f32 {
    let says = to.t(key);
    let kind = Kind::Plain;
    let (long, look) = match to.wide < 560.0 {
        true => (34.0, Look::Icon(glyph)),
        false => {
            let long = (to.measure)(says, 13.0, 600) + 52.0;
            (long, Look::Button { glyph, kind })
        }
    };
    let place = [right - long, y, long, 32.0];
    to.push(Cell::new(place, look, says).does(does));
    right - long
}

/// Whether the proposal is part of what is being talked about.
fn talking(talk: &Talk) -> bool {
    talk.ready == Some(true) && !talk.said.is_empty()
}

/// The parts of Booki its plan may help in, each with what goes from there.
fn helps(to: &mut Build) {
    use crate::assistant::help::Part;
    to.section_that("sparkles", to.t("help.title"), to.t("help.calm"));
    for part in Part::ALL {
        let (path, label, hint) = match part {
            Part::Search => ("aiHelp.search", "help.search", "help.searchHint"),
            Part::Clip => ("aiHelp.clip", "help.clip", "help.clipHint"),
            Part::Day => ("aiHelp.day", "help.day", "help.dayHint"),
        };
        to.toggle(path, true, to.t(label), to.t(hint));
    }
    to.end("");
}

/// What it does at once, and under it what came of it.
fn deeds(to: &mut Build) {
    to.section_that("sparkles", to.t("assist.can"), to.t("assist.calm"));
    let many = if to.wide < 480.0 { 1 } else { 2 };
    let room = to.wide - IN * 2.0;
    let part = (room - 10.0 * (many as f32 - 1.0)) / many as f32;
    let lines = 1 + (DEEDS.len() - 1).div_ceil(many);
    let [x, y, ..] = to.row(lines as f32 * 50.0 + 18.0);
    for (nth, (deed, key, glyph)) in DEEDS.into_iter().enumerate() {
        // The first one is what most people come for.
        let place = if nth == 0 {
            [x + IN, y + 14.0, room, 42.0]
        } else {
            let (column, line) = ((nth - 1) % many, 1 + (nth - 1) / many);
            let left = x + IN + column as f32 * (part + 10.0);
            [left, y + 14.0 + line as f32 * 50.0, part, 42.0]
        };
        let kind = if nth == 0 { Kind::Primary } else { Kind::Plain };
        let cell = Cell::new(place, Look::Button { glyph, kind }, to.t(key));
        to.push(cell.does(act("deed", deed)));
    }
    let talk = to.state.talk.clone();
    if !talking(&talk) {
        came(to, &talk);
    }
    to.end("");
}

/// What was done, with the way back, or what would be.
fn came(to: &mut Build, talk: &Talk) {
    if let Some(why) = talk.well {
        told(to, to.t(why), None);
    }
    if let Some(before) = &talk.undo {
        told(
            to,
            to.t("assist.done"),
            Some((to.t("act.undo"), "ask-undo")),
        );
        if before["pinned"].is_array() {
            let all = pin_changes(&before["pinned"], &to.now["pinned"], to);
            changes(to, all);
            to.row_plain(8.0);
        }
    }
    if let Some(draft) = &talk.draft {
        proposal(to, draft, &talk.also);
    }
}

/// A line with a mark, and what can be done about it.
fn told(to: &mut Build, says: &str, does: Option<(&str, &'static str)>) {
    let room = to.wide - if does.is_some() { 180.0 } else { 64.0 };
    let tall = to.tall(says, 13.0, room).max(18.0) + 32.0;
    let [x, y, wide, _] = to.row(tall);
    let mark = [x + IN, y + 17.0, 16.0, 16.0];
    to.push(Cell::new(mark, Look::Mark("check", Kind::Primary), ""));
    let place = [x + 46.0, y + 16.0, room, tall - 30.0];
    to.push(Cell::new(place, words(13.0, true, false), says));
    if let Some((label, does)) = does {
        let long = (to.measure)(label, 13.0, 600) + 32.0;
        let look = Look::Button {
            glyph: "",
            kind: Kind::Plain,
        };
        let place = [x + wide - long - IN, y + 9.0, long, 32.0];
        to.push(Cell::new(place, look, label).does(act(does, "")));
    }
}

/// Each change in its line; many of them, after a few are asked for.
fn changes(to: &mut Build, mut all: Vec<(&'static str, String)>) {
    const FEW: usize = 4;
    const ALL: &str = "assist-changes";
    let many = all.len();
    let folds = many > FEW + 1;
    if folds && !to.state.open.contains(ALL) {
        all.truncate(FEW);
    }
    let seen = all.len();
    for (glyph, says) in all {
        let room = to.wide - 64.0;
        let tall = to.tall(&says, 13.0, room);
        let [x, y, ..] = to.row_plain(tall + 12.0);
        let mark = [x + IN, y + 7.0, 15.0, 15.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [x + 46.0, y + 5.0, room, tall + 2.0];
        to.push(Cell::new(place, words(13.0, false, false), says));
    }
    if folds {
        let [x, y, ..] = to.row_plain(34.0);
        let says = match many - seen {
            0 => to.t("assist.fewer").to_string(),
            more => to.words.with("assist.moreChanges", "n", &more.to_string()),
        };
        let long = (to.measure)(&says, 13.0, 600) + 28.0;
        let look = Look::Button {
            glyph: "",
            kind: Kind::Quiet,
        };
        let cell = Cell::new([x + 32.0, y + 2.0, long, 28.0], look, says);
        to.push(cell.does(Act::Pref(Pref::Fold(ALL))));
    }
}

/// What it is for, where the key stays and how it ends, before asking for it.
fn connect(to: &mut Build) {
    let talk = to.state.talk.clone();
    if talk.gone {
        to.notice(1, to.t("assist.disconnected"), None);
    }
    to.section_that("lock", to.t("assist.setup"), to.t("assist.setupHint"));
    let label = (to.t("assist.step1"), to.t("assist.step1Hint"));
    let page = "https://opencode.ai/console";
    let open = Act::Launch(page.into(), Vec::new());
    to.button(label, to.t("assist.getKey"), Kind::Plain, open);
    let wrong = to.state.writing == "key" && {
        let typed = to.state.written.trim();
        typed.chars().count() > 3 && !is_key(typed)
    };
    let hint = match &talk.trouble {
        _ if wrong => to.t("assist.err.shape").to_string(),
        Some(why) => to.words.get(&format!("assist.err.{why}")).into(),
        None => to.t("assist.step2Hint").into(),
    };
    let place = to.line(to.t("assist.step2"), &hint, [to.wide - 32.0, 34.0]);
    let says = to.t(if talk.busy {
        "assist.checking"
    } else {
        "assist.connect"
    });
    let long = (to.measure)(says, 13.0, 600) + 36.0;
    let field = [place[0], place[1], place[2] - long - 8.0, 34.0];
    to.field("key", field, to.t("assist.key"), "");
    let go = [place[0] + place[2] - long, place[1], long, 34.0];
    let look = Look::Button {
        glyph: "",
        kind: Kind::Primary,
    };
    let cell = Cell::new(go, look, says);
    to.push(if talk.busy {
        cell
    } else {
        cell.does(act("key-give", ""))
    });
    for (glyph, fact) in [
        ("lock", "safeKept"),
        ("globe", "safeGoes"),
        ("undo", "safeEnds"),
    ] {
        let (title, says) = (
            to.words.get(&format!("assist.{fact}")),
            to.words.get(&format!("assist.{fact}Hint")),
        );
        let room = to.wide - 64.0;
        let tall = to.tall(says, 12.0, room);
        let [x, y, ..] = to.row(tall + 40.0);
        let mark = [x + 16.0, y + 13.0, 16.0, 16.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [x + 46.0, y + 11.0, room, 18.0];
        to.push(Cell::new(place, words(13.0, true, false), title));
        let place = [x + 46.0, y + 30.0, room, tall + 2.0];
        to.push(Cell::new(place, words(12.0, false, true), says));
    }
    let about = "https://opencode.ai/docs/go/";
    let place = to.row(42.0);
    let cell = Cell::new(place, Look::Leads, to.t("assist.about"));
    to.push(cell.does(Act::Launch(about.into(), Vec::new())));
}

/// How OpenCode writes its keys. Nothing else is ever sent.
pub(crate) fn is_key(text: &str) -> bool {
    let rest = text.strip_prefix("oc_");
    rest.is_some_and(|rest| rest.chars().count() >= 17 && !rest.contains(char::is_whitespace))
}

/// The conversation has the page for itself: who she is and what she does stay
/// over it, and where to write under it.
fn talk(to: &mut Build) {
    const FOOT: f32 = 92.0;
    let talk = to.state.talk.clone();
    let written = match to.state.writing {
        "ask" => to.state.written.as_str(),
        _ => "",
    };
    let state = talk.state(written);
    head(to, &talk, state);
    to.pin();
    // In the middle of it, no wider than what is read well.
    let all = to.wide;
    to.wide = all.min(820.0);
    to.x += (all - to.wide) / 2.0;
    to.y += 10.0;
    if talk.said.is_empty() {
        welcome(to, state);
    } else {
        said(to, &talk, state);
    }
    // First she speaks, and then there is what she proposes.
    if !talk.busy && talk.typed.is_none() {
        let wrong = talk.trouble.as_ref().filter(|_| talk.said.is_empty());
        if let Some(why) = wrong {
            let says = to.words.get(&format!("assist.err.{why}"));
            hers(to, |to| aside(to, "alert", says, None));
        }
        hers(to, |to| {
            after(to, &talk);
            if !talking(&talk) {
                came(to, &talk);
            }
        });
        follow(to, &talk.next);
    }
    to.foot = FOOT;
    compose(to, &talk, to.high - FOOT);
}

/// What comes of what she said is under it, on a card of its own.
fn hers(to: &mut Build, puts: impl FnOnce(&mut Build)) {
    let (x, y, wide) = (to.x, to.y, to.wide);
    let had = to.cells.len();
    (to.x, to.wide) = (x + HERS, ((wide - HERS) * 0.86).max(340.0).min(wide - HERS));
    to.open();
    puts(to);
    to.end("");
    (to.x, to.wide) = (x, wide);
    if to.cells.len() == had {
        to.y = y;
    }
}

/// The same talk by the dock: only what is said and what comes of it. Where it
/// is asked stays under it, and is told by `asks`.
pub(crate) fn small(to: &mut Build) {
    let talk = to.state.talk.clone();
    to.open();
    let state = talk.state(&to.state.written);
    if talk.said.is_empty() {
        welcome(to, state);
    } else {
        said(to, &talk, state);
    }
    if !talk.busy && talk.typed.is_none() {
        if let Some(why) = talk.trouble.as_ref().filter(|_| talk.said.is_empty()) {
            let says = to.words.get(&format!("assist.err.{why}"));
            aside(to, "alert", says, None);
        }
        if talking(&talk) {
            after(to, &talk);
            follow(to, &talk.next);
        } else {
            came(to, &talk);
        }
    }
    to.end("");
    // It is on its panel, not on a card of a page.
    to.cells.retain(|cell| cell.look != Look::Card);
}

/// Where it is asked, by the dock: from `y` on, as wide as it is.
pub(crate) fn asks(to: &mut Build, y: f32, dictates: bool) {
    let talk = &to.state.talk;
    let side = 38.0;
    let mut end = to.x + to.wide - IN - side;
    let (says, does) = if talk.busy {
        ("clip.cancel", "ask-stop")
    } else {
        ("assist.send", "ask")
    };
    let look = Look::Send(talk.busy);
    let hint = to.t(if talk.draft.is_some() && talk.typed.is_none() {
        "assist.more"
    } else {
        "assist.placeholder"
    });
    let send = Cell::new([end, y + 12.0, side, side], look, to.t(says));
    to.push(send.does(act(does, "")).stays());
    if dictates {
        end -= side + 2.0;
        let place = [end, y + 12.0, side, side];
        let mic = Cell::new(place, Look::Icon("mic"), to.t("hex.dictate"));
        to.push(mic.does(Act::Dictate).stays());
    }
    let place = [to.x + IN, y + 12.0, end - to.x - 26.0, side];
    to.push(Cell::new(place, Look::Field, hint).stays());
}

/// By the dock there is less room.
const SMALL: f32 = 400.0;

/// She, in the middle, with something to begin with.
fn welcome(to: &mut Build, state: State) {
    let hour = to.eyes.now.hour;
    let greets = to.t(match hour {
        5..12 => "assist.greet.morning",
        12..20 => "assist.greet.afternoon",
        _ => "assist.greet.evening",
    });
    let small = to.wide < SMALL;
    let side = if small { 84.0 } else { 104.0 };
    let less = 104.0 - side;
    let [x, y, wide, _] = to.row_plain(196.0 - less);
    let less = y - less;
    let place = [x + (wide - side) / 2.0, y + 20.0, side, side];
    to.push(Cell::new(place, Look::Capy(state), ""));
    let middle = |size, bold, quiet| Look::Words {
        size,
        bold,
        quiet,
        middle: true,
    };
    let place = [x + IN, less + 134.0, wide - IN * 2.0, 28.0];
    to.push(Cell::new(place, middle(20.0, true, false), greets));
    let place = [x + IN, less + 164.0, wide - IN * 2.0, 20.0];
    to.push(Cell::new(
        place,
        middle(13.0, false, true),
        to.t("assist.greet.ask"),
    ));
    let mut all = ideas(to);
    if small && to.state.talk.ready == Some(true) {
        all.truncate(3);
    }
    let many = if to.wide < 480.0 { 1 } else { 2 };
    let part = (wide - IN * 2.0 - 10.0 * (many as f32 - 1.0)) / many as f32;
    let [x, y, ..] = to.row_plain(all.len().div_ceil(many) as f32 * 58.0 + 8.0);
    for (nth, (glyph, says, does)) in all.into_iter().enumerate() {
        let place = [
            x + IN + (nth % many) as f32 * (part + 10.0),
            y + 6.0 + (nth / many) as f32 * 58.0,
            part,
            50.0,
        ];
        to.push(Cell::new(place, Look::Idea(glyph), says).does(does));
    }
}

/// What this dock could do with now, before what anyone may wish.
fn ideas(to: &Build) -> Vec<(&'static str, String, Act)> {
    if to.state.talk.ready != Some(true) {
        // What she does with no account, and how to talk with her.
        let deeds = DEEDS.into_iter().take(4);
        let deeds = deeds.map(|(deed, key, glyph)| (glyph, to.t(key).into(), act("deed", deed)));
        let mut all: Vec<_> = deeds.collect();
        if to.state.talk.ready == Some(false) && wants_ai(to) {
            let goes = Act::Pref(Pref::Go("assistant"));
            all.push(("lock", to.t("assist.connectFirst").into(), goes));
        }
        return all;
    }
    let pins = to.now["pinned"].as_array();
    let pins = || pins.into_iter().flatten();
    let inside = |pin: &'_ Value| pin["children"].as_array().cloned().unwrap_or_default();
    let has = |widget: &str| {
        let is = |pin: &Value| pin["widget"] == widget;
        pins().any(|pin| is(pin) || inside(pin).iter().any(is))
    };
    let mut all = Vec::new();
    let gone = to.state.facts.missing.len();
    if gone > 0 {
        let says = to.words.with("assist.idea.gone", "n", &gone.to_string());
        all.push(("check", says, act("deed", "fix")));
    }
    let loose = pins().filter(|pin| pin["kind"] == "app").count();
    if loose > 8 {
        let says = to.words.with("assist.idea.loose", "n", &loose.to_string());
        all.push(("sparkles", says, act("deed", "tidy")));
    }
    let wish = |glyph, key: &str| {
        let says = to.words.get(key).to_string();
        let does = act("ask", &says);
        (glyph, says, does)
    };
    let hour = to.eyes.now.hour;
    let night = !(7..20).contains(&hour) && to.text("theme", "system") != "dark";
    if night {
        all.push(wish("moon", "assist.idea.night"));
    }
    if !has("weather") {
        all.push(wish("widgets", "assist.idea.weather"));
    }
    all.push(wish("bell", "assist.wish2"));
    all.push(wish("folder", "assist.wish1"));
    if !night {
        // The other one is much the same.
        all.push(wish("sliders", "assist.wish3"));
    }
    all.push(wish("timer", "assist.idea.focus"));
    all.truncate(4);
    all
}

/// What she is doing, in words.
pub(crate) const fn does(state: State) -> &'static str {
    match state {
        State::Calm | State::Pleased => "assist.is.ready",
        State::Listens => "assist.is.listens",
        State::Thinks => "assist.is.thinks",
        State::Talks => "assist.is.talks",
        State::Writes => "assist.is.writes",
        State::Unsure => "assist.is.unsure",
        State::Asleep => "assist.is.asleep",
    }
}

/// Who one speaks with, and what she is doing.
fn head(to: &mut Build, talk: &Talk, state: State) {
    let [x, y, right] = [to.x, to.y - 6.0, to.x + to.wide];
    let chip = [x, y, 40.0, 40.0];
    to.push(Cell::new(
        chip,
        Look::Emblem("sparkles", super::hue("assistant")),
        "",
    ));
    let mut end = side_button(to, [right, y + 4.0], "settings", "assist.toMore");
    if !talk.said.is_empty() {
        let new = act("ask-new", "");
        end = beside(to, [end - 8.0, y + 4.0], "plus", "assist.begin", new);
    }
    let room = end - x - 66.0;
    let name = [x + 54.0, y - 2.0, room, 24.0];
    to.push(Cell::new(
        name,
        words(19.0, true, false),
        to.t("assist.title"),
    ));
    let place = [x + 54.0, y + 22.0, room, 18.0];
    to.push(Cell::new(
        place,
        words(12.5, false, true),
        to.t(does(state)),
    ));
    to.y = y + 54.0;
    let line = [x, to.y - 1.0, to.wide, 1.0];
    to.push(Cell::new(line, Look::Line, ""));
}

/// What they have said. She is beside the last thing of hers, where one looks.
fn said(to: &mut Build, talk: &Talk, state: State) {
    let last = talk.said.len() - 1;
    let live = (talk.busy && !talk.live.is_empty()).then(|| (true, talk.live.clone()));
    let all: Vec<&(bool, String)> = talk.said.iter().chain(&live).collect();
    let waits = talk.busy && live.is_none();
    let wrong = talk.trouble.as_ref().filter(|_| !talk.busy);
    let here = all.iter().rposition(|(its, _)| *its);
    let here = here.filter(|_| !waits && wrong.is_none());
    for (nth, (its, says)) in all.iter().enumerate() {
        let new = *its && if talk.busy { nth > last } else { nth == last };
        // The bubble has the room it will need: only the words come.
        let typed = talk.typed.filter(|_| new).unwrap_or(usize::MAX);
        let face = (here == Some(nth)).then_some(state);
        bubble(to, *its, says, typed, face);
    }
    if waits {
        let [x, y, ..] = to.row_plain(FACE + 14.0);
        to.push(Cell::new(
            [x + IN, y + 7.0, FACE, FACE],
            Look::Capy(state),
            "",
        ));
        let place = [x + HERS, y + 14.0, 66.0, 36.0];
        to.push(Cell::new(place, Look::Bubble(false), ""));
        to.push(Cell::new(place, Look::Dots, to.t("assist.is.thinks")));
    }
    if let Some(why) = wrong {
        let says = to.words.get(&format!("assist.err.{why}"));
        bubble(to, true, says, usize::MAX, Some(State::Unsure));
    }
    to.row_plain(8.0);
}

/// Her face beside what she says, and where what she says begins.
const FACE: f32 = 50.0;
const HERS: f32 = 74.0;

/// What one of them said: the person at the right, she at the left.
fn bubble(to: &mut Build, its: bool, says: &str, typed: usize, face: Option<State>) {
    let most = (to.wide - HERS) * 0.86;
    let parts: Vec<&str> = says
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let widest = parts.iter().map(|part| (to.measure)(part, 13.0, 400));
    let long = (widest.fold(0.0, f32::max) + 34.0).min(most);
    let room = long - 32.0;
    let talls: Vec<f32> = parts
        .iter()
        .map(|part| to.tall(part, 13.0, room - 1.0))
        .collect();
    let gaps = parts.len().saturating_sub(1) as f32 * 6.0;
    let tall = talls.iter().sum::<f32>() + gaps;
    let least = face.map_or(0.0, |_| FACE + 14.0);
    let whole = (tall + 30.0).max(least);
    let [x, y, wide, _] = to.row_plain(whole);
    if let Some(state) = face {
        let place = [x + IN, y + 7.0, FACE, FACE];
        to.push(Cell::new(place, Look::Capy(state), ""));
    }
    let y = y + (whole - tall - 30.0) / 2.0;
    let left = if its { x + HERS } else { x + wide - long - IN };
    let place = [left, y + 8.0, long, tall + 20.0];
    to.push(Cell::new(place, Look::Bubble(!its), ""));
    let mut down = y + 17.0;
    let mut left_to_see = typed;
    for (part, tall) in parts.iter().zip(talls) {
        let seen: String = part.chars().take(left_to_see).collect();
        left_to_see = left_to_see.saturating_sub(part.chars().count() + 1);
        if seen.is_empty() {
            break;
        }
        let place = [left + 16.0, down, room, tall + 2.0];
        to.push(Cell::new(place, words(13.0, false, false), seen));
        down += tall + 6.0;
    }
}

/// Something Booki says of the talk, with what can be done about it.
fn aside(to: &mut Build, glyph: &'static str, says: &str, does: Option<(&str, Act)>) {
    let long = does
        .as_ref()
        .map_or(0.0, |(label, _)| (to.measure)(label, 13.0, 600) + 42.0);
    let room = to.wide - 64.0 - long;
    let tall = to.tall(says, 13.0, room);
    let [x, y, wide, _] = to.row((tall + 26.0).max(if long > 0.0 { 50.0 } else { 0.0 }));
    let high = (tall + 26.0).max(if long > 0.0 { 50.0 } else { 0.0 });
    let mark = [x + IN, y + (high - 15.0) / 2.0, 15.0, 15.0];
    to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
    let place = [x + 44.0, y + (high - tall) / 2.0 - 1.0, room, tall + 2.0];
    to.push(Cell::new(place, words(13.0, false, false), says));
    if let Some((label, does)) = does {
        let look = Look::Button {
            glyph: "",
            kind: Kind::Plain,
        };
        let place = [x + wide - long, y + (high - 32.0) / 2.0, long - IN, 32.0];
        to.push(Cell::new(place, look, label).does(does));
    }
}

/// What comes of what she said.
fn after(to: &mut Build, talk: &Talk) {
    if let Some((_, many)) = &talk.wider {
        let says = to.words.with("assist.widerHint", "n", &many.to_string());
        let label = (to.t("assist.wider"), says.as_str());
        to.button(
            label,
            to.t("assist.widerYes"),
            Kind::Primary,
            act("ask-wide", ""),
        );
        let place = to.row(40.0);
        to.push(Cell::new(place, Look::Leads, to.t("assist.widerNo")).does(act("ask-narrow", "")));
    }
    if let Some(page) = talk.page {
        // The place it speaks of, a click away.
        let name = super::title_of(page).map_or("", |key| to.t(key));
        let place = to.row(42.0);
        let says = to.words.with("assist.goto", "page", name);
        let cell = Cell::new(place, Look::Leads, says);
        to.push(cell.does(Act::Pref(Pref::Go(page))));
    }
    for like in &talk.learned {
        let says = to.words.with("assist.learned", "what", like);
        let forget = Some((to.t("assist.forget"), act("memory-drop", like)));
        aside(to, "sparkles", &says, forget);
    }
    if talk.nothing {
        // It may say otherwise: this is what Booki knows.
        aside(to, "info", to.t("assist.nothing"), None);
    }
    if talking(talk) {
        came(to, talk);
    }
}

/// Where it is asked.
fn compose(to: &mut Build, talk: &Talk, y: f32) {
    let first = to.cells.len();
    let hint = to.t(if talk.draft.is_some() && talk.typed.is_none() {
        "assist.more"
    } else {
        "assist.placeholder"
    });
    let (side, wide) = (42.0, to.wide);
    to.field("ask", [to.x, y + 14.0, wide - side - 10.0, side], hint, "");
    let place = [to.x + wide - side, y + 14.0, side, side];
    let (says, does) = if talk.busy {
        ("clip.cancel", "ask-stop")
    } else {
        ("assist.send", "ask")
    };
    let cell = Cell::new(place, Look::Send(talk.busy), to.t(says));
    to.push(cell.does(act(does, "")));
    let place = [to.x + 2.0, y + 62.0, wide, 16.0];
    to.push(Cell::new(
        place,
        words(11.0, false, true),
        to.t("assist.foot"),
    ));
    to.cells[first..]
        .iter_mut()
        .for_each(|cell| cell.fixed = true);
}

/// What it knows of the person, each line with its way out.
fn memory(to: &mut Build) {
    let all = to.state.talk.memory.clone();
    let places = to.state.talk.places.clone();
    let hint = to.t(if all.is_empty() && places.is_empty() {
        "assist.memoryNone"
    } else {
        "assist.memoryHint"
    });
    if !to.fold("memory", to.t("assist.memory"), hint) {
        return;
    }
    for like in &all {
        to.button(
            (like, ""),
            to.t("assist.forget"),
            Kind::Plain,
            act("memory-drop", like),
        );
    }
    for (app, group, goes) in &places {
        let key = if *goes {
            "assist.placed"
        } else {
            "assist.unplaced"
        };
        let says = to.words.with(key, "app", app).replace("{group}", group);
        let about = serde_json::json!([app, group, goes]).to_string();
        let drop = act("place-drop", &about);
        to.button((&says, ""), to.t("assist.forget"), Kind::Plain, drop);
    }
    if all.is_empty() && places.is_empty() {
        super::told::empty(to, to.t("assist.memoryHow"));
    }
}

/// How the dock was before each time it was changed for the person.
fn pasts(to: &mut Build) {
    let all = to.state.talk.past.clone();
    if all.is_empty() || !to.fold("past", to.t("assist.past"), to.t("assist.pastHint")) {
        return;
    }
    let now = to.eyes.now.ms;
    for (at, many) in all.into_iter().rev() {
        let when = to.words.ago(now, at);
        let has = to.words.with("assist.pastHas", "n", &many.to_string());
        let back = act("past-back", &at.to_string());
        to.button((&when, &has), to.t("assist.pastBack"), Kind::Plain, back);
    }
}

/// How it may go on: what it thinks comes next.
fn follow(to: &mut Build, next: &[String]) {
    if next.is_empty() {
        return;
    }
    let all: Vec<(String, Kind, Act)> = next
        .iter()
        .map(|says| (says.clone(), Kind::Plain, act("ask", says)))
        .collect();
    let room = to.wide - IN * 2.0;
    let long: Vec<f32> = all
        .iter()
        .map(|(says, ..)| ((to.measure)(says, 13.0, 600) + 28.0).min(room))
        .collect();
    let (mut places, mut left, mut line) = (Vec::new(), 0.0, 0.0);
    for long in long {
        if left > 0.0 && left + long > room {
            (left, line) = (0.0, line + 1.0);
        }
        places.push([left, line * 38.0, long, 32.0]);
        left += long + 8.0;
    }
    let [x, y, ..] = to.row_plain(line * 38.0 + 46.0);
    for ((says, kind, does), [left, down, long, tall]) in all.into_iter().zip(places) {
        let place = [x + IN + left, y + down, long, tall];
        let look = Look::Button { glyph: "", kind };
        to.push(Cell::new(place, look, says).does(does));
    }
}

/// How it would be, what changes, and the two answers.
fn proposal(to: &mut Build, (pins, settings): &(Option<Value>, Map<String, Value>), also: &[Also]) {
    let mut next = to.now.clone();
    for (key, value) in settings {
        super::build::put(&mut next, key, value.clone());
    }
    if let Some(pins) = pins {
        let base = to.state.talk.base.as_ref().unwrap_or(&to.now["pinned"]);
        next["pinned"] = care::rebased(base, pins.clone(), &to.now["pinned"]);
    }
    // By the dock, the dock itself is there to be seen.
    if to.wide >= SMALL {
        let [x, y, wide, _] = to.row(122.0);
        if let Some(sample) = to.sample(&next) {
            let place = [x + 10.0, y + 10.0, wide - 20.0, 106.0];
            to.push(Cell::new(place, Look::Stage(sample), ""));
        }
    }
    let mut all = pin_changes(&to.now["pinned"], &next["pinned"], to);
    for (key, value) in settings {
        if let Some(says) = setting(to, key, value) {
            all.push(("sliders", says));
        }
    }
    all.extend(also.iter().map(|one| brings(to, one)));
    changes(to, all);
    let pins = |all: &Value| serde_json::from_value::<Vec<PinnedApp>>(all.clone());
    let takes = match (pins(&to.now["pinned"]), pins(&next["pinned"])) {
        (Ok(before), Ok(after)) => care::takes(&before, &after),
        _ => (0, 0),
    };
    let much = care::is_much(takes);
    if much {
        let many = takes.0.to_string();
        let says = to.words.with("assist.much", "n", &many);
        aside(
            to,
            "alert",
            &says.replace("{all}", &takes.1.to_string()),
            None,
        );
    }
    let sure = to
        .words
        .with("assist.acceptMuch", "n", &takes.0.to_string());
    let talks = talking(&to.state.talk);
    let mut all: Vec<(&'static str, String, Kind, &'static str)> = Vec::new();
    for (glyph, key, kind, does) in [
        ("check", "assist.accept", Kind::Primary, "ask-yes"),
        ("refresh", "assist.other", Kind::Plain, "ask-other"),
        ("", "assist.discard", Kind::Quiet, "ask-no"),
    ] {
        if does == "ask-other" && !talks {
            continue; // Booki knows one way
        }
        let says = if much && does == "ask-yes" {
            sure.clone()
        } else {
            to.t(key).to_string()
        };
        all.push((glyph, says, kind, does));
    }
    // What does not fit beside the rest goes under them.
    let room = to.wide - IN * 2.0;
    let (mut left, mut line) = (0.0, 0.0);
    let mut places = Vec::new();
    for (glyph, says, ..) in &all {
        let long = (to.measure)(says, 13.0, 600) + if glyph.is_empty() { 32.0 } else { 52.0 };
        let long = long.min(room);
        if left > 0.0 && left + long > room {
            (left, line) = (0.0, line + 1.0);
        }
        places.push([left, line * 38.0, long]);
        left += long + 8.0;
    }
    let [x, y, ..] = to.row_plain(54.0 + line * 38.0);
    for ((glyph, says, kind, does), [left, down, long]) in all.into_iter().zip(places) {
        let look = Look::Button { glyph, kind };
        let place = [x + IN + left, y + 11.0 + down, long, 32.0];
        to.push(Cell::new(place, look, says).does(act(does, "")));
    }
}

/// "09:00–18:00, mon tue wed".
fn when(to: &Build, at: &crate::assistant::Hours) -> String {
    let days = at.days.iter().map(|day| to.words.weekday_name(*day));
    let days: Vec<&str> = days.map(|day| day.trim_end_matches('.')).collect();
    format!("{}–{}, {}", at.from, at.to, days.join(" "))
}

/// What a proposal brings besides, as it is told.
fn brings(to: &Build, one: &Also) -> (&'static str, String) {
    let (glyph, key, name) = match one {
        Also::Task(text) => ("bell", "assist.do.task", text.clone()),
        Also::Note(text) => ("note", "assist.do.note", text.clone()),
        Also::Timer(minutes) => ("timer", "assist.do.timer", minutes.to_string()),
        Also::Profile(name) => ("copy", "assist.do.profile", name.clone()),
        Also::Born(name, None) => ("copy", "assist.do.born", name.clone()),
        Also::Born(name, Some(at)) => {
            let says = to.words.with("assist.do.born", "names", name);
            return ("copy", format!("{says} · {}", when(to, at)));
        }
        Also::Timed(name, at) => (
            "clock",
            "assist.do.timed",
            format!("{name} · {}", when(to, at)),
        ),
        Also::Update(names) if names.is_empty() => {
            return ("download", to.t("assist.do.updateAll").into());
        }
        Also::Update(names) => ("download", "assist.do.update", names.join(", ")),
        Also::Open(name, ..) => ("external", "assist.do.open", name.clone()),
    };
    (glyph, to.words.with(key, "names", &name))
}

/// The settings that are told with the words of their page.
const NAMES: [(&str, &str); 36] = [
    ("theme", "ap.theme"),
    ("surfaceStyle", "finish.title"),
    ("materialStrength", "dock.intensity"),
    ("surfaceColor", "surface.color"),
    ("accent", "ap.accent"),
    ("colorSource", "ap.accent"),
    ("iconSize", "ap.iconSize"),
    ("spacing", "ap.spacing"),
    ("cornerRadius", "ap.radius"),
    ("magnification", "be.magnify"),
    ("appTiles", "look.tiles"),
    ("showLabels", "be.showLabels"),
    ("showIndicators", "be.showIndicators"),
    ("edge", "be.position"),
    ("notchPosition", "be.position"),
    ("edgeGap", "be.edgeGap"),
    ("autoHideMode", "beh.hide"),
    ("autoHideDelay", "be.hideDelay"),
    ("hideInFullscreen", "be.hideInFullscreen"),
    ("overflowMode", "overhaul.overflow"),
    ("focusIfRunning", "be.focusRunning"),
    ("alwaysOnTop", "be.alwaysOnTop"),
    ("taskbarFollow", "be.taskbarFollow"),
    ("notchMode", "beh.hidden"),
    ("notchTrigger", "beh.show"),
    ("notchVisibility", "be.notchPresence"),
    ("notchMusic", "notch.music"),
    ("notchAgents", "be.notchAgents"),
    ("notchLive.media", "beh.liveMedia"),
    ("notchLive.timer", "beh.liveTimer"),
    ("notchLive.battery", "beh.liveBattery"),
    ("notchLive.volume", "beh.liveVolume"),
    ("notchLive.download", "beh.liveDownload"),
    ("notchLive.tray", "beh.liveTray"),
    ("notchLive.hideVideo", "presence.hideVideo"),
    ("suggestNext", "learn.next"),
];

fn setting(to: &Build, key: &str, value: &Value) -> Option<String> {
    let label = NAMES.iter().find(|(name, _)| *name == key)?.1;
    let text = value.as_str().unwrap_or("");
    let on = |on: bool| {
        to.t(if on {
            "integral.enabled"
        } else {
            "integral.disabled"
        })
    };
    let says = match (key, text) {
        // The colour is told, and that it is one's own goes without saying.
        ("colorSource", "custom") => return None,
        ("colorSource", from) => to.t(if from == "windows" {
            "assist.fromWindows"
        } else {
            "surface.wallpaper"
        }),
        ("theme", _) => to.words.of("theme", text, "system"),
        ("edge", _) => to.words.of("edge", text, "bottom"),
        ("surfaceStyle", _) => to.words.get(&format!("finish.{text}")),
        ("surfaceColor", "auto" | "accent" | "wallpaper") => {
            to.words.get(&format!("surface.{text}"))
        }
        ("notchPosition", "start") => to.t("be.notchStart"),
        ("notchPosition", "end") => to.t("be.notchEnd"),
        ("notchPosition", _) => to.t("be.notchCenter"),
        ("autoHideMode", "off") => to.t("beh.never"),
        ("autoHideMode", "edge") => to.t("beh.idle"),
        ("autoHideMode", _) => to.t("beh.covered"),
        ("overflowMode", "scroll") => to.t("overhaul.scroll"),
        ("overflowMode", _) => to.t("overhaul.adapt"),
        ("notchMode", "smart") => to.t("beh.dot"),
        ("notchMode", "floating") => to.t("beh.floating"),
        ("notchMode", _) => to.t("beh.attached"),
        ("notchTrigger", "hover") => to.t("notchPage.hover"),
        ("notchTrigger", _) => to.t("notchPage.click"),
        ("notchVisibility", _) => on(text != "always"),
        ("notchMusic", "playing") => to.t("notch.musicPlaying"),
        ("notchMusic", _) => to.t("notch.musicBrief"),
        ("materialStrength", _) => return Some(format!("{}: {value}%", to.t(label))),
        ("autoHideDelay", _) => return Some(format!("{}: {value} ms", to.t(label))),
        _ if value.is_number() => return Some(format!("{}: {value} px", to.t(label))),
        _ => match value.as_bool() {
            Some(is) => on(is),
            None => text,
        },
    };
    Some(format!("{}: {says}", to.t(label)))
}

/// A proposal as a short list: what comes, what goes, what moves.
fn pin_changes(before: &Value, after: &Value, to: &Build) -> Vec<(&'static str, String)> {
    struct Row<'v> {
        pin: &'v Value,
        group: Option<&'v str>,
    }
    fn rows(pins: &Value) -> Vec<Row<'_>> {
        let mut all = Vec::new();
        for pin in pins.as_array().into_iter().flatten() {
            all.push(Row { pin, group: None });
            for child in pin["children"].as_array().into_iter().flatten() {
                let group = pin["id"].as_str();
                all.push(Row { pin: child, group });
            }
        }
        all
    }
    let (was, now) = (rows(before), rows(after));
    let id = |pin: &Value| pin["id"].as_str().unwrap_or("").to_string();
    let find = |all: &[Row], pin: &Value| all.iter().position(|row| id(row.pin) == id(pin));
    let name = |pin: &Value| {
        let pin = serde_json::from_value(pin.clone()).unwrap_or_default();
        super::super::tiles::name_of(&pin, to.words)
    };
    let names = |all: &[&Value]| {
        all.iter()
            .map(|pin| name(pin))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let real = |pin: &Value| pin["kind"] != "separator" && pin["kind"] != "group";
    let mut all = Vec::new();
    let mut say = |glyph, key: &str, pins: Vec<&Value>| {
        if !pins.is_empty() {
            all.push((glyph, to.words.with(key, "names", &names(&pins))));
        }
    };
    let some = |from: &[Row], other: &[Row]| -> Vec<usize> {
        let fresh = |row: &Row| find(other, row.pin).is_none() && real(row.pin);
        (0..from.len()).filter(|at| fresh(&from[*at])).collect()
    };
    let new = some(&now, &was);
    say(
        "plus",
        "assist.do.add",
        new.into_iter().map(|at| now[at].pin).collect(),
    );
    // What was there twice is still there once.
    let place = |pin: &Value| {
        let path = pin["path"].as_str().filter(|path| !path.is_empty())?;
        Some(path.replace('/', "\\").to_lowercase())
    };
    let still = |pin: &Value| {
        let path = place(pin);
        path.is_some() && now.iter().any(|row| place(row.pin) == path)
    };
    let gone = some(&was, &now).into_iter().map(|at| was[at].pin);
    let (twice, gone): (Vec<&Value>, Vec<&Value>) = gone.partition(|pin| still(pin));
    say("trash", "assist.do.remove", gone);
    say("minus", "assist.do.twice", twice);
    let out = now.iter().filter(|row| {
        let old = find(&was, row.pin).map(|at| was[at].group.is_some());
        row.group.is_none() && old == Some(true)
    });
    say(
        "external",
        "assist.do.out",
        out.map(|row| row.pin).collect(),
    );
    for group in after
        .as_array()
        .into_iter()
        .flatten()
        .filter(|pin| pin["kind"] == "group")
    {
        let own = group["id"].as_str();
        let into = group["children"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|pin| {
                let old = find(&was, pin).map(|at| was[at].group);
                old != Some(own)
            });
        let into: Vec<&Value> = into.collect();
        if !into.is_empty() {
            let says = to.words.with("assist.do.group", "names", &names(&into));
            all.push(("folder", says.replace("{to}", &name(group))));
        }
    }
    for row in &now {
        let Some(old) = find(&was, row.pin).map(|at| was[at].pin) else {
            continue;
        };
        if old["name"] != row.pin["name"] {
            let says = to.words.with("assist.do.rename", "names", &name(old));
            all.push(("pencil", says.replace("{to}", &name(row.pin))));
        }
    }
    let order = |from: &[Row], other: &[Row]| -> Vec<String> {
        let same = from
            .iter()
            .filter(|row| find(other, row.pin).is_some_and(|at| other[at].group == row.group));
        same.map(|row| id(row.pin)).collect()
    };
    // With nothing else to tell, it was the lines or a group that opened.
    if order(&was, &now) != order(&now, &was) || (all.is_empty() && before != after) {
        all.push(("grid", to.t("assist.do.order").into()));
    }
    all
}

/// The plan that answers, how much of it is used, and which model.
fn plan(to: &mut Build) {
    let talk = to.state.talk.clone();
    to.section("shield", to.t("assist.plan"));
    let label = (to.t("assist.connected"), to.t("assist.keyHint"));
    to.button(
        label,
        to.t("assist.disconnect"),
        Kind::Plain,
        act("key-gone", ""),
    );
    if !talk.quota.is_empty() {
        let part = to.wide / talk.quota.len() as f32;
        let [x, y, ..] = to.row(76.0);
        for (nth, (label, percent, again)) in talk.quota.iter().enumerate() {
            let x = x + nth as f32 * part + 16.0;
            let wide = part - 32.0;
            let says = match label.as_str() {
                "5h" => to.t("assist.quota5h"),
                "week" => to.t("assist.quotaWeek"),
                "month" => to.t("assist.quotaMonth"),
                other => other,
            };
            let place = [x, y + 12.0, wide - 44.0, 18.0];
            to.push(Cell::new(place, words(12.5, true, false), says));
            let place = [x + wide - 44.0, y + 12.0, 44.0, 18.0];
            to.push(Cell::new(place, Look::Side, format!("{percent:.0}%")));
            let red = (*percent >= 90.0).then_some([224, 82, 82]);
            let bar = Look::Bar(percent / 100.0, red);
            to.push(Cell::new([x, y + 34.0, wide, 8.0], bar, ""));
            let place = [x, y + 47.0, wide, 16.0];
            to.push(Cell::new(place, words(11.0, false, true), &**again));
        }
    }
    let far = to.on("assistantGlobal", false);
    let offered: Vec<&Model> = talk.models.iter().filter(|one| far || !one.far).collect();
    if let Some(auto) = offered.iter().find(|one| !one.far) {
        let mut all = vec![(
            json!(""),
            format!("{} · {}", to.t("assist.modelAuto"), auto.name),
        )];
        all.extend(offered.iter().map(|one| {
            let far = one.far.then(|| to.t("assist.far").to_string());
            let mut says = one.name.clone();
            for more in weighs(one, auto, to.words).into_iter().chain(far) {
                says += &format!(" · {more}");
            }
            (json!(one.id), says)
        }));
        let choice = super::build::Choice {
            path: "assistantModel",
            all,
            now: json!(to.text("assistantModel", "")),
        };
        to.choose(choice, to.t("assist.model"), to.t("assist.modelHint"));
    }
    let texts = (to.t("assist.global"), to.t("assist.globalHint"));
    to.switch(far, act("far", ""), texts.0, texts.1);
    if to.state.asks.as_deref() == Some("far") {
        // What is processed far away needs a yes of its own.
        let label = (to.t("assist.globalAsk"), to.t("assist.globalWarn"));
        to.button(
            label,
            to.t("assist.globalYes"),
            Kind::Primary,
            act("far-yes", ""),
        );
        let no = Act::Pref(Pref::Do("terms-no", String::new()));
        let place = to.row(40.0);
        to.push(Cell::new(place, Look::Leads, to.t("clip.cancel")).does(no));
    }
}

/// What goes with a question, first plainly and then exactly as it goes.
fn sends(to: &mut Build) {
    if !to.fold("sends", to.t("assist.sends"), to.t("assist.sendsHint")) {
        return;
    }
    let sent = to.state.talk.sends.clone().unwrap_or(Value::Null);
    let names = |all: &Value| -> String {
        let all = all.as_array().into_iter().flatten();
        let all = all.flat_map(|one| {
            let inside = one["items"].as_array().into_iter().flatten();
            std::iter::once(one).chain(inside)
        });
        let some: Vec<&str> = all
            .filter(|one| one["kind"] != "widget")
            .filter_map(|one| one["name"].as_str())
            .collect();
        let rest = some.len().saturating_sub(12);
        let mut says = some.iter().take(12).copied().collect::<Vec<_>>().join(", ");
        if rest > 0 {
            says += " ";
            says += &to.words.with("assist.sendsRest", "n", &rest.to_string());
        }
        says
    };
    let more = sent["otherApps"].as_u64().unwrap_or(0);
    let mut apps = names(&sent["available"]);
    if more > 0 {
        apps += "\n";
        apps += &to.words.with("assist.sendsMore", "n", &more.to_string());
    }
    let all = [
        ("check", "assist.sendsAsk", String::new()),
        ("check", "assist.sendsDock", names(&sent["dock"])),
        ("check", "assist.sendsApps", apps),
        ("check", "assist.sendsLook", String::new()),
        ("x", "assist.sendsNever", String::new()),
    ];
    for (glyph, key, says) in all {
        let room = to.wide - 64.0;
        let title = to.tall(to.t(key), 13.0, room);
        let lines = says.split('\n').filter(|line| !line.is_empty());
        let tall: f32 = lines.map(|line| to.tall(line, 12.0, room)).sum();
        let [x, y, ..] = to.row(title + tall + 24.0);
        let mark = [x + IN, y + 13.0, 14.0, 14.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [x + 46.0, y + 11.0, room, title + 1.0];
        to.push(Cell::new(place, words(13.0, true, false), to.t(key)));
        if !says.is_empty() {
            let place = [x + 46.0, y + 12.0 + title, room, tall + 2.0];
            to.push(Cell::new(place, words(12.0, false, true), says));
        }
    }
    super::told::empty(to, to.t("assist.privacy"));
    for (key, does) in [
        ("assist.sendsRaw", act("sends-copy", "")),
        (
            "plugins.termsLink",
            Act::Launch(super::tools::TERMS.into(), Vec::new()),
        ),
    ] {
        let place = to.row(42.0);
        to.push(Cell::new(place, Look::Leads, to.t(key)).does(does));
    }
    if to.state.open.contains("sends-raw") {
        let text = serde_json::to_string_pretty(&sent).unwrap_or_default();
        let lines = text.lines().count().min(400);
        let tall = lines as f32 * 15.0;
        let [x, y, wide, _] = to.row(tall + 24.0);
        for (nth, line) in text.lines().take(400).enumerate() {
            let inset = (line.len() - line.trim_start().len()) as f32 * 6.0;
            let place = [
                x + 16.0 + inset,
                y + 12.0 + nth as f32 * 15.0,
                wide - 32.0 - inset,
                15.0,
            ];
            to.push(Cell::new(
                place,
                words(11.0, false, true),
                line.trim_start(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::words::words as words_of;
    use super::super::tests::{drawn, see};
    use super::super::Prefs;
    use super::*;

    fn at_ready(ready: bool) -> Prefs {
        let mut prefs = Prefs {
            page: "assistant",
            ..Default::default()
        };
        prefs.talk.ready = Some(ready);
        prefs
    }

    #[test]
    fn a_model_says_how_much_more_of_the_plan_it_takes() {
        let model = |takes| Model {
            id: "m".into(),
            name: "M".into(),
            far: false,
            takes,
        };
        let words = words_of("en");
        let says = |takes| weighs(&model(takes), &model(Some(2.0)), words);
        assert_eq!(says(Some(2.4)), None, "about the same");
        assert_eq!(says(None), None, "it is not known");
        assert!(says(Some(12.0)).unwrap().contains('6'));
        assert!(says(Some(5.0)).unwrap().contains("2.5"));
        assert!(says(Some(0.2)).unwrap().contains("10"));
    }

    #[test]
    fn only_what_looks_like_a_key_is_one() {
        assert!(is_key("oc_sk_0123456789abcdef"));
        for text in [
            "",
            "sk-ant-0123456789abcdef",
            "oc_short",
            "oc_sk_0123456789 abcdef",
        ] {
            assert!(!is_key(text), "{text}");
        }
    }

    #[test]
    fn a_key_that_is_written_is_never_shown() {
        let now = serde_json::to_value(crate::config::Config::default()).unwrap();
        let mut prefs = at_ready(false);
        prefs.writing = "key";
        prefs.written = "oc_sk_0123456789abcdef".into();
        let sheet = drawn(&prefs, &now, 900.0, "en");
        let field = sheet.field.as_ref().unwrap();
        assert!(!field.text().contains("oc_"), "{}", field.text());
        assert!(
            !format!("{sheet:?}").contains("oc_sk_0"),
            "not even in a log"
        );
    }

    #[test]
    fn a_proposal_tells_what_comes_goes_and_moves() {
        let app = |id: &str| json!({ "id": id, "kind": "app", "name": id });
        let before = json!([app("a"), app("b"), { "id": "g", "kind": "group", "name": "G", "children": [app("c")] }]);
        let after = json!([app("c"), app("a"), { "id": "g", "kind": "group", "name": "G", "children": [app("n")] }]);
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["pinned"] = before;
        let mut prefs = at_ready(true);
        prefs.talk.said = vec![(false, "tidy".into()), (true, "Like this".into())];
        prefs.talk.draft = Some((
            Some(after),
            [("iconSize".to_string(), json!(56))].into_iter().collect(),
        ));
        prefs.talk.nothing = true;
        prefs.talk.next = vec!["Now a note".into()];
        prefs.talk.page = Some("notch");
        prefs.talk.wider = Some(("tidy".into(), 9));
        prefs.talk.also = vec![
            Also::Task("Call Ana 09:30".into()),
            Also::Note("Shopping".into()),
            Also::Timer(25),
            Also::Profile("Work".into()),
            Also::Born(
                "Work".into(),
                Some(crate::assistant::Hours {
                    from: "09:00".into(),
                    to: "18:00".into(),
                    days: vec![1, 2],
                }),
            ),
            Also::Update(vec!["Paint".into()]),
            Also::Open("Paint".into(), "x".into(), Vec::new()),
        ];
        prefs.open.insert("assist-changes");
        for lang in ["en", "es", "de"] {
            drawn(&prefs, &now, 720.0, lang);
        }
        let sheet = drawn(&prefs, &now, 900.0, "en");
        let has = |text: &str| sheet.cells.iter().any(|cell| cell.name == text);
        for text in [
            "Add: n",
            "Remove: b",
            "Out of its group: c",
            "Into “G”: n",
            "Icon size: 56 px",
            "To do: Call Ana 09:30",
            "Start focusing: 25 min",
            "New profile: Work · 09:00–18:00, Mon Tue",
            "Update: Paint",
            "Open Notch and notices",
            "Now a note",
            "New conversation",
            "Another idea",
        ] {
            assert!(has(text), "{text}");
        }
    }

    #[test]
    fn what_was_done_is_told_with_the_way_back_and_needs_no_key() {
        let app =
            |id: &str, path: &str| json!({ "id": id, "kind": "app", "name": id, "path": path });
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["pinned"] = json!([app("b", "b.exe"), app("a", "a.exe")]);
        let mut prefs = at_ready(false);
        let before = json!([app("a", "a.exe"), app("b", "b.exe"), app("again", "A.exe")]);
        prefs.talk.undo = Some(json!({ "pinned": before }));
        for lang in ["en", "es", "de", "fr", "pt"] {
            for wide in [420.0, 900.0] {
                drawn(&prefs, &now, wide, lang);
            }
        }
        let sheet = drawn(&prefs, &now, 900.0, "en");
        let does = |what: &'static str, about: &str| {
            let act = Some(act(what, about));
            sheet.cells.iter().any(|cell| cell.act == act)
        };
        for (deed, ..) in DEEDS {
            assert!(does("deed", deed), "{deed}");
        }
        assert!(does("ask-undo", ""));
        let has = |text: &str| sheet.cells.iter().any(|cell| cell.name == text);
        assert!(has("Take off, it is there twice: again") && has("Change the order"));
    }

    #[test]
    fn every_setting_it_may_change_is_told_in_words() {
        let now = serde_json::to_value(crate::config::Config::default()).unwrap();
        let mut prefs = at_ready(true);
        let values = [
            ("surfaceStyle", json!("ink"), "Material: Ink"),
            (
                "surfaceColor",
                json!("#112233"),
                "Colour of the bar: #112233",
            ),
            (
                "colorSource",
                json!("windows"),
                "Accent color: The one of Windows",
            ),
            ("notchLive.media", json!(false), "Music and video: Disabled"),
            ("materialStrength", json!(40), "Opacity: 40%"),
        ];
        let all = values
            .iter()
            .map(|(key, value, _)| (key.to_string(), value.clone()));
        prefs.talk.draft = Some((None, all.collect()));
        prefs.open.insert("assist-changes");
        let sheet = drawn(&prefs, &now, 900.0, "en");
        let names: Vec<&str> = sheet.cells.iter().map(|cell| cell.name.as_str()).collect();
        for (key, _, says) in values {
            let label = says.split(": ").nth(1).unwrap();
            let told = names
                .iter()
                .any(|name| name.ends_with(&format!(": {label}")));
            assert!(told, "{key} in {names:?}");
        }
        for (key, _) in NAMES {
            assert!(
                crate::assistant::may_change(key),
                "{key} is not one of them"
            );
        }
    }

    #[test]
    fn what_is_being_answered_is_seen_before_it_ends() {
        let now = serde_json::to_value(crate::config::Config::default()).unwrap();
        let mut prefs = at_ready(true);
        prefs.talk.said = vec![(false, "hello".into())];
        (prefs.talk.busy, prefs.talk.live) = (true, "One\ntwo so".into());
        let sheet = drawn(&prefs, &now, 900.0, "en");
        let has = |text: &str| sheet.cells.iter().any(|cell| cell.name == text);
        assert!(has("One") && has("two so"), "each on its line");
        // It comes little by little, and what it proposes waits for the end.
        prefs.talk.busy = false;
        prefs.talk.live.clear();
        prefs.talk.said.push((true, "One\ntwo so".into()));
        prefs.talk.next = vec!["Now a note".into()];
        prefs.talk.typed = Some(6);
        let sheet = drawn(&prefs, &now, 900.0, "en");
        let has = |text: &str| sheet.cells.iter().any(|cell| cell.name == text);
        assert!(has("One") && has("tw") && !has("two so") && !has("Now a note"));
        assert_eq!(prefs.talk.state(""), State::Talks);
        prefs.talk.typed = None;
        let sheet = drawn(&prefs, &now, 900.0, "en");
        assert!(sheet.cells.iter().any(|cell| cell.name == "Now a note"));
    }

    /// What is by the dock, as its panel has it.
    fn by_the_dock(prefs: &Prefs, now: &Value, lang: &str) -> Vec<Cell> {
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.55;
        let cells = see(|eyes| {
            let words = (words_of(lang), now, prefs);
            let mut to = Build::new([0.0, 56.0, 372.0], words, (&measure, eyes));
            small(&mut to);
            let end = to.y;
            asks(&mut to, end, true);
            to.cells
        });
        for cell in &cells {
            let [x, _, w, h] = cell.at;
            let inside = x >= 0.0 && x + w <= 372.5 && w > 0.0 && h > 0.0;
            assert!(inside, "{lang} {:?} {}", cell.at, cell.name);
        }
        cells
    }

    #[test]
    fn by_the_dock_it_is_the_same_talk_and_fits() {
        let now = serde_json::to_value(crate::config::Config::default()).unwrap();
        for lang in ["en", "es", "pt", "fr", "de"] {
            for ready in [None, Some(false), Some(true)] {
                let mut prefs = at_ready(true);
                prefs.talk.ready = ready;
                let cells = by_the_dock(&prefs, &now, lang);
                let does = |cell: &Cell| cell.act.is_some();
                assert!(cells.iter().filter(|cell| does(cell)).count() > 4);
                prefs.talk.said = vec![(false, "Hi".into()), (true, "Hello there".into())];
                prefs.talk.learned = vec!["Likes green".into()];
                prefs.talk.draft = Some((None, Map::from_iter([("iconSize".into(), json!(40))])));
                prefs.talk.next = vec!["And now a note, please".into()];
                let cells = by_the_dock(&prefs, &now, lang);
                let picture = |cell: &Cell| matches!(cell.look, Look::Stage(_) | Look::Card);
                assert!(!cells.iter().any(picture), "the dock itself is there");
                let yes = |cell: &Cell| cell.act == Some(act("ask-yes", ""));
                assert!(cells.iter().any(yes), "{lang} {ready:?}");
            }
        }
    }

    #[test]
    fn a_great_loss_is_told_and_its_answers_fit() {
        let app = |nth: usize| json!({ "id": format!("{nth}"), "kind": "app", "name": format!("App {nth}"), "path": format!("C:/{nth}.exe") });
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["pinned"] = (0..14).map(app).collect();
        for lang in ["en", "es", "pt", "fr", "de"] {
            let mut prefs = at_ready(true);
            prefs.talk.said = vec![(false, "All off".into()), (true, "All of it goes.".into())];
            prefs.talk.base = Some(now["pinned"].clone());
            let few: Value = (0..2).map(app).collect();
            prefs.talk.draft = Some((Some(few), Map::new()));
            let cells = by_the_dock(&prefs, &now, lang);
            let yes = cells
                .iter()
                .find(|cell| cell.act == Some(act("ask-yes", "")));
            assert!(yes.unwrap().name.contains("12"), "{lang}");
            assert!(cells.iter().any(|cell| cell.act == Some(act("ask-no", ""))));
        }
    }

    #[test]
    fn she_does_what_is_going_on() {
        let mut talk = Talk::default();
        assert_eq!(talk.state(""), State::Calm);
        assert_eq!(talk.state("ti"), State::Listens);
        talk.busy = true;
        assert_eq!(talk.state(""), State::Thinks);
        (talk.live, talk.typed) = ("Done".into(), Some(1));
        assert_eq!(talk.state(""), State::Talks);
        talk.typed = Some(4);
        assert_eq!(talk.state(""), State::Writes, "said, and not over");
        talk = Talk {
            undo: Some(json!({})),
            ..Default::default()
        };
        assert_eq!(talk.state(""), State::Pleased);
        talk.nothing = true;
        assert_eq!(talk.state(""), State::Unsure);
    }

    #[test]
    fn she_is_beside_the_last_thing_she_said() {
        let now = serde_json::to_value(crate::config::Config::default()).unwrap();
        let mut prefs = at_ready(true);
        let faces = |prefs: &Prefs| -> Vec<(State, f32)> {
            let sheet = drawn(prefs, &now, 700.0, "en");
            let all = sheet.cells.iter().filter_map(|cell| match cell.look {
                Look::Capy(state) => Some((state, cell.at[1])),
                _ => None,
            });
            all.collect()
        };
        let says = |its: bool, what: &str| (its, what.to_string());
        prefs.talk.said = vec![says(false, "Hi"), says(true, "Hello"), says(false, "More")];
        prefs.talk.busy = true;
        let waits = faces(&prefs);
        assert_eq!(waits.len(), 1, "one of her");
        assert_eq!(waits[0].0, State::Thinks);
        prefs.talk.busy = false;
        prefs.talk.trouble = Some("offline".into());
        let wrong = faces(&prefs);
        assert_eq!((wrong.len(), wrong[0].0), (1, State::Unsure));
        prefs.talk.trouble = None;
        assert!(faces(&prefs)[0].1 < waits[0].1, "by her hello");
    }

    #[test]
    fn what_is_offered_is_about_this_dock() {
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        let app = |nth: usize| json!({ "id": format!("{nth}"), "kind": "app", "name": "x" });
        now["pinned"] = (0..12).map(app).collect();
        let mut prefs = at_ready(true);
        prefs.facts.missing = ["3".to_string(), "4".to_string()].into();
        let sheet = drawn(&prefs, &now, 900.0, "en");
        let offers = sheet
            .cells
            .iter()
            .filter(|cell| matches!(cell.look, Look::Idea(_)));
        let offers: Vec<&str> = offers.map(|cell| cell.name.as_str()).collect();
        assert_eq!(offers.len(), 4, "{offers:?}");
        assert_eq!(offers[0], "Take off 2 that open nothing any more");
        assert_eq!(offers[1], "Put my 12 loose apps in order");
        for lang in ["es", "fr", "de", "pt"] {
            for wide in [420.0, 700.0] {
                drawn(&prefs, &now, wide, lang);
            }
        }
    }
}
