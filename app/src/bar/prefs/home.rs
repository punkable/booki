//! The first page: the dock as it is, what can be done with it, how it is set
//! and what it could have. And what each version brought.
use super::super::sheet::{Act, Cell, Kind, Look};
use super::super::tiles::{stand, Picture};
use super::super::words::Words;
use super::ask::DEEDS;
use super::build::{at, words, Build, IN, TIP};
use super::Pref;
use crate::config::PinnedApp;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Something Booki would do with the dock, from how it is used.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Idea {
    /// "add", "unused", "group", "hours", "out" or "beside".
    pub kind: &'static str,
    /// The apps it is about: their name, their path and their pin.
    pub apps: Vec<(String, String, String)>,
    pub weeks: u32,
    /// On how many days it was used, out of how many.
    pub days: [usize; 2],
    /// When a dock with only these is for, and which part of the day that is.
    pub hours: Option<crate::assistant::Hours>,
    pub part: &'static str,
    /// OpenCode thought of it: what it would be called, and why.
    pub name: String,
    pub why: String,
}

#[derive(serde::Deserialize)]
struct Release {
    version: String,
    date: String,
    headline: String,
    /// The few things that are gained, for who does not read the rest.
    #[serde(default)]
    gains: Vec<[String; 2]>,
    sections: Vec<(String, String, Vec<String>)>,
}
/// What this version brings, in a line.
pub(crate) fn gist(lang: &str) -> String {
    let Some(now) = releases(lang).first() else {
        return String::new();
    };
    let names: Vec<&str> = now.gains.iter().map(|[name, _]| name.as_str()).collect();
    match names.is_empty() {
        true => now.headline.clone(),
        false => names.join(" · "),
    }
}
fn releases(lang: &str) -> &'static [Release] {
    static ALL: OnceLock<HashMap<String, Vec<Release>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        serde_json::from_str(include_str!("../news.json")).expect("the news are well written")
    });
    all.get(lang).or(all.get("en")).map_or(&[], Vec::as_slice)
}

fn act(what: &'static str, about: &str) -> Act {
    Act::Pref(Pref::Do(what, about.into()))
}

fn counts(now: &Value) -> [usize; 3] {
    let pins: Vec<PinnedApp> = serde_json::from_value(now["pinned"].clone()).unwrap_or_default();
    let all: Vec<&PinnedApp> = pins
        .iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
        .collect();
    let of = |kinds: &[&str]| {
        let some = all.iter().filter(|pin| kinds.contains(&pin.kind.as_str()));
        some.count()
    };
    [of(&["app", "folder"]), of(&["widget"]), of(&["group"])]
}

/// Everything at hand: the dock, what can be done with it, what is changed
/// most, right here, and what it could have.
pub(super) fn page(to: &mut Build) {
    newer(to);
    begin(to);
    mirror(to);
    hands(to);
    for_dock(to);
    booki(to);
}

/// A newer Booki that is there, or that waits to be put in place.
fn newer(to: &mut Build) {
    use super::update::Update;
    let (says, does) = match &to.state.facts.update {
        Update::There(offer) if !offer.skipped => (
            to.words.with("updates.isThere", "v", &offer.version),
            "updates.see",
        ),
        Update::Ready(offer, _) => (
            to.words.with("updates.ready", "v", &offer.version),
            "plugins.review",
        ),
        _ => return,
    };
    let act = Act::Pref(Pref::Go("updates"));
    to.notice(0, &says, Some((to.t(does), act)));
}

/// The first steps, until they are done or sent away.
fn begin(to: &mut Build) {
    if to.state.setup_seen {
        return;
    }
    to.open();
    let says = to.t("start.begin");
    let long = (to.measure)(says, 13.0, 600) + 30.0;
    let (label, hint) = (to.t("start.again"), to.t("start.againHint"));
    // The way out is an icon, and ends where icons do.
    let [x, y, w, h] = to.line(label, hint, [long + 8.0 + 30.0 + TIP - IN, 32.0]);
    let look = Look::Button {
        glyph: "",
        kind: Kind::Primary,
    };
    let goes = act("start-step", "0");
    to.push(
        Cell::new([x, y, long, h], look, says)
            .says(label)
            .does(goes),
    );
    let place = [x + w + IN - TIP - 30.0, y + 1.0, 30.0, 30.0];
    let gone = Cell::new(place, Look::Icon("x"), to.t("setup.dismiss"));
    to.push(gone.does(act("setup-seen", "")));
    to.end("");
}

