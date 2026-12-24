//! The page of the assistant: ask in your own words and see it before it
//! happens. The key is only handed over here: it is kept elsewhere.
use super::super::sheet::{Act, Cell, Kind, Look};
use super::build::{words, Build};
use super::Pref;
use serde_json::{json, Map, Value};

/// The conversation. It lasts while the window is open and is never written.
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
    /// What there was before the last proposal was accepted.
    pub undo: Option<Value>,
    /// The answer changes nothing, though something was asked for.
    pub nothing: bool,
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
}

/// What Booki does by itself, its words and its mark.
pub(crate) const DEEDS: [(&str, &str, &str); 5] = [
    ("tidy", "assist.ideaTidy", "sparkles"),
    ("group", "assist.ideaGroups", "folder"),
    ("fix", "assist.ideaFix", "check"),
    ("used", "assist.ideaUsed", "pin"),
    ("unused", "assist.ideaSmall", "trash"),
];
/// And what takes a model: wishes in somebody's own words.
const WISHES: [&str; 3] = ["assist.wish1", "assist.wish2", "assist.wish3"];

fn act(what: &'static str, about: &str) -> Act {
    Act::Pref(Pref::Do(what, about.into()))
}

pub(super) fn page(to: &mut Build) {
    to.title("sparkles", to.t("assist.title"), to.t("assist.hint"));
    match to.state.talk.ready {
        None => {}
        Some(ready) => {
            deeds(to);
            if ready {
                talk(to);
                plan(to);
            } else {
                connect(to);
            }
            sends(to);
        }
    }
    to.end("");
    to.open();
    to.leads(to.t("learn.title"), to.t("learn.hint"), "learning");
}

/// Whether the proposal is part of what is being talked about.
fn talking(talk: &Talk) -> bool {
    talk.ready == Some(true) && !talk.said.is_empty()
}

