//! The first page: the dock as it is, how it is set, what it could have and
//! what Booki weighs. And what each version brought.
use super::super::sheet::{Act, Cell, Kind, Look};
use super::super::tiles::{stand, Picture};
use super::super::words::Words;
use super::build::{at, words, Build, IN, TIP};
use super::widgets::head;
use super::Pref;
use crate::config::PinnedApp;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Something Booki would do with the dock, from how it is used.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Idea {
    /// "add", "unused" or "group".
    pub kind: &'static str,
    /// The apps it is about: their name, their path and their pin.
    pub apps: Vec<(String, String, String)>,
    pub weeks: u32,
    /// On how many days it was used, out of how many.
    pub days: [usize; 2],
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

pub(super) fn page(to: &mut Build) {
    to.title("home", to.t("overhaul.home"), to.t("overhaul.welcome"));
    let [apps, widgets, groups] = counts(to.now);
    let now = to.now.clone();
    let upright = matches!(to.text("edge", "bottom"), "left" | "right");
    let top = to.y;
    if apps + widgets + groups > 0 {
        to.stage(&now, if upright { 280.0 } else { 170.0 });
    }
    to.y = to.y.max(top) + 10.0;
    newer(to);
    // How many there are of each, which lead to them.
    let mut x = to.x;
    for (label, many, page) in [
        ("overhaul.apps", apps, "apps"),
        ("tab.widgets", widgets, "widgets"),
        ("overhaul.groups", groups, "apps"),
    ] {
        let says = format!("{}  {many}", to.t(label));
        let wide = (to.measure)(&says, 13.0, 600) + 26.0;
        let look = Look::Button {
            glyph: "",
            kind: Kind::Quiet,
        };
        let cell = Cell::new([x, to.y, wide, 32.0], look, says);
        to.push(cell.does(Act::Pref(Pref::Go(page))));
        x += wide + 4.0;
    }
    let says = to.t("premium.addApps");
    let wide = (to.measure)(says, 13.0, 600) + 48.0;
    let look = Look::Button {
        glyph: "plus",
        kind: Kind::Primary,
    };
    let place = [to.x + to.wide - wide, to.y, wide, 32.0];
    to.push(Cell::new(place, look, says).does(act("add-apps", "")));
    to.y += 52.0;
    begin(to);
    today(to);
    glance(to);
    ideas(to);
    if to.on("homeTips", true) && apps >= 3 {
        tip(to, [apps, widgets, groups]);
    }
    weight(to);
    if let Some(news) = releases(crate::native_text::current()).first() {
        to.open();
        to.leads(to.t("parts.row"), to.t("parts.rowHint"), "parts");
        let title = format!("{} · v{}", to.t("cl.title"), news.version);
        to.button(
            (&title, &news.headline),
            to.t("ab.whatsNew"),
            Kind::Plain,
            act("whats-new", ""),
        );
        to.end("");
    }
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
    let label = (to.t("start.again"), to.t("start.againHint"));
    let goes = act("start-step", "0");
    to.button(label, to.t("start.begin"), Kind::Primary, goes);
    let place = to.row(42.0);
    to.push(Cell::new(place, Look::Leads, to.t("setup.dismiss")).does(act("setup-seen", "")));
    to.end("");
}

/// How the dock is today: what is used, what is spare and what was changed.
fn today(to: &mut Build) {
    let Some((most, days)) = to.state.facts.most.clone() else {
        return;
    };
    to.section("dock", to.t("home.today"));
    if days == 0 {
        let label = (to.t("home.soon"), to.t("home.soonHint"));
        to.line(label.0, label.1, [0.0, 0.0]);
    } else if let Some((name, _, times)) = most.first() {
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
        let ideas = &to.state.facts.ideas;
        if !ideas.iter().any(|idea| idea.kind == "unused") {
            done(to, to.t("home.spare"), to.t("home.spareHint"));
        }
    }
    let recent = to.state.facts.deeds.clone().unwrap_or_default();
    let recent: Vec<_> = recent.into_iter().take(2).collect();
    if to.on("parts.activity", true) {
        super::told::deeds(to, &recent);
        to.leads(to.t("activity.title"), to.t("activity.desc"), "activity");
    }
    to.end("");
}
fn done(to: &mut Build, label: &str, hint: &str) {
    let [x, y, w, h] = to.line(label, hint, [24.0, 24.0]);
    let place = [x + w - 18.0, y + (h - 18.0) / 2.0, 18.0, 18.0];
    to.push(Cell::new(place, Look::Mark("check", Kind::Primary), ""));
}

/// How it is set, and where to change it.
fn glance(to: &mut Build) {
    head(to, ("sliders", to.t("home.atGlance")), 0, None);
    let hides = match to.text("autoHideMode", "smart") {
        "off" => "beh.never",
        "edge" => "beh.idle",
        _ => "beh.covered",
    };
    let theme = to.words.of("theme", to.text("theme", "system"), "system");
    let edge = to.words.of("edge", to.text("edge", "bottom"), "bottom");
    let stuff = to
        .words
        .of("finish", to.text("surfaceStyle", "glass"), "glass");
    let notch = match to.text("notchMode", "attached") {
        "floating" => "be.notchModeFloating",
        "smart" => "be.notchModeSmart",
        _ => "be.notchModeAttached",
    };
    let size = format!("{:.0} px", to.number("iconSize", 48.0));
    let all = [
        ("eye", "beh.hide", to.t(hides).to_string(), "dock"),
        ("palette", "finish.title", stuff.into(), "appearance"),
        ("sun", "ap.theme", theme.into(), "appearance"),
        ("dock", "be.position", edge.into(), "dock"),
        ("notch", "beh.hidden", to.t(notch).into(), "notch"),
        ("grid", "ap.iconSize", size, "appearance"),
    ];
    let many = if to.wide < 520.0 { 2 } else { 3 };
    let all = all.into_iter().map(|(glyph, label, value, page)| {
        let label = to.t(label);
        let does = Act::Pref(Pref::Found(label.into(), page));
        (glyph, label, value, does)
    });
    let all = all.collect();
    to.quicks(all, many);
}

/// An idea with its reason, and what does it.
pub(crate) fn told(idea: &Idea, words: &Words) -> (String, &'static str) {
    let names: Vec<&str> = idea.apps.iter().map(|(name, ..)| name.as_str()).collect();
    let names = names.join(", ");
    match idea.kind {
        "add" => {
            let says = words.with("ideas.add", "name", &names);
            let [times, all] = idea.days.map(|days| days.to_string());
            let says = says.replace("{n}", &times).replace("{all}", &all);
            (says, "ideas.addDo")
        }
        "group" => (words.with("ideas.group", "names", &names), "ideas.groupDo"),
        _ => {
            let says = words.with("ideas.unused", "names", &names);
            let says = says.replace("{n}", &idea.weeks.to_string());
            (says, "ideas.unusedDo")
        }
    }
}

fn ideas(to: &mut Build) {
    let all = to.state.facts.ideas.clone();
    let thinks = to.state.talk.ready == Some(true) && to.on("parts.assistant", true);
    if (all.is_empty() && !thinks) || !to.on("usageRecommendationsEnabled", true) {
        return;
    }
    to.section("lightbulb", to.t("ideas.title"));
    for (nth, idea) in all.iter().enumerate() {
        let (title, does) = told(idea, to.words);
        let says = to.t(does);
        let button = (to.measure)(says, 13.0, 600) + 30.0;
        let faces = idea.apps.len().min(3) as f32;
        let from = 24.0 + faces * 32.0;
        let room = to.wide - from - button - 64.0;
        let tall = to.tall(&title, 13.0, room);
        let high = (tall + 26.0).max(56.0);
        let [x, y, wide, _] = to.row(high);
        for (at, (name, path, _)) in idea.apps.iter().take(3).enumerate() {
            let place = [
                x + 16.0 + at as f32 * 32.0,
                y + (high - 26.0) / 2.0,
                26.0,
                26.0,
            ];
            let look = Look::Face(Picture::Of(path.clone()), stand(name, path, "app"));
            to.push(Cell::new(place, look, ""));
        }
        let label = [x + from, y + (high - tall) / 2.0, room, tall];
        to.push(Cell::new(label, words(13.0, false, false), &*title));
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
    if thinks {
        let label = (to.t("ideas.think"), to.t("ideas.thinkHint"));
        let asks = act("ask-ideas", "");
        to.button(label, to.t("ideas.thinkDo"), Kind::Plain, asks);
    }
    to.end("");
}

fn tip(to: &mut Build, [_, widgets, groups]: [usize; 3]) {
    let all = [
        (
            "guide.widget",
            "overhaul.addWidget",
            Act::Pref(Pref::Go("widgets")),
        ),
        ("guide.group", "overhaul.apps", Act::Pref(Pref::Go("apps"))),
        (
            "guide.finish",
            "finish.title",
            Act::Pref(Pref::Go("appearance")),
        ),
    ];
    let first = match (widgets, groups) {
        (0, _) => 0,
        (_, 0) => 1,
        _ => 2,
    };
    let (says, label, goes) = all[(first + to.state.tip) % all.len()].clone();
    to.open();
    let says = to.t(says);
    let label = to.t(label);
    let button = (to.measure)(label, 13.0, 600) + 30.0;
    let room = to.wide - 86.0 - button - 88.0;
    let tall = to.tall(says, 13.0, room);
    let high = (tall + 28.0).max(70.0);
    let [x, y, wide, _] = to.row(high);
    let logo = [x + IN - 6.0, y + (high - 62.0) / 2.0, 62.0, 62.0];
    to.push(Cell::new(logo, Look::Logo("brand:points"), ""));
    let place = [x + 78.0, y + (high - tall) / 2.0, room, tall];
    to.push(Cell::new(place, words(13.0, false, false), says));
    let mut end = x + wide - TIP + 2.0;
    for (glyph, key, does) in [
        ("x", "guide.hide", "tips-off"),
        ("chevron-right", "guide.next", "tip-next"),
    ] {
        end -= 34.0;
        let place = [end, y + (high - 32.0) / 2.0, 32.0, 32.0];
        to.push(Cell::new(place, Look::Icon(glyph), to.t(key)).does(act(does, "")));
    }
    let place = [end - button - 8.0, y + (high - 32.0) / 2.0, button, 32.0];
    let look = Look::Button {
        glyph: "",
        kind: Kind::Plain,
    };
    to.push(Cell::new(place, look, label).does(goes));
    to.end("");
}

fn weight(to: &mut Build) {
    let Some(now) = to.state.facts.weight.clone() else {
        return;
    };
    to.section("zap", to.t("home.usageTitle"));
    let cpu = if now.cpu < 0.1 {
        "< 0.1".to_string()
    } else {
        format!("{:.1}", now.cpu)
    };
    let (_, point) = to.words.marks();
    // With this window open it is more than what it is all day: both are told.
    let rest = to.state.facts.rest.filter(|rest| *rest < now.memory);
    let rest = rest.map(|rest| (format!("{rest} MB"), to.t("home.usageRest")));
    let open = if rest.is_some() {
        "home.usageOpen"
    } else {
        "home.usageDock"
    };
    let all: Vec<_> = [
        rest,
        Some((format!("{} MB", now.memory), to.t(open))),
        Some((
            format!("{} %", cpu.replace('.', &point.to_string())),
            to.t("home.usageCpu"),
        )),
    ]
    .into_iter()
    .flatten()
    .collect();
    let [x, y, wide, _] = to.row(74.0);
    let part = (wide - IN) / all.len() as f32;
    for (nth, (value, label)) in all.into_iter().enumerate() {
        let x = x + nth as f32 * part + IN;
        let place = [x, y + 13.0, part - 24.0, 26.0];
        to.push(Cell::new(place, words(18.0, true, false), value));
        let place = [x, y + 40.0, part - 24.0, 18.0];
        to.push(Cell::new(place, words(12.0, false, true), label));
    }
    to.end("");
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
    let mut together: Vec<_> = group.iter().filter_map(|id| app(id)).collect();
    together.sort_by(|a, b| a.2.cmp(&b.2));
    if together.len() > 1 {
        all.push(Idea {
            kind: "group",
            apps: together,
            weeks: 0,
            days: [0; 2],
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
            weeks: 0,
            days: [times, days],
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
            days: [0; 2],
        });
    }
    all.retain(|idea| {
        idea.kind == "unused" || !never(idea).iter().any(|key| ignored.contains(key))
    });
    all.truncate(3);
    all
}

/// How an idea that was sent away is remembered.
pub(crate) fn never(idea: &Idea) -> Vec<String> {
    match idea.kind {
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