/// The dock as it is, and under it what it has and the two ways to change it.
fn mirror(to: &mut Build) {
    const AROUND: f32 = 8.0;
    const FOOT: f32 = 56.0;
    let [apps, widgets, groups] = counts(to.now);
    let now = to.now.clone();
    let upright = matches!(to.text("edge", "bottom"), "left" | "right");
    to.open();
    if apps + widgets + groups > 0 {
        let tall = if upright { 270.0 } else { 160.0 };
        to.row(tall + AROUND);
        let (x, y, wide) = (to.x, to.y, to.wide);
        // In its card, as far from its sides as from its top.
        (to.x, to.y, to.wide) = (x + AROUND, y - tall, wide - AROUND * 2.0);
        to.stage(&now, tall);
        (to.x, to.y, to.wide) = (x, y, wide);
    }
    let [x, y, wide, _] = to.row_plain(FOOT);
    let mut end = x + wide - IN;
    for (glyph, says, kind, does) in [
        ("plus", to.t("home.add"), Kind::Primary, act("add-apps", "")),
        (
            "palette",
            to.t("tab.appearance"),
            Kind::Plain,
            Act::Pref(Pref::Go("appearance")),
        ),
    ] {
        let long = (to.measure)(says, 13.0, 600) + 50.0;
        end -= long;
        let look = Look::Button { glyph, kind };
        let place = [end, y + (FOOT - 34.0) / 2.0, long, 34.0];
        to.push(Cell::new(place, look, says).does(does));
        end -= 8.0;
    }
    let has = [
        ("home.app", "home.apps", apps),
        ("home.widget", "home.widgets", widgets),
        ("home.group", "home.groups", groups),
    ];
    let has = has.into_iter().filter(|(.., many)| *many > 0);
    let has = has.map(|(one, some, many)| {
        let key = if many == 1 { one } else { some };
        to.words.with(key, "n", &many.to_string())
    });
    let has = has.collect::<Vec<_>>().join(" · ");
    let place = [x + IN, y + (FOOT - 20.0) / 2.0, end - x - IN, 20.0];
    to.push(Cell::new(place, words(13.5, true, false), has));
    to.end("");
    to.y -= 10.0;
}

/// Each of the settings that are here takes this much.
const EACH: f32 = 54.0;

/// Booki, that does it, and what is changed most: one beside the other when
/// there is room for both.
fn hands(to: &mut Build) {
    const BETWEEN: f32 = 14.0;
    let (x, y, wide) = (to.x, to.y, to.wide);
    let helps = to.on("parts.assistant", true);
    let beside = helps && wide >= 640.0;
    if helps {
        if beside {
            to.wide = (wide * 0.42).round();
        }
        asks(to);
    }
    let (left, down) = (to.wide, to.y);
    if beside {
        (to.x, to.y, to.wide) = (x + left + BETWEEN, y, wide - left - BETWEEN);
    }
    most_changed(to, !helps);
    (to.x, to.wide) = (x, wide);
    to.y = if beside { down.max(to.y) } else { to.y };
}

/// She greets, and does what is asked for the most.
fn asks(to: &mut Build) {
    let hour = to.eyes.now.hour;
    let hello = match hour {
        5..=11 => "home.morning",
        12..=19 => "home.afternoon",
        _ => "home.evening",
    };
    to.open();
    // With the row under it, as tall as the four of the other card.
    let [x, y, wide, _] = to.row(EACH * 3.0);
    let logo = [x + IN - 6.0, y + 12.0, 52.0, 52.0];
    to.push(Cell::new(logo, Look::Logo("brand:points"), ""));
    let room = wide - 70.0 - IN;
    let place = [x + 70.0, y + 18.0, room, 21.0];
    to.push(Cell::new(place, words(15.0, true, false), to.t(hello)));
    let place = [x + 70.0, y + 39.0, room, 18.0];
    to.push(Cell::new(place, words(12.5, false, true), to.t("home.ask")));
    let part = (wide - IN * 2.0 - 8.0) / 2.0;
    for (nth, (deed, key, glyph)) in [
        ("tidy", "home.tidy", "sparkles"),
        ("group", "home.puts", "folder"),
        ("used", "home.uses", "pin"),
        ("fix", "home.fix", "check"),
    ]
    .into_iter()
    .enumerate()
    {
        let (column, line) = ((nth % 2) as f32, (nth / 2) as f32);
        let place = [
            x + IN + column * (part + 8.0),
            y + 74.0 + line * 40.0,
            part,
            34.0,
        ];
        let kind = Kind::Plain;
        // What it does whole, for who asks: these are short names.
        let whole = DEEDS.iter().find(|(id, ..)| *id == deed);
        let whole = whole.map_or("", |(_, key, _)| to.t(key));
        let cell = Cell::new(place, Look::Button { glyph, kind }, to.t(key));
        to.push(cell.says(whole).does(super::ask::act("deed", deed)));
    }
    clever(to);
    to.end("");
}