/// What it does at once, and under it what came of it.
fn deeds(to: &mut Build) {
    to.section_that("sparkles", to.t("assist.can"), to.t("assist.calm"));
    let many = if to.wide < 480.0 { 1 } else { 2 };
    let room = to.wide - 28.0;
    let part = (room - 10.0 * (many as f32 - 1.0)) / many as f32;
    let lines = 1 + (DEEDS.len() - 1).div_ceil(many);
    let [x, y, ..] = to.row(lines as f32 * 50.0 + 18.0);
    for (nth, (deed, key, glyph)) in DEEDS.into_iter().enumerate() {
        // The first one is what most people come for.
        let place = if nth == 0 {
            [x + 14.0, y + 14.0, room, 42.0]
        } else {
            let (column, line) = ((nth - 1) % many, 1 + (nth - 1) / many);
            let left = x + 14.0 + column as f32 * (part + 10.0);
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
        proposal(to, draft);
    }
}

/// A line with a mark, and what can be done about it.
fn told(to: &mut Build, says: &str, does: Option<(&str, &'static str)>) {
    let room = to.wide - if does.is_some() { 180.0 } else { 64.0 };
    let tall = to.tall(says, 13.0, room).max(18.0) + 32.0;
    let [x, y, wide, _] = to.row(tall);
    let mark = [x + 18.0, y + 17.0, 16.0, 16.0];
    to.push(Cell::new(mark, Look::Mark("check", Kind::Primary), ""));
    let place = [x + 46.0, y + 16.0, room, tall - 30.0];
    to.push(Cell::new(place, words(13.0, true, false), says));
    if let Some((label, does)) = does {
        let long = (to.measure)(label, 13.0, 600) + 32.0;
        let look = Look::Button {
            glyph: "",
            kind: Kind::Plain,
        };
        let place = [x + wide - long - 14.0, y + 9.0, long, 32.0];
        to.push(Cell::new(place, look, label).does(act(does, "")));
    }
}

fn changes(to: &mut Build, all: Vec<(&'static str, String)>) {
    for (glyph, says) in all {
        let room = to.wide - 64.0;
        let tall = to.tall(&says, 13.0, room);
        let [x, y, ..] = to.row_plain(tall + 12.0);
        let mark = [x + 18.0, y + 7.0, 15.0, 15.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [x + 46.0, y + 5.0, room, tall + 2.0];
        to.push(Cell::new(place, words(13.0, false, false), says));
    }
}

/// Some wishes, for who does not know what to write.
fn wishes(to: &mut Build) {
    for key in WISHES {
        let says = to.t(key);
        let place = to.row(42.0);
        let cell = Cell::new(place, Look::Leads, format!("“{says}”"));
        to.push(cell.does(act("ask", says)));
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

fn talk(to: &mut Build) {
    let talk = to.state.talk.clone();
    if let Some(why) = &talk.trouble {
        to.notice(3, to.words.get(&format!("assist.err.{why}")), None);
    }
    to.section_that("agent-working", to.t("assist.own"), to.t("assist.ownHint"));
    for (its, says) in &talk.said {
        // The person's at the right, the assistant's at the left.
        let most = to.wide * 0.76;
        let long = ((to.measure)(says, 13.0, 400) + 28.0).min(most);
        let tall = to.tall(says, 13.0, long - 27.0);
        let [x, y, wide, _] = to.row_plain(tall + 28.0);
        let left = if *its {
            x + 14.0
        } else {
            x + wide - long - 14.0
        };
        to.push(Cell::new(
            [left, y + 8.0, long, tall + 18.0],
            Look::Bubble(!its),
            "",
        ));
        let place = [left + 14.0, y + 16.0, long - 26.0, tall + 2.0];
        to.push(Cell::new(place, words(13.0, false, false), &**says));
    }
    if talk.busy {
        let [x, y, wide, _] = to.row_plain(46.0);
        let place = [x + 18.0, y, wide - 140.0, 46.0];
        to.push(Cell::new(
            place,
            words(13.0, false, true),
            to.t("assist.thinking"),
        ));
        let look = Look::Button {
            glyph: "",
            kind: Kind::Plain,
        };
        let place = [x + wide - 110.0, y + 7.0, 96.0, 32.0];
        to.push(Cell::new(place, look, to.t("clip.cancel")).does(act("ask-stop", "")));
    }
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
    if talk.nothing && !talk.busy {
        // It may say otherwise: this is what Booki knows.
        let says = to.t("assist.nothing");
        let tall = to.tall(says, 13.0, to.wide - 64.0);
        let [x, y, wide, _] = to.row(tall + 26.0);
        let mark = [x + 18.0, y + 13.0, 15.0, 15.0];
        to.push(Cell::new(mark, Look::Mark("info", Kind::Primary), ""));
        let place = [x + 46.0, y + 12.0, wide - 64.0, tall + 2.0];
        to.push(Cell::new(place, words(13.0, false, false), says));
    }
    if talking(&talk) {
        came(to, &talk);
    }
    // Where it is asked.
    let [x, y, wide, _] = to.row(62.0);
    let says = to.t("assist.send");
    let long = (to.measure)(says, 13.0, 600) + 34.0;
    let hint = to.t(if talk.draft.is_some() {
        "assist.more"
    } else {
        "assist.placeholder"
    });
    to.field(
        "ask",
        [x + 14.0, y + 14.0, wide - long - 38.0, 34.0],
        hint,
        "",
    );
    let look = Look::Button {
        glyph: "",
        kind: Kind::Primary,
    };
    let cell = Cell::new([x + wide - long - 14.0, y + 14.0, long, 34.0], look, says);
    to.push(if talk.busy {
        cell
    } else {
        cell.does(act("ask", ""))
    });
    if talk.said.is_empty() {
        wishes(to);
    }
    to.end("");
}

/// How it would be, what changes, and the two answers.
fn proposal(to: &mut Build, (pins, settings): &(Option<Value>, Map<String, Value>)) {
    let mut next = to.now.clone();
    for (key, value) in settings {
        next[key] = value.clone();
    }
    if let Some(pins) = pins {
        next["pinned"] = pins.clone();
    }
    let [x, y, wide, _] = to.row(150.0);
    if let Some(sample) = to.sample(&next) {
        let place = [x + 12.0, y + 12.0, wide - 24.0, 126.0];
        to.push(Cell::new(place, Look::Stage(sample), ""));
    }
    let mut all = pin_changes(&to.now["pinned"], &next["pinned"], to);
    for (key, value) in settings {
        if let Some(says) = setting(to, key, value) {
            all.push(("sliders", says));
        }
    }
    changes(to, all);
    let [x, y, ..] = to.row_plain(54.0);
    let mut left = x + 14.0;
    for (glyph, key, kind, does) in [
        ("check", "assist.accept", Kind::Primary, "ask-yes"),
        ("", "assist.discard", Kind::Plain, "ask-no"),
    ] {
        let says = to.t(key);
        let long = (to.measure)(says, 13.0, 600) + if glyph.is_empty() { 32.0 } else { 52.0 };
        let look = Look::Button { glyph, kind };
        to.push(Cell::new([left, y + 11.0, long, 32.0], look, says).does(act(does, "")));
        left += long + 8.0;
    }
}

fn setting(to: &Build, key: &str, value: &Value) -> Option<String> {
    let text = value.as_str().unwrap_or("");
    let (label, says) = match key {
        "theme" => ("ap.theme", to.words.of("theme", text, "system").to_string()),
        "edge" => ("be.position", to.words.of("edge", text, "bottom").into()),
        "autoHideMode" => {
            let key = match text {
                "off" => "beh.never",
                "edge" => "beh.idle",
                _ => "beh.covered",
            };
            ("beh.hide", to.t(key).into())
        }
        "iconSize" => ("ap.iconSize", format!("{value} px")),
        "spacing" => ("ap.spacing", format!("{value} px")),
        "cornerRadius" => ("ap.radius", format!("{value} px")),
        "notchPosition" => {
            let key = match text {
                "start" => "be.notchStart",
                "end" => "be.notchEnd",
                _ => "be.notchCenter",
            };
            ("be.position", to.t(key).into())
        }
        "magnification" | "showLabels" | "showIndicators" | "hideInFullscreen" => {
            let label = match key {
                "hideInFullscreen" => "be.hideInFullscreen",
                "magnification" => "be.magnify",
                "showLabels" => "be.showLabels",
                _ => "be.showIndicators",
            };
            let key = if value == true {
                "integral.enabled"
            } else {
                "integral.disabled"
            };
            (label, to.t(key).into())
        }
        _ => return None,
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
    let still = |pin: &Value| {
        let path = pin["path"].as_str().filter(|path| !path.is_empty());
        let same = |row: &Row| {
            let other = row.pin["path"].as_str().unwrap_or("");
            path.is_some_and(|path| other.eq_ignore_ascii_case(path))
        };
        now.iter().any(same)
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
            let says = if one.far {
                format!("{} · {}", one.name, to.t("assist.far"))
            } else {
                one.name.clone()
            };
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
        let place = to.row(40.0);
        to.push(Cell::new(place, Look::Leads, to.t("clip.cancel")).does(act("terms-no", "")));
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
        let mark = [x + 18.0, y + 13.0, 14.0, 14.0];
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
    use super::super::tests::drawn;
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
        prefs.open.insert("sends");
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
}
