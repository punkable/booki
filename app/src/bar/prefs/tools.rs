//! The page of the plugins: programs of others that add something to Booki,
//! what each one gives and the one thing to do next.
use super::super::cards;
use super::super::sheet::{Act, Cell, Kind, Look};
use super::build::{words, Build, IN};
use super::widgets::{collector, head};
use super::Pref;
use crate::colour::{parse, Rgb};
use crate::config::PinnedApp;

type One = (&'static str, &'static str, &'static str, &'static str);
/// What is seen and changed from Booki, with none of their windows open.
const HANDLED: [One; 3] = [
    ("godwit", "Godwit", "mail", "mail"),
    ("openlogi", "OpenLogi", "mouse", "devices"),
    ("openrgb", "OpenRGB", "lightbulb", "lighting"),
];
/// What gives Booki something it has not by itself.
const FEEDS: [One; 4] = [
    ("anarlog", "Anarlog", "people", "meetings"),
    ("yt-dlp", "yt-dlp", "download", "collector"),
    (
        "librehardwaremonitor",
        "LibreHardwareMonitor",
        "thermometer",
        "system",
    ),
    ("headsetcontrol", "HeadsetControl", "headphones", "devices"),
];
const SITES: [(&str, &str); 3] = [
    ("anarlog", "https://anarlog.so"),
    ("godwit", "https://godwit.email"),
    ("openlogi", "https://openlogi.org"),
];

fn all() -> impl Iterator<Item = &'static One> {
    HANDLED.iter().chain(&FEEDS)
}
pub(crate) const TERMS: &str = "https://github.com/punkable/booki/blob/main/TERMS.md";

/// How one of them is on this PC.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Tool {
    pub id: String,
    pub installed: bool,
    pub version: Option<String>,
    /// Whose copy it is: "booki", "shared" or "system".
    pub source: Option<String>,
    pub outdated: bool,
    pub latest: String,
    /// What opens it, for one that is not Booki's.
    pub path: Option<String>,
    pub license: String,
    pub repo: String,
    pub page: String,
    /// Windows brings it.
    pub external: bool,
    /// What comes with it, with their licences.
    pub with: Vec<String>,
}

pub(crate) fn ids() -> impl Iterator<Item = &'static str> {
    all().map(|(id, ..)| *id)
}

fn act(what: &'static str, about: &str) -> Act {
    Act::Pref(Pref::Do(what, about.into()))
}

fn own(id: &str) -> bool {
    SITES.iter().any(|(site, _)| *site == id)
}

/// Its widget is on the dock: which one.
fn there(to: &Build, widget: &str) -> Option<String> {
    let pins: Vec<PinnedApp> = serde_json::from_value(to.now["pinned"].clone()).ok()?;
    let mut all = pins
        .iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children));
    let found = all.find(|pin| pin.kind == "widget" && cards::widget_of(pin) == widget);
    found.map(|pin| pin.id.clone())
}

pub(super) fn page(to: &mut Build) {
    to.title("plugins", to.t("plugins.title"), to.t("plugins.hint"));
    if let Some(id) = to.state.asks.clone() {
        terms(to, &id);
    }
    if crate::pulse::AVAILABLE {
        super::studio::switches(to);
    }
    // Nothing is said of any of them that would have to be taken back.
    let Some(known) = to.state.facts.tools.clone() else {
        to.open();
        super::told::empty(to, to.t("plugins.looking"));
        return to.end("");
    };
    if !crate::pulse::AVAILABLE {
        super::studio::switches(to);
    }
    if !crate::pulse::AVAILABLE
        && (to.on("mediaTools.pulso", false) || to.on("mediaTools.estudio", false))
        && !known.iter().any(|t| t.id == "ffmpeg" && t.installed)
    {
        to.open();
        to.button(
            ("FFmpeg", to.t("pulso.needs")),
            to.t("plugins.turnOn"),
            Kind::Plain,
            act("tool-get", "ffmpeg"),
        );
        to.end("");
    }
    let of = |id: &str| known.iter().find(|tool| tool.id == id).cloned();
    for (glyph, title, some) in [
        ("sliders", "plugins.handled", &HANDLED[..]),
        ("plugins", "plugins.feeds", &FEEDS[..]),
    ] {
        to.level();
        head(to, (glyph, to.t(title)), 0, None);
        for &(id, name, glyph, hue) in some {
            let tool = of(id).unwrap_or_else(|| Tool {
                id: id.into(),
                ..Default::default()
            });
            row(to, &tool, (id, name, glyph, hue));
        }
        to.y += 8.0;
    }
}