/// The one choice of how clever Booki is.
fn clever(to: &mut Build) {
    let ai = super::mind::wants_ai(to);
    let all = [("basic", "mind.basic", !ai), ("ai", "mind.ai", ai)];
    let all = all.map(|(id, key, on)| (to.t(key), on, super::ask::act("mind", id)));
    short(to, to.t("mind.page"), &all);
}

/// What is changed most, changed here.
fn most_changed(to: &mut Build, alone: bool) {
    let set = |path: &'static str, value: &str| Act::Pref(Pref::Set(path, value.into()));
    to.open();
    let now = to.text("autoHideMode", "smart");
    let all = [
        ("off", "beh.never"),
        ("smart", "home.covered"),
        ("edge", "home.always"),
    ];
    let all = all.map(|(id, key)| (to.t(key), now == id, set("autoHideMode", id)));
    short(to, to.t("home.hide"), &all);
    let now = to.text("theme", "system");
    let all = [
        ("light", to.t("theme.light")),
        ("dark", to.t("theme.dark")),
        ("system", "Windows"),
    ];
    let all = all.map(|(id, says)| (says, now == id, set("theme", id)));
    short(to, to.t("home.theme"), &all);
    size(to);
    let now = to.text("edge", "bottom");
    let all = [
        ("bottom", "edge.bottom"),
        ("top", "edge.top"),
        ("left", "edge.left"),
        ("right", "edge.right"),
    ];
    let all = all.map(|(id, key)| (to.t(key), now == id, set("edge", id)));
    short(to, to.t("home.place"), &all);
    if alone {
        clever(to);
    }
    to.end("");
}

/// A name and a few options, in a line that is always as tall.
fn short(to: &mut Build, label: &str, options: &[(&str, bool, Act)]) {
    let [x, y, wide, _] = to.row(EACH);
    let name = (to.measure)(label, 13.5, 400).ceil() + 2.0;
    let place = [x + IN, y + (EACH - 19.0) / 2.0, name, 19.0];
    to.push(Cell::new(place, words(13.5, false, false), label));
    let longs = options
        .iter()
        .map(|(says, ..)| (to.measure)(says, 12.5, 600) + 22.0);
    let longs: Vec<f32> = longs.collect();
    let whole = longs.iter().sum::<f32>();
    let room = wide - IN * 2.0 - name - 12.0 - 6.0;
    let part = (room / whole).min(1.0);
    let tray = [
        x + wide - IN - whole * part - 6.0,
        y + (EACH - 34.0) / 2.0,
        whole * part + 6.0,
        34.0,
    ];
    to.push(Cell::new(tray, Look::Tray, ""));
    let mut from = tray[0] + 3.0;
    for ((says, on, does), long) in options.iter().zip(longs) {
        let place = [from, tray[1] + 3.0, long * part, 28.0];
        let cell = Cell::new(place, Look::Segment, *says).says(label);
        to.push(cell.chosen(*on).does(does.clone()));
        from += long * part;
    }
}

fn size(to: &mut Build) {
    const RANGE: [f32; 3] = [28.0, 80.0, 4.0];
    let now = to.number("iconSize", 48.0);
    let (label, says) = (to.t("home.size"), format!("{now:.0} px"));
    let [x, y, wide, _] = to.row(EACH);
    let place = [x + IN, y + (EACH - 19.0) / 2.0, wide * 0.3, 19.0];
    to.push(Cell::new(place, words(13.5, false, false), label));
    let track = (wide * 0.42).clamp(110.0, 240.0);
    let top = y + (EACH - 32.0) / 2.0;
    let place = [x + wide - IN - 56.0 - 4.0 - track, top, track, 32.0];
    let part = ((now - RANGE[0]) / (RANGE[1] - RANGE[0])).clamp(0.0, 1.0);
    let slide = Cell::new(place, Look::Slide(part, false), label).says(&*says);
    to.push(slide.does(Act::Pref(Pref::Slide("iconSize", RANGE))));
    let place = [x + wide - IN - 56.0, top, 56.0, 32.0];
    to.push(Cell::new(place, Look::Side, says));
}

/// What its dock could have, with its reason, and the way back of what was
/// changed last.
fn for_dock(to: &mut Build) {
    let learns = to.on("usageRecommendationsEnabled", true);
    let all = to.state.facts.ideas.clone();
    let most = to.state.facts.most.clone();
    let recent = to.state.facts.deeds.clone().unwrap_or_default();
    let recent: Vec<_> = recent.into_iter().take(1).collect();
    let keeps = to.on("parts.activity", true);
    to.section("lightbulb", to.t("home.forDock"));
    if learns {
        ideas(to, &all);
    }
    if let Some((most, days)) = most.filter(|_| all.is_empty() || !learns) {
        used(to, &most, days);
    }
    if keeps {
        super::told::deeds(to, &recent);
        to.leads(to.t("activity.title"), to.t("activity.desc"), "activity");
    }
    if learns {
        thinks(to);
    }
    to.end("");
}

/// What is used, when there is nothing to propose.
fn used(to: &mut Build, most: &[(String, String, usize)], days: usize) {
    if days == 0 {
        to.line(to.t("home.soon"), to.t("home.soonHint"), [0.0, 0.0]);
        return;
    }
    let Some((name, _, times)) = most.first() else {
        return;
    };
    let hint = to.words.with("home.mostHint", "name", name);
    let hint = hint.replace("{n}", &times.to_string());
    let hint = hint.replace("{all}", &days.to_string());
    let wide = most.len() as f32 * 34.0;
    let [x, y, _, h] = to.line(to.t("home.most"), &hint, [wide, 28.0]);
    for (nth, (name, path, _)) in most.iter().enumerate() {
        let place = [
            x + 6.0 + nth as f32 * 34.0,
            y + (h - 28.0) / 2.0,
            28.0,
            28.0,
        ];
        let look = Look::Face(Picture::Of(path.clone()), stand(name, path, "app"));
        to.push(Cell::new(place, look, ""));
    }
}

/// Booki itself: what it takes now, what of it is used and what it brought.
fn booki(to: &mut Build) {
    to.open();
    if let Some(now) = to.state.facts.weight.clone() {
        let cpu = match now.cpu {
            cpu if cpu < 0.1 => "< 0.1".to_string(),
            cpu => format!("{cpu:.1}").replace('.', &to.words.marks().1.to_string()),
        };
        // With this window open it is more than what it is all day: both are told.
        let rest = to.state.facts.rest.filter(|rest| *rest < now.memory);
        let open = match rest {
            Some(_) => "home.usageOpen",
            None => "home.usageDock",
        };
        let rest = rest.map(|rest| format!("{rest} MB {}", to.t("home.usageRest")));
        let open = format!("{} MB {}", now.memory, to.t(open));
        let cpu = format!("{cpu} % {}", to.t("home.usageCpu"));
        let all: Vec<_> = rest.into_iter().chain([open, cpu]).collect();
        to.line(to.t("home.usageTitle"), &all.join(" · "), [0.0, 0.0]);
    }
    to.leads(to.t("parts.row"), to.t("parts.rowHint"), "parts");
    if let Some(news) = releases(crate::native_text::current()).first() {
        let title = format!("{} · v{}", to.t("cl.title"), news.version);
        to.button(
            (&title, &news.headline),
            to.t("ab.whatsNew"),
            Kind::Plain,
            act("whats-new", ""),
        );
    }
    to.end("");
}

/// An idea with its reason, and what does it.
pub(crate) fn told(idea: &Idea, words: &Words) -> (String, &'static str) {
    let names: Vec<&str> = idea.apps.iter().map(|(name, ..)| name.as_str()).collect();
    let [n, all] = idea.days.map(|days| days.to_string());
    let days = |says: String| says.replace("{n}", &n).replace("{all}", &all);
    let does = match idea.kind {
        "add" => "ideas.addDo",
        "group" => "ideas.groupDo",
        "hours" => "rhythm.hoursDo",
        "out" => "rhythm.outDo",
        "beside" => "rhythm.besideDo",
        _ => "ideas.unusedDo",
    };
    if !idea.why.is_empty() {
        return (idea.why.clone(), does);
    }
    match (idea.kind, &idea.hours) {
        ("hours", Some(hours)) => {
            let key = match idea.part {
                "weekend" => "rhythm.hoursWeekend",
                _ => "rhythm.hours",
            };
            let says = words.with(key, "from", &hours.from);
            let says = says.replace("{to}", &hours.to);
            return (days(says.replace("{k}", &names.len().to_string())), does);
        }
        ("out", _) => return (days(words.with("rhythm.out", "name", names[0])), does),
        ("beside", _) => {
            let says = words.with("rhythm.beside", "a", names[0]);
            return (days(says.replace("{b}", names[1])), does);
        }
        _ => {}
    }
    let names = names.join(", ");
    match idea.kind {
        "add" => {
            let says = words.with("ideas.add", "name", &names);
            (days(says), does)
        }
        "group" => (words.with("ideas.group", "names", &names), does),
        _ => {
            let says = words.with("ideas.unused", "names", &names);
            let says = says.replace("{n}", &idea.weeks.to_string());
            (says, does)
        }
    }
}