fn row(
    to: &mut Build,
    tool: &Tool,
    (id, name, glyph, hue): (&'static str, &str, &'static str, &str),
) {
    let tint: Rgb = parse(hue).unwrap_or_else(|| cards::accent(hue));
    let busy = to.state.facts.busy.iter().any(|one| one == id);
    let pinned = there(to, hue);
    // The one thing to do next.
    let next = match () {
        () if busy => None,
        () if !tool.installed && own(id) => {
            Some((to.t("plugins.get").to_string(), Kind::Plain, "tool-site"))
        }
        () if !tool.installed => Some((to.t("plugins.turnOn").into(), Kind::Primary, "tool-get")),
        () if tool.outdated => {
            let says = to.words.with("plugins.update", "v", &tool.latest);
            Some((says, Kind::Primary, "tool-get"))
        }
        () if pinned.is_none() => Some((to.t("plugins.addDock").into(), Kind::Primary, "tool-pin")),
        () if own(id) => None,
        () => Some((to.t("gallery.configure").into(), Kind::Plain, "tool-see")),
    };
    to.open();
    to.places.push((name.into(), to.y));
    let open = to.state.open.contains(id);
    let gain = to.words.get(&format!("plugins.{id}.gain"));
    let [x, y, wide, high] = to.row(66.0);
    let cell = Cell::new(
        [x + 3.0, y + 3.0, wide - 6.0, high - 6.0],
        Look::Line2,
        name,
    );
    to.push(cell.says(gain).does(Act::Pref(Pref::Fold(id))));
    to.push(Cell::new(
        [x + IN, y + 14.0, 38.0, 38.0],
        Look::Emblem(glyph, tint),
        "",
    ));
    // The drawing has air at its sides.
    let mut end = x + wide - IN + 3.0;
    let mark = [end - 14.0, y + 26.0, 14.0, 14.0];
    let chevron = if open { "chevron-up" } else { "chevron-down" };
    to.push(Cell::new(mark, Look::Mark(chevron, Kind::Quiet), ""));
    end -= 26.0;
    if busy {
        let says = to.t("plugins.installing");
        let long = (to.measure)(says, 12.5, 400) + 10.0;
        end -= long;
        to.push(Cell::new(
            [end, y, long, high],
            words(12.5, false, true),
            says,
        ));
    } else if let Some((says, kind, does)) = next {
        let long = (to.measure)(&says, 13.0, 600) + 30.0;
        end -= long;
        let look = Look::Button { glyph: "", kind };
        let about = match (does, &pinned) {
            ("tool-see", Some(pin)) => pin.clone(),
            _ => id.to_string(),
        };
        let label = format!("{says}: {name}");
        let cell = Cell::new([end, y + 17.0, long, 32.0], look, says).says(label);
        to.push(cell.does(act(does, &about)));
    }
    let room = end - x - 76.0;
    let title = [x + 66.0, y + 14.0, room, 20.0];
    to.push(Cell::new(title, words(14.0, true, false), name));
    let state = match () {
        () if tool.installed && tool.outdated => format!("{} · {gain}", to.t("plugins.outdated")),
        () if tool.installed => format!("{} · {gain}", to.t("plugins.active")),
        () => gain.to_string(),
    };
    let under = [x + 66.0, y + 34.0, room, 17.0];
    to.push(Cell::new(under, words(12.0, false, true), state));
    if let Some((_, why)) = to.state.facts.trouble.iter().find(|(one, _)| one == id) {
        let why = why.clone();
        to.notice(3, &why, None);
    }
    if open {
        more(to, tool, id, name);
    }
    to.end("");
    to.y -= 10.0;
}

/// Who makes it, its licence and what else can be done.
fn more(to: &mut Build, tool: &Tool, id: &'static str, name: &str) {
    let note = super::told::empty;
    note(to, to.words.get(&format!("plugins.{id}.desc")));
    if own(id) {
        note(to, to.words.get(&format!("plugins.{id}.about")));
    } else {
        let version = tool.version.clone().unwrap_or_default();
        let by = to.words.with("plugins.by", "repo", &tool.repo);
        let all = [name, &version, &tool.license, &by];
        let all: Vec<&str> = all.into_iter().filter(|part| !part.is_empty()).collect();
        note(to, &all.join(" · "));
    }
    if !tool.with.is_empty() {
        let says = to
            .words
            .with("plugins.includes", "list", &tool.with.join(", "));
        note(to, &says);
    }
    let about = match tool.source.as_deref() {
        Some("system") => "plugins.onPcHint",
        Some("shared") => "plugins.sharedHint",
        _ => "",
    };
    if !about.is_empty() {
        note(to, to.t(about));
    }
    if id == "librehardwaremonitor" {
        note(to, to.t("plugins.sensorWarning"));
    }
    if id == "yt-dlp" && tool.installed {
        collector(to);
    }
    let mut leads = Vec::new();
    if let Some(path) = tool.path.clone().filter(|_| id == "openlogi") {
        leads.push((to.t("system.open"), Act::Launch(path, Vec::new())));
    }
    if id == "openrgb" && tool.installed {
        leads.push((to.t("system.open"), act("lamps", "")));
    }
    leads.push((to.t("plugins.source"), act("tool-page", id)));
    let bookis = tool
        .source
        .as_deref()
        .is_none_or(|source| source == "booki");
    if tool.installed && !tool.external && !own(id) && bookis {
        leads.push((to.t("plugins.remove"), act("tool-gone", id)));
    }
    for (says, does) in leads {
        let place = to.row(42.0);
        to.push(Cell::new(place, Look::Leads, says).does(does));
    }
}