/// What it would be called, over its reason: only what is one of its own.
fn title(idea: &Idea, words: &Words) -> String {
    match (idea.kind, idea.part) {
        ("hours", "") => words.with("rhythm.dockNamed", "name", &idea.name),
        ("hours", part) => words.get(&format!("rhythm.dock.{part}")).into(),
        ("group", _) if !idea.name.is_empty() => {
            words.with("rhythm.groupNamed", "name", &idea.name)
        }
        _ => String::new(),
    }
}

fn ideas(to: &mut Build, all: &[Idea]) {
    for (nth, idea) in all.iter().enumerate() {
        let (title, does) = told(idea, to.words);
        let head = self::title(idea, to.words);
        let over = if head.is_empty() { 0.0 } else { 20.0 };
        let mind = !idea.why.is_empty();
        let says = to.t(does);
        let button = (to.measure)(says, 13.0, 600) + 30.0;
        let many = if to.wide < 560.0 { 3 } else { 5 };
        let faces = idea.apps.len().min(many) as f32;
        let from = 24.0 + faces * 32.0;
        let room = to.wide - from - button - 64.0;
        let tall = to.tall(&title, 13.0, room);
        let high = (tall + over + 26.0).max(56.0);
        let [x, y, wide, _] = to.row(high);
        for (at, (name, path, _)) in idea.apps.iter().take(many).enumerate() {
            let place = [
                x + 16.0 + at as f32 * 32.0,
                y + (high - 26.0) / 2.0,
                26.0,
                26.0,
            ];
            let look = Look::Face(Picture::Of(path.clone()), stand(name, path, "app"));
            to.push(Cell::new(place, look, ""));
        }
        let top = y + (high - tall - over) / 2.0;
        if !head.is_empty() {
            let at = [x + from, top, room, 18.0];
            to.push(Cell::new(at, words(13.5, true, false), &*head));
        }
        let label = [x + from, top + over, room, tall];
        to.push(Cell::new(label, words(13.0, false, over > 0.0), &*title));
        if mind {
            // Of OpenCode, and not of what Booki counts.
            let at = [x + from - 15.0, y + 8.0, 11.0, 11.0];
            to.push(Cell::new(at, Look::Mark("sparkles", Kind::Primary), ""));
        }
        let place = [
            x + wide - TIP - 30.0 - 6.0 - button,
            y + (high - 32.0) / 2.0,
            button,
            32.0,
        ];
        let look = Look::Button {
            glyph: "",
            kind: Kind::Plain,
        };
        let nth = nth.to_string();
        to.push(
            Cell::new(place, look, says)
                .says(&*title)
                .does(act("idea", &nth)),
        );
        let place = [x + wide - TIP - 30.0, y + (high - 30.0) / 2.0, 30.0, 30.0];
        let never = Cell::new(place, Look::Icon("x"), to.t("ideas.dismiss"));
        to.push(never.says(&*title).does(act("idea-never", &nth)));
    }
}

/// OpenCode thinks of some that are for them and nobody else: what goes is
/// there to be read before it is asked.
fn thinks(to: &mut Build) {
    let summary = to.state.facts.summary.clone();
    let summary = summary.filter(crate::rhythms::Summary::knows);
    let (Some(summary), Some(true)) = (summary, to.state.talk.ready) else {
        return;
    };
    if !super::mind::wants_ai(to) || !to.on("aiHelp.ideas", true) {
        return;
    }
    if !to.fold("ideas-ai", to.t("ideas.think"), to.t("ideas.thinkHint")) {
        return;
    }
    let busy = to.state.facts.thinking;
    let label = (to.t("rhythm.ask"), to.t("rhythm.sends"));
    let (says, does) = match busy {
        true => (to.t("rhythm.thinks"), Act::Close),
        false => (to.t("sort.ask"), act("ideas-ask", "")),
    };
    let wide = (to.measure)(says, 13.0, 600) + 30.0;
    let place = to.line(label.0, label.1, [wide, 32.0]);
    let kind = if busy { Kind::Plain } else { Kind::Primary };
    let look = Look::Button { glyph: "", kind };
    let cell = Cell::new(place, look, says);
    to.push(if busy { cell } else { cell.does(does) });
    match to.state.facts.thought {
        Some("") | None => {}
        Some(key) => to.notice(0, to.t(key), None),
    }
    let lines = summary.lines(to.words);
    let [x, y, wide, _] = to.row(lines.len() as f32 * 18.0 + 22.0);
    for (nth, line) in lines.iter().enumerate() {
        let place = [x + IN, y + 10.0 + nth as f32 * 18.0, wide - IN * 2.0, 17.0];
        to.push(Cell::new(place, words(12.0, false, true), &**line));
    }
}