/// What every one of them shares, said when it matters: before the first.
fn terms(to: &mut Build, id: &str) {
    let name = all()
        .find(|(own, ..)| *own == id)
        .map_or(id, |(_, name, ..)| name);
    let title = to.words.with("plugins.beforeInstall", "name", name);
    to.open();
    let room = to.wide - IN * 2.0;
    let (how, says) = (to.t("plugins.howItWorks"), to.t("plugins.terms"));
    let (a, b) = (to.tall(how, 13.0, room), to.tall(says, 13.0, room));
    let [x, y, ..] = to.row(a + b + 126.0);
    let place = [x + IN, y + 16.0, room, 22.0];
    to.push(Cell::new(place, words(15.0, true, false), title));
    to.push(Cell::new(
        [x + IN, y + 44.0, room, a + 2.0],
        words(13.0, false, false),
        how,
    ));
    let place = [x + IN, y + 54.0 + a, room, b + 2.0];
    to.push(Cell::new(place, words(13.0, false, false), says));
    let top = y + a + b + 72.0;
    let mut left = x + IN;
    for (key, kind, does) in [
        ("plugins.acceptInstall", Kind::Primary, act("terms-yes", id)),
        ("trash.cancel", Kind::Plain, act("terms-no", "")),
        (
            "plugins.termsLink",
            Kind::Quiet,
            Act::Launch(TERMS.into(), Vec::new()),
        ),
    ] {
        let says = to.t(key);
        let long = (to.measure)(says, 13.0, 600) + 32.0;
        let look = Look::Button { glyph: "", kind };
        to.push(Cell::new([left, top, long, 32.0], look, says).does(does));
        left += long + 8.0;
    }
    to.end("");
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn site(id: &str) -> Option<&'static str> {
    if id == "winget" {
        return Some("ms-windows-store://pdp/?ProductId=9NBLGGH4NNS1");
    }
    SITES
        .iter()
        .find(|(own, _)| *own == id)
        .map(|(_, site)| *site)
}
/// The widget that shows what it brings.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn widget(id: &str) -> Option<&'static str> {
    let found = all().find(|(own, ..)| *own == id)?;
    (!found.3.starts_with('#')).then_some(found.3)
}

#[cfg(test)]
mod tests {
    use super::super::tests::drawn;
    use super::super::Prefs;
    use super::*;
    use serde_json::json;

    #[test]
    fn each_one_offers_only_what_comes_next() {
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["pinned"] = json!([{ "id": "w", "kind": "widget", "widget": "lighting" }]);
        let tool = |id: &str, installed: bool, outdated: bool| Tool {
            id: id.into(),
            installed,
            outdated,
            latest: "9".into(),
            ..Default::default()
        };
        let mut prefs = Prefs {
            page: "plugins",
            ..Default::default()
        };
        let next = |prefs: &Prefs, lang: &str| -> Vec<(&'static str, String)> {
            let sheet = drawn(prefs, &now, 900.0, lang);
            let some = sheet.cells.into_iter().filter_map(|cell| match cell.act {
                Some(Act::Pref(Pref::Do(what, about))) if what.starts_with("tool-") => {
                    Some((what, about))
                }
                _ => None,
            });
            some.collect()
        };
        // Before it is known what there is, nothing is offered nor denied.
        assert!(next(&prefs, "en").is_empty());
        prefs.facts.tools = Some(vec![
            tool("openrgb", true, false),
            tool("yt-dlp", true, true),
            tool("headsetcontrol", true, false),
            tool("librehardwaremonitor", false, false),
        ]);
        let all = next(&prefs, "en");
        for one in [
            ("tool-see", "w"),
            ("tool-get", "yt-dlp"),
            ("tool-pin", "headsetcontrol"),
            ("tool-get", "librehardwaremonitor"),
            ("tool-site", "openlogi"),
        ] {
            assert!(all.contains(&(one.0, one.1.to_string())), "{one:?}");
        }
        prefs.facts.busy.push("yt-dlp".into());
        assert!(!next(&prefs, "en").contains(&("tool-get", "yt-dlp".into())));
        prefs.open.extend(ids());
        prefs.asks = Some("openrgb".into());
        for lang in ["es", "pt", "fr", "de"] {
            next(&prefs, lang);
        }
    }
}