/// What a version brought: each part with its glyph, its name and its notes.
pub(super) fn told_in_parts(to: &mut Build, sections: &[(&'static str, &str, &[String])]) {
    to.open();
    for (glyph, title, notes) in sections {
        let room = to.wide - 62.0;
        let talls: Vec<f32> = notes.iter().map(|note| to.tall(note, 12.5, room)).collect();
        let high = 38.0 + talls.iter().map(|tall| tall + 7.0).sum::<f32>() + 8.0;
        let [x, y, ..] = to.row(high);
        let mark = [x + 16.0, y + 14.0, 16.0, 16.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [x + 44.0, y + 12.0, room, 20.0];
        to.push(Cell::new(place, words(13.5, true, false), *title));
        let mut down = y + 36.0;
        for (note, tall) in notes.iter().zip(talls) {
            let place = [x + 44.0, down, room, tall + 2.0];
            to.push(Cell::new(place, words(12.5, false, true), &**note));
            down += tall + 7.0;
        }
    }
    to.end("");
}

/// What each version brought.
pub(super) fn news(to: &mut Build) {
    super::widgets::crumbs(to, to.t("ab.title"), to.t("cl.title"));
    for (nth, one) in releases(crate::native_text::current()).iter().enumerate() {
        if nth > 0 {
            to.y += 6.0;
        }
        let title = format!("Booki {}", one.version);
        let place = [to.x + 2.0, to.y, to.wide * 0.6, 24.0];
        to.push(Cell::new(place, words(17.0, true, false), title));
        let place = [to.x + to.wide * 0.6, to.y, to.wide * 0.4 - 4.0, 24.0];
        to.push(Cell::new(place, Look::Side, &*one.date));
        to.y += 28.0;
        let tall = to.tall(&one.headline, 13.0, to.wide - 4.0);
        let place = [to.x + 2.0, to.y, to.wide - 4.0, tall + 2.0];
        to.push(Cell::new(place, words(13.0, false, true), &*one.headline));
        to.y += tall + 12.0;
        let sections: Vec<_> = one
            .sections
            .iter()
            .map(|(glyph, title, notes)| (glyph.as_str(), title.as_str(), notes.as_slice()))
            .collect();
        told_in_parts(to, &sections);
    }
    let page = "https://github.com/punkable/booki/tree/main/docs/releases";
    to.open();
    let place = to.row(44.0);
    let act = Act::Launch(page.into(), Vec::new());
    to.push(Cell::new(place, Look::Leads, to.t("cl.older")).does(act));
    to.end("");
}

/// The ideas worth showing: three, and none that was sent away.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn worth(now: &Value, found: crate::habits::Ideas) -> Vec<Idea> {
    let crate::habits::Ideas {
        add,
        days,
        unused,
        group,
        rhythm,
        buried,
        follows,
    } = found;
    let pins: Vec<PinnedApp> = serde_json::from_value(now["pinned"].clone()).unwrap_or_default();
    let plain = |path: &str| path.replace('\\', "/").to_lowercase();
    let ignored: Vec<String> = at(now, "ignoredAppSuggestions")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| Some(one.as_str()?.to_string()))
        .collect();
    let app = |id: &str| {
        let pin = pins.iter().find(|pin| pin.id == id && pin.kind == "app")?;
        Some((pin.name.clone(), pin.path.clone(), pin.id.clone()))
    };
    let mut all = Vec::new();
    let inside = |id: &str| {
        let mut all = pins.iter().flat_map(|pin| &pin.children);
        let pin = all.find(|pin| pin.id == id)?;
        Some((pin.name.clone(), pin.path.clone(), pin.id.clone()))
    };
    // What is only theirs goes first.
    let hours = at(now, "profileRules")["scheduleProfile"].as_str();
    let free = hours.is_none_or(str::is_empty) && at(now, "parts")["profiles"] != false;
    if let Some((rhythm, apps)) = rhythm.filter(|_| free) {
        let hour = |hour: u32| format!("{:02}:{:02}", hour.min(23), if hour > 23 { 59 } else { 0 });
        all.push(Idea {
            kind: "hours",
            apps: apps
                .into_iter()
                .map(|(_, name, path)| (name, path, String::new()))
                .collect(),
            days: rhythm.days,
            hours: Some(crate::assistant::Hours {
                from: hour(rhythm.from),
                to: hour(rhythm.to),
                days: if rhythm.weekend {
                    vec![0, 6]
                } else {
                    (1..6).collect()
                },
            }),
            part: rhythm.part(),
            ..Default::default()
        });
    }
    if let Some((one, times)) = buried.and_then(|(id, times)| Some((inside(&id)?, times))) {
        all.push(Idea {
            kind: "out",
            apps: vec![one],
            days: [times, days],
            ..Default::default()
        });
    }
    if let Some(([a, b], of)) = follows {
        if let (Some(a), Some(b)) = (app(&a), app(&b)) {
            all.push(Idea {
                kind: "beside",
                apps: vec![a, b],
                days: of,
                ..Default::default()
            });
        }
    }
    let mut together: Vec<_> = group.iter().filter_map(|id| app(id)).collect();
    together.sort_by(|a, b| a.2.cmp(&b.2));
    if together.len() > 1 {
        all.push(Idea {
            kind: "group",
            apps: together,
            ..Default::default()
        });
    }
    let there = |path: &str| {
        let mut all = pins
            .iter()
            .flat_map(|pin| std::iter::once(pin).chain(&pin.children));
        all.any(|pin| plain(&pin.path) == plain(path))
    };
    let add = add.into_iter().filter(|(_, path, _)| !there(path));
    for (name, path, times) in add.take(2) {
        all.push(Idea {
            kind: "add",
            apps: vec![(name, path, String::new())],
            days: [times, days],
            ..Default::default()
        });
    }
    let old: Vec<_> = unused
        .iter()
        .filter(|(id, _)| !ignored.contains(&format!("unused:{id}")))
        .filter_map(|(id, days)| Some((app(id)?, *days)))
        .take(4)
        .collect();
    if let Some(days) = old.iter().map(|(_, days)| *days).min() {
        all.push(Idea {
            kind: "unused",
            apps: old.into_iter().map(|(app, _)| app).collect(),
            weeks: days / 7,
            ..Default::default()
        });
    }
    all.retain(|idea| {
        idea.kind == "unused" || !never(idea).iter().any(|key| ignored.contains(key))
    });
    all.truncate(3);
    all
}

/// What OpenCode thought of, as ideas that can be done, without those that were
/// sent away.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn thought(
    told: &crate::rhythms::Summary,
    answer: &Value,
    ignored: &[String],
) -> Vec<Idea> {
    let all = crate::rhythms::answered(answer, told).into_iter();
    let all = all.map(|one| {
        let hour = |hour: u32| format!("{:02}:{:02}", hour.min(23), if hour > 23 { 59 } else { 0 });
        let apps = one.apps.iter().map(|at| &told.apps[*at]);
        Idea {
            kind: one.does,
            apps: apps
                .map(|app| (app.name.clone(), app.path.clone(), app.id.clone()))
                .collect(),
            hours: (one.does == "hours").then(|| crate::assistant::Hours {
                from: hour(one.hours[0]),
                to: hour(one.hours[1]),
                days: one.days.clone(),
            }),
            name: one.name,
            why: one.why,
            ..Default::default()
        }
    });
    let sent = |idea: &Idea| never(idea).iter().any(|key| ignored.contains(key));
    all.filter(|idea| !sent(idea)).collect()
}

/// How an idea that was sent away is remembered.
pub(crate) fn never(idea: &Idea) -> Vec<String> {
    let paths = || idea.apps.iter().map(|(_, path, _)| path.clone());
    match idea.kind {
        // Any morning, and any reason for these.
        "hours" if !idea.part.is_empty() => {
            vec![crate::rhythms::never("hours", &[idea.part.into()])]
        }
        "group" if !idea.why.is_empty() => {
            vec![crate::rhythms::never("group", &paths().collect::<Vec<_>>())]
        }
        "hours" | "out" | "beside" => {
            vec![crate::rhythms::never(
                idea.kind,
                &paths().collect::<Vec<_>>(),
            )]
        }
        "unused" => idea
            .apps
            .iter()
            .map(|(.., id)| format!("unused:{id}"))
            .collect(),
        "group" => {
            let ids: Vec<&str> = idea.apps.iter().map(|(.., id)| id.as_str()).collect();
            vec![format!("group:{}", ids.join(","))]
        }
        _ => {
            let paths = idea.apps.iter();
            paths
                .map(|(_, path, _)| path.replace('\\', "/").to_lowercase())
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_idea_that_was_sent_away_does_not_come_back() {
        let mut now = json!({ "pinned": [
            { "id": "b", "kind": "app", "name": "B", "path": "C:/b.exe" },
            { "id": "a", "kind": "app", "name": "A", "path": "C:/a.exe" }
        ] });
        let some = |now: &Value| {
            worth(
                now,
                crate::habits::Ideas {
                    add: vec![
                        ("C".into(), "C:\\c.exe".into(), 12),
                        ("A".into(), "c:\\A.exe".into(), 11),
                    ],
                    days: 20,
                    unused: vec![("a".into(), 40)],
                    group: vec!["b".into(), "a".into()],
                    ..Default::default()
                },
            )
        };
        let all = some(&now);
        assert_eq!(
            all.iter().map(|one| one.kind).collect::<Vec<_>>(),
            ["group", "add", "unused"]
        );
        assert_eq!(all[1].apps[0].0, "C", "A is there already");
        assert_eq!(all[1].days, [12, 20]);
        assert_eq!(all[2].weeks, 5);
        for (nth, idea) in all.iter().enumerate() {
            now["ignoredAppSuggestions"] = json!(never(idea));
            let left = some(&now);
            assert_eq!(left.len(), 2, "{nth}");
            assert!(left.iter().all(|one| one.kind != idea.kind));
        }
    }

    #[test]
    fn what_is_only_theirs_goes_first_and_with_its_numbers() {
        let mut now = json!({ "pinned": [
            { "id": "g", "kind": "group", "name": "G", "children": [
                { "id": "c", "kind": "app", "name": "Code", "path": "C:/code.exe" }] },
            { "id": "a", "kind": "app", "name": "Game", "path": "C:/a.exe" },
            { "id": "x", "kind": "app", "name": "X", "path": "C:/x.exe" },
            { "id": "b", "kind": "app", "name": "Chat", "path": "C:/b.exe" }
        ] });
        let some = |now: &Value| {
            let app = |name: &str| {
                (
                    name.to_lowercase(),
                    name.to_string(),
                    format!("C:/{name}.exe"),
                )
            };
            let found = crate::habits::Ideas {
                days: 20,
                rhythm: Some((
                    crate::rhythms::Rhythm {
                        from: 21,
                        to: 24,
                        days: [12, 15],
                        ..Default::default()
                    },
                    ["Code", "Mail", "Music"].map(app).into(),
                )),
                buried: Some(("c".into(), 18)),
                follows: Some((["a".into(), "b".into()], [9, 11])),
                ..Default::default()
            };
            worth(now, found)
        };
        let all = some(&now);
        let kinds: Vec<_> = all.iter().map(|one| one.kind).collect();
        assert_eq!(kinds, ["hours", "out", "beside"]);
        let hours = all[0].hours.as_ref().unwrap();
        assert_eq!(
            (&*hours.from, &*hours.to, hours.days.len()),
            ("21:00", "23:59", 5)
        );
        for lang in ["en", "es", "pt", "fr", "de"] {
            let words = super::super::super::words::words(lang);
            for (one, numbers) in all.iter().zip([["12", "15"], ["18", "20"], ["9", "11"]]) {
                let (says, does) = told(one, words);
                assert!(!says.contains('{') && !words.get(does).is_empty(), "{says}");
                assert!(
                    numbers.iter().all(|one| says.contains(one)),
                    "{lang}: {says}"
                );
            }
            assert!(!title(&all[0], words).is_empty());
        }
        for (nth, idea) in all.iter().enumerate() {
            now["ignoredAppSuggestions"] = json!(never(idea));
            assert_eq!(some(&now).len(), 2, "{nth}");
        }
        // Who has hours already, or no profiles, is not offered them.
        now["profileRules"] = json!({ "scheduleProfile": "Work" });
        assert!(some(&now).iter().all(|one| one.kind != "hours"));
        now["profileRules"] = Value::Null;
        now["parts"] = json!({ "profiles": false });
        assert!(some(&now).iter().all(|one| one.kind != "hours"));
    }

    #[test]
    fn every_language_has_its_news() {
        for lang in ["en", "es", "pt", "fr", "de"] {
            let all = releases(lang);
            assert!(
                all.len() > 1
                    && all[0]
                        .sections
                        .iter()
                        .all(|(_, title, notes)| { !title.is_empty() && !notes.is_empty() })
            );
        }
    }
}
