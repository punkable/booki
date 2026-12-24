//! The page of the apps and folders: all that is on the dock in its order,
//! what can be added, and what each one can be told.
use super::super::cards;
use super::super::flyout::COLOURS;
use super::super::sheet::{Act, Box4, Cell, Kind, Look, Menu};
use super::super::tiles::{colour_of, glyph_of, name_of, picture, stand, Picture};
use super::super::words::{library, Words};
use super::build::{words, Build};
use super::widgets::{crumbs, head};
use super::Pref;
use crate::colour::parse;
use crate::config::PinnedApp;
use serde_json::{json, Value};

const ROW: f32 = 46.0;
const IN: f32 = 34.0;

/// An app that can go on the dock.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Offer {
    pub name: String,
    pub path: String,
    /// How it is told from another one, whatever it is opened by.
    pub key: String,
    pub open: bool,
    /// Its place among the most used.
    pub used: Option<usize>,
    /// A part of Windows, or something people seldom look for.
    pub tool: bool,
}

/// The address of a page, if that is what was written: "example.com" too.
pub(crate) fn site(written: &str) -> Option<String> {
    let text = written.trim();
    let whole = if text.contains("://") {
        text.to_string()
    } else {
        format!("https://{text}")
    };
    let link = super::super::fetches::link(&whole)?;
    let host = link
        .split("://")
        .nth(1)?
        .split(['/', '?', '#', ':'])
        .next()?;
    let (name, end) = host.rsplit_once('.')?;
    let known = end.len() >= 2 && end.chars().all(|letter| letter.is_alphabetic());
    // A program is no page.
    let file = ["exe", "lnk", "msi", "bat"].contains(&end.to_lowercase().as_str());
    (!name.is_empty() && known && !file).then_some(link)
}

fn act(what: &'static str, about: &str) -> Act {
    Act::Pref(Pref::Do(what, about.into()))
}

fn pins(now: &Value) -> Vec<PinnedApp> {
    serde_json::from_value(now["pinned"].clone()).unwrap_or_default()
}

fn kind(pin: &PinnedApp, words: &Words) -> String {
    let key = match pin.kind.as_str() {
        "group" => {
            let many = pin.children.len().to_string();
            return words.with("library.kind.group", "n", &many);
        }
        "folder" => "library.kind.folder",
        "widget" => "library.kind.widget",
        "app" if pin.path.to_lowercase().starts_with("http") => "library.kind.web",
        "app" => "library.kind.app",
        _ => "library.kind.other",
    };
    words.get(key).into()
}

/// What a pin looks like, in a square.
pub(super) fn face(pin: &PinnedApp, at: Box4) -> Cell {
    let look = match pin.kind.as_str() {
        "group" => {
            let some = pin.children.iter().filter(|child| child.kind != "widget");
            let mini = |child: &PinnedApp| {
                let stand = stand(&child.name, &child.path, &child.kind);
                (picture(child), stand)
            };
            Look::Badge {
                glyph: glyph_of(pin),
                colour: colour_of(pin),
                minis: some.take(4).map(mini).collect(),
            }
        }
        "widget" => {
            let widget = cards::widget_of(pin);
            Look::Emblem(cards::glyph_of(widget), cards::accent(widget))
        }
        "separator" => Look::Mark("minus", Kind::Quiet),
        "trash" => Look::Mark("trash", Kind::Plain),
        "action" if pin.icon.is_none() => Look::Mark("settings", Kind::Plain),
        _ => Look::Face(picture(pin), stand(&pin.name, &pin.path, &pin.kind)),
    };
    Cell::new(at, look, "")
}

fn fits(name: &str, query: &str) -> bool {
    let name = super::plain(name);
    query.split_whitespace().all(|term| name.contains(term))
}

pub(super) fn page(to: &mut Build) {
    let all = pins(to.now);
    if let Some(id) = &to.state.pin {
        if let Some(pin) = super::super::pins::find(&all, id) {
            return detail(to, pin, &all);
        }
    }
    to.title(
        "folder",
        to.t("overhaul.appsFolders"),
        to.t("library.pageHint"),
    );
    if !all.is_empty() {
        let now = to.now.clone();
        let upright = matches!(to.text("edge", "bottom"), "left" | "right");
        to.stage(&now, if upright { 260.0 } else { 150.0 });
        to.y += 22.0;
    }
    let many = all.iter().filter(|pin| pin.kind != "separator").count();
    let query = if to.state.writing == "apps" {
        super::plain(&to.state.written)
    } else {
        String::new()
    };
    head(to, to.t("gallery.onDock"), many, None);
    // In line with its name: look for one, put in order, add something else.
    let top = to.y - 42.0;
    let mut end = to.x + to.wide;
    for (glyph, key, menu) in [
        ("plus", "library.alsoAdd", "also"),
        ("sort", "library.sort", "sort"),
    ] {
        end -= 34.0;
        let place = [end, top, 34.0, 32.0];
        let menu = Menu::Library(menu);
        let cell = Cell::new(place, Look::Icon(glyph), to.t(key));
        to.push(cell.does(Act::Menu(menu)));
        end -= 6.0;
    }
    let title = (to.measure)(to.t("gallery.onDock"), 15.0, 600) + 56.0;
    let wide = (end - to.x - title).clamp(110.0, 260.0);
    to.field(
        "apps",
        [end - wide, top, wide, 32.0],
        to.t("library.search"),
        "",
    );

    if to.state.chosen.len() > 1 {
        chosen(to, &all);
    }
    let mut any = false;
    to.open();
    for pin in &all {
        let name = name_of(pin, to.words);
        let inside = pin.children.iter();
        let found: Vec<&PinnedApp> = inside
            .filter(|child| fits(&name_of(child, to.words), &query))
            .collect();
        let here = fits(&name, &query) && (query.is_empty() || pin.kind != "separator");
        if !here && (query.is_empty() || found.is_empty()) {
            continue;
        }
        any = true;
        let folded = query.is_empty() && to.state.folded.contains(&pin.id);
        row(to, pin, 0.0, (pin.kind == "group").then_some(folded));
        if !folded {
            for child in if here {
                pin.children.iter().collect()
            } else {
                found
            } {
                row(to, child, IN, None);
            }
        }
    }
    to.end("");
    if all.is_empty() {
        let says = to.t("overhaul.empty");
        let place = [to.x, to.y, to.wide, 40.0];
        to.push(Cell::new(place, words(13.0, false, true), says));
        to.y += 50.0;
    } else if query.is_empty() {
        to.y -= 10.0;
        let place = [to.x + 4.0, to.y, to.wide, 18.0];
        let hint = to.t("library.orderHint");
        to.push(Cell::new(place, words(12.0, false, true), hint));
        to.y += 34.0;
    }
    offers(to, &all, &query, any);
}

/// A pin: a click opens its page, and it is dragged to its place.
fn row(to: &mut Build, pin: &PinnedApp, inset: f32, folded: Option<bool>) {
    let [x, y, wide, tall] = to.row(ROW);
    let (x, wide) = (x + inset, wide - inset);
    let name = match &pin.style {
        Some(style) if pin.kind == "widget" => {
            let own = style["device"].as_str().filter(|own| !own.is_empty());
            own.map_or_else(|| name_of(pin, to.words), str::to_string)
        }
        _ => name_of(pin, to.words),
    };
    let on = to.state.chosen.contains(&pin.id);
    let cell = Cell::new(
        [x + 3.0, y + 2.0, wide - 6.0, tall - 4.0],
        Look::Line2,
        &*name,
    );
    let kind = kind(pin, to.words);
    let cell = cell.says(&*kind).of(&*pin.id).chosen(on);
    to.push(
        cell.does(act("pin-open", &pin.id))
            .menu(Menu::Pin(pin.id.clone())),
    );
    let side = 26.0;
    to.push(face(pin, [x + 14.0, y + (tall - side) / 2.0, side, side]));
    let missing = to.state.facts.missing.contains(&pin.id);
    let room = wide - 54.0 - 90.0;
    let label = [x + 54.0, y, room * 0.62, tall];
    to.push(Cell::new(label, words(13.5, false, false), name.clone()));
    let about = if missing {
        to.t("library.missing").to_string()
    } else {
        kind
    };
    let under = [x + 54.0 + room * 0.62, y, room * 0.38, tall];
    let look = if missing {
        Look::Bad
    } else {
        words(12.0, false, true)
    };
    to.push(Cell::new(under, look, about));
    let more = [x + wide - 42.0, y + 8.0, 30.0, 30.0];
    let says = format!("{}: {name}", to.t("library.more"));
    let menu = Act::Menu(Menu::Pin(pin.id.clone()));
    to.push(Cell::new(more, Look::Icon("more"), says).does(menu));
    if let Some(folded) = folded {
        let key = if folded {
            "library.unfold"
        } else {
            "library.fold"
        };
        let says = to.words.with(key, "name", &name);
        let glyph = if folded { "chevron-down" } else { "chevron-up" };
        let place = [x + wide - 76.0, y + 8.0, 30.0, 30.0];
        let cell = Cell::new(place, Look::Icon(glyph), says);
        to.push(cell.does(act("pin-fold", &pin.id)));
    }
}

/// What can be done with several at once.
fn chosen(to: &mut Build, all: &[PinnedApp]) {
    let many = to.state.chosen.len();
    let says = to.words.with("library.selected", "n", &many.to_string());
    let place = [to.x, to.y, to.wide, 48.0];
    to.push(Cell::new(place, Look::Told(0), ""));
    let label = [to.x + 42.0, to.y, 160.0, 48.0];
    to.push(Cell::new(label, words(13.0, true, false), says));
    let mut end = to.x + to.wide - 8.0;
    let joins = to.state.chosen.iter().all(|id| {
        let pin = super::super::pins::find(all, id);
        pin.is_some_and(|pin| matches!(pin.kind.as_str(), "app" | "folder" | "action"))
    });
    for (glyph, key, does) in [
        ("", "trash.cancel", "chosen-none"),
        ("trash", "apps.remove", "chosen-gone"),
        ("folder-plus", "library.group", "chosen-group"),
    ] {
        if does == "chosen-group" && !joins {
            continue;
        }
        let says = to.t(key);
        let glyphed = if glyph.is_empty() { 28.0 } else { 48.0 };
        let wide = (to.measure)(says, 13.0, 600) + glyphed;
        end -= wide;
        let look = Look::Button {
            glyph,
            kind: Kind::Plain,
        };
        let place = [end, to.y + 8.0, wide, 32.0];
        to.push(Cell::new(place, look, says).does(act(does, "")));
        end -= 6.0;
    }
    to.y += 60.0;
}

/// The apps of this PC that are not there yet: those that are used most, or
/// all that a search finds.
fn offers(to: &mut Build, pins: &[PinnedApp], query: &str, any: bool) {
    if let Some(site) = site(&to.state.written).filter(|_| !query.is_empty()) {
        to.open();
        let label = (to.t("apps.web"), site.as_str());
        let add = act("site-add", &site);
        to.button(label, to.t("apps.webAdd"), Kind::Primary, add);
        to.end("");
        return;
    }
    let Some(shelf) = to.state.facts.shelf.clone() else {
        return;
    };
    let paths = pins
        .iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children));
    let there: Vec<String> = paths
        .filter(|pin| !pin.path.is_empty())
        .map(|pin| shelf.keys.get(&pin.path).unwrap_or(&pin.path).clone())
        .collect();
    let free = |one: &&Offer| !there.contains(&one.key);
    let whole = to.state.open.contains("shelf");
    let learns = to.on("usageRecommendationsEnabled", true);
    let ignored: Vec<String> = super::build::at(to.now, "ignoredAppSuggestions")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| Some(one.as_str()?.replace('\\', "/").to_lowercase()))
        .collect();
    let found: Vec<&Offer> = if !query.is_empty() {
        let mut found: Vec<&Offer> = shelf
            .apps
            .iter()
            .filter(free)
            .filter(|one| fits(&one.name, query))
            .collect();
        found.sort_by_key(|one| (one.tool, !super::plain(&one.name).starts_with(query)));
        found.truncate(12);
        found
    } else if whole {
        let mut all: Vec<&Offer> = shelf.apps.iter().filter(free).collect();
        all.sort_by_key(|one| (one.tool, !one.open, super::plain(&one.name)));
        all
    } else if learns {
        let known = |one: &&Offer| {
            one.used.is_some() && !ignored.contains(&one.path.replace('\\', "/").to_lowercase())
        };
        let mut used: Vec<&Offer> = shelf.apps.iter().filter(free).filter(known).collect();
        used.sort_by_key(|one| one.used);
        used.truncate(6);
        used
    } else {
        Vec::new()
    };
    if found.is_empty() && !query.is_empty() {
        if !any {
            let place = [to.x, to.y, to.wide, 40.0];
            to.push(Cell::new(place, words(13.0, false, true), to.t("add.none")));
            to.y += 50.0;
        }
        return;
    }
    let title = if query.is_empty() && !whole && !found.is_empty() {
        "library.missed"
    } else {
        "library.title"
    };
    head(to, to.t(title), 0, None);
    let many = ((to.wide + 10.0) / 230.0).floor().clamp(1.0, 3.0);
    let wide = (to.wide - 10.0 * (many - 1.0)) / many;
    let count = found.len();
    for (at, one) in found.into_iter().enumerate() {
        let (column, line) = (at as f32 % many, (at as f32 / many).floor());
        let place = [
            to.x + column * (wide + 10.0),
            to.y + line * 54.0,
            wide,
            46.0,
        ];
        let row = json!([one.name, one.path]).to_string();
        let cell = Cell::new(place, Look::Offer(one.open), &*one.name);
        to.cells.push(cell.does(act("app-pin", &row)));
        let icon = [place[0] + 12.0, place[1] + 10.0, 26.0, 26.0];
        let look = Look::Face(
            Picture::Of(one.path.clone()),
            stand(&one.name, &one.path, "app"),
        );
        to.cells.push(Cell::new(icon, look, ""));
    }
    to.y += (count as f32 / many).ceil() * 54.0 + 6.0;
    let mut x = to.x;
    let all = (
        if whole { "chevron-up" } else { "grid" },
        if whole { "library.done" } else { "add.all" },
        Act::Pref(Pref::Fold("shelf")),
    );
    let into = to.state.pin.clone().unwrap_or_default();
    for (glyph, key, does) in [
        all,
        ("app", "add.browse", act("browse", &into)),
        ("folder", "apps.addFolder", act("browse-folder", &into)),
        ("refresh", "apps.refresh", act("shelf-again", "")),
    ] {
        let says = to.t(key);
        let long = (to.measure)(says, 13.0, 600) + 48.0;
        if x + long > to.x + to.wide {
            x = to.x;
            to.y += 40.0;
        }
        let look = Look::Button {
            glyph,
            kind: Kind::Plain,
        };
        to.push(Cell::new([x, to.y, long, 32.0], look, says).does(does));
        x += long + 8.0;
    }
    to.y += 50.0;
}

/// One pin, or a group with what it holds.
fn detail(to: &mut Build, pin: &PinnedApp, all: &[PinnedApp]) {
    let name = name_of(pin, to.words);
    crumbs(to, to.t("overhaul.appsFolders"), &name);
    to.open();
    let [x, y, wide, _] = to.row(84.0);
    to.push(face(pin, [x + 18.0, y + 16.0, 52.0, 52.0]));
    let title = [x + 86.0, y + 20.0, wide - 150.0, 22.0];
    to.push(Cell::new(title, words(16.0, true, false), &*name));
    let about = kind(pin, to.words);
    let under = [x + 86.0, y + 43.0, wide - 150.0, 18.0];
    to.push(Cell::new(under, words(12.5, false, true), about));
    let more = [x + wide - 48.0, y + 26.0, 32.0, 32.0];
    let menu = Act::Menu(Menu::Pin(pin.id.clone()));
    to.push(Cell::new(more, Look::Icon("more"), to.t("library.more")).does(menu));
    if pin.kind != "separator" {
        let place = to.line(to.t("refine.name"), "", [(to.wide * 0.5).min(300.0), 34.0]);
        to.field("pin.name", place, to.t("refine.name"), &pin.name);
    }
    let file = matches!(pin.kind.as_str(), "app" | "folder");
    if file && !pin.path.is_empty() {
        let missing = to.state.facts.missing.contains(&pin.id);
        let label = (to.t("library.location"), pin.path.as_str());
        to.button(
            label,
            to.t("apps.reassign"),
            Kind::Plain,
            act("relocate", &pin.id),
        );
        if missing {
            to.notice(2, to.t("apps.missing"), None);
        } else {
            let place = to.row(44.0);
            let cell = Cell::new(place, Look::Leads, to.t("apps.openLoc"));
            to.push(cell.does(Act::Location(pin.path.clone())));
        }
    }
    if pin.kind == "group" {
        look(to, pin);
        to.section("keyboard", to.t("sc.pin"));
        super::pages::pin_shortcut(to, pin);
        to.end("");
        head(to, to.t("apps.inDock"), pin.children.len(), None);
        if pin.children.is_empty() {
            let says = to.t("library.groupEmpty");
            let tall = to.tall(says, 13.0, to.wide);
            let place = [to.x, to.y, to.wide, tall + 4.0];
            to.push(Cell::new(place, words(13.0, false, true), says));
            to.y += tall + 22.0;
        } else {
            to.open();
            for child in &pin.children {
                row(to, child, 0.0, None);
            }
            to.end("");
        }
        let query = if to.state.writing == "apps" {
            super::plain(&to.state.written)
        } else {
            String::new()
        };
        let place = [to.x, to.y, to.wide.min(300.0), 32.0];
        to.field("apps", place, to.t("apps.search"), "");
        to.y += 44.0;
        return offers(to, all, &query, false);
    }
    if file {
        to.section("keyboard", to.t("sc.pin"));
        super::pages::pin_shortcut(to, pin);
    }
    if file || pin.kind == "action" {
        icon(to, pin);
    }
}

/// The colour and the glyph of a group.
fn look(to: &mut Build, pin: &PinnedApp) {
    to.section("palette", to.t("library.appearance"));
    let style = pin.style.clone().unwrap_or_default();
    let now = style["color"].as_str().unwrap_or("").to_lowercase();
    let set = |key: &'static str, value: Value| Act::Style(pin.id.clone(), key, value);
    let side = 30.0;
    let many = ((to.wide - 32.0 + 8.0) / (side + 8.0)).floor();
    to.line(to.t("group.color"), "", [0.0, 0.0]);
    let top = to.y - 4.0;
    let auto = Cell::new(
        [to.x + 16.0, top, side, side],
        Look::Icon("grid"),
        to.t("group.auto"),
    );
    to.push(auto.chosen(now.is_empty()).does(set("color", Value::Null)));
    for (nth, (name, hex)) in COLOURS.into_iter().enumerate() {
        let at = nth as f32 + 1.0;
        let place = [
            to.x + 16.0 + (at % many) * (side + 8.0),
            top + (at / many).floor() * (side + 8.0),
            side,
            side,
        ];
        let colour = parse(hex).unwrap_or_default();
        let cell = Cell::new(place, Look::Swatch(colour), name).chosen(now == hex);
        to.push(cell.does(set("color", json!(hex))));
    }
    to.y = top + (13.0 / many).ceil() * (side + 8.0) + 8.0;
    to.line(to.t("group.icon"), to.t("group.iconHint"), [0.0, 0.0]);
    let now = style["glyph"].as_str().unwrap_or("").to_string();
    let none = ("grid", to.t("group.auto").to_string(), String::new());
    let all = library().iter().map(|glyph| {
        let name = glyph.trim_start_matches("lib:");
        (*glyph, name.to_string(), name.to_string())
    });
    glyphs(to, std::iter::once(none).chain(all), |name| {
        let value = if name.is_empty() {
            Value::Null
        } else {
            json!(name)
        };
        (now == name, set("glyph", value))
    });
}

fn glyphs(
    to: &mut Build,
    all: impl Iterator<Item = (&'static str, String, String)>,
    does: impl Fn(&str) -> (bool, Act),
) {
    let side = 38.0;
    let many = ((to.wide - 32.0 + 6.0) / (side + 6.0)).floor();
    let top = to.y - 4.0;
    let mut count = 0.0;
    for (at, (glyph, says, name)) in all.enumerate() {
        let at = at as f32;
        let place = [
            to.x + 16.0 + (at % many) * (side + 6.0),
            top + (at / many).floor() * (side + 6.0),
            side,
            side,
        ];
        let (on, act) = does(&name);
        to.push(
            Cell::new(place, Look::Icon(glyph), says)
                .chosen(on)
                .does(act),
        );
        count = at + 1.0;
    }
    to.y = top + (count / many).ceil() * (side + 6.0) + 10.0;
}

/// Another icon for an app: one of the library, a picture, or its own.
fn icon(to: &mut Build, pin: &PinnedApp) {
    to.section("image", to.t("library.icon"));
    let kept = pin.icon.clone().unwrap_or_default();
    let mut parts = kept.trim_start_matches("lib:").split(':');
    let drawn = kept.starts_with("lib:");
    let name = parts.next().filter(|_| drawn).unwrap_or("").to_string();
    let style = parts
        .next()
        .filter(|_| drawn)
        .unwrap_or("badge")
        .to_string();
    let label = (to.t("icon.title"), "");
    let change = Act::ChangeIcon(pin.id.clone());
    to.button(label, to.t("icon.upload"), Kind::Plain, change);
    if pin.icon.is_some() {
        let place = to.row(44.0);
        let own = Act::ClearIcon(pin.id.clone());
        to.push(Cell::new(place, Look::Leads, to.t("icon.reset")).does(own));
    }
    if drawn {
        let options = ["badge", "glyph", "tint"].map(|one| {
            let says = to.words.get(&format!("icon.style.{one}"));
            (one, says)
        });
        to.segments("icon.style", &style, (to.t("w.variant"), ""), &options);
    }
    to.row(16.0);
    let id = pin.id.clone();
    let all = library().iter().map(|glyph| {
        let name = glyph.trim_start_matches("lib:");
        (*glyph, name.to_string(), name.to_string())
    });
    glyphs(to, all, |one| {
        let wears = format!("{id} lib:{one}:{style}");
        (name == one, act("icon", &wears))
    });
}

/// Where a pin that is dragged would go.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Goes {
    /// With another one: into a group, or to make one.
    With(String),
    /// Before another one, or at the end, of the bar or of a group.
    Before(Option<String>, Option<String>),
}

/// Over which row it is, and which part of it; and where to show it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn goes(
    pins: &[PinnedApp],
    rows: &[(String, Box4)],
    carried: &str,
    y: f32,
) -> Option<(Goes, Box4)> {
    let find = super::super::pins::find;
    let kind = |id: &str| find(pins, id).map_or("", |pin| pin.kind.as_str());
    let group_of = |id: &str| {
        let holds = |pin: &&PinnedApp| pin.children.iter().any(|child| child.id == id);
        pins.iter().find(holds).map(|pin| pin.id.clone())
    };
    let joins = matches!(kind(carried), "app" | "folder" | "action" | "widget");
    let at = rows
        .iter()
        .position(|(_, [_, top, _, tall])| y < top + tall);
    let at = at.unwrap_or(rows.len().checked_sub(1)?);
    let (id, [x, top, w, h]) = &rows[at];
    let part = (y - top) / h;
    let other = kind(id);
    let inside = group_of(id);
    let meets = match other {
        "group" => joins,
        "app" | "folder" | "action" => joins && inside.is_none() && kind(carried) != "widget",
        _ => false,
    };
    if id != carried && meets && (0.28..0.72).contains(&part) {
        return Some((Goes::With(id.clone()), [*x, *top, *w, *h]));
    }
    // A group does not go inside another.
    let inside = if kind(carried) == "group" {
        None
    } else {
        inside
    };
    let row = match &inside {
        Some(group) => find(pins, group)?.children.as_slice(),
        None => pins,
    };
    let here = row.iter().position(|pin| pin.id == *id);
    let after = part >= 0.5;
    let opened = after
        && other == "group"
        && joins
        && rows
            .get(at + 1)
            .is_some_and(|(next, _)| group_of(next).as_ref() == Some(id));
    let line = if after { top + h - 1.0 } else { top - 1.0 };
    let mark = [*x, line, *w, 2.0];
    if opened {
        let first = find(pins, id)?.children.first().map(|pin| pin.id.clone());
        return Some((Goes::Before(Some(id.clone()), first), mark));
    }
    let next = match here {
        Some(here) if after => row.get(here + 1).map(|pin| pin.id.clone()),
        Some(_) => Some(id.clone()),
        // One inside a group, for something that cannot go in: after it.
        None => {
            let group = group_of(id)?;
            let at = pins.iter().position(|pin| pin.id == group)?;
            pins.get(at + 1).map(|pin| pin.id.clone())
        }
    };
    Some((Goes::Before(inside, next), mark))
}

/// The pins in another order; what a line parts stays apart.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn sorted(
    pins: Vec<PinnedApp>,
    by: &str,
    names: impl Fn(&PinnedApp) -> String,
    rank: impl Fn(&PinnedApp) -> usize,
) -> Vec<PinnedApp> {
    const KINDS: [&str; 6] = ["app", "folder", "group", "widget", "action", "trash"];
    let moves =
        |pin: &PinnedApp| by == "kind" || matches!(pin.kind.as_str(), "app" | "folder" | "group");
    let mut all = Vec::with_capacity(pins.len());
    for part in pins.split_inclusive(|pin| pin.kind == "separator") {
        let (line, part) = match part.split_last() {
            Some((last, rest)) if last.kind == "separator" => (Some(last), rest),
            _ => (None, part),
        };
        let mut going: Vec<&PinnedApp> = part.iter().filter(|pin| moves(pin)).collect();
        match by {
            "name" => going.sort_by_key(|pin| super::plain(&names(pin))),
            "used" => going.sort_by_key(|pin| rank(pin)),
            _ => going.sort_by_key(|pin| KINDS.iter().position(|kind| *kind == pin.kind)),
        }
        let mut going = going.into_iter();
        all.extend(part.iter().map(|pin| {
            let next = if moves(pin) { going.next() } else { None };
            next.unwrap_or(pin).clone()
        }));
        all.extend(line.cloned());
    }
    all
}

#[cfg(test)]
mod tests {
    use super::super::tests::drawn;
    use super::super::Prefs;
    use super::*;

    fn pin(id: &str, kind: &str) -> PinnedApp {
        PinnedApp {
            id: id.into(),
            name: id.into(),
            kind: kind.into(),
            ..Default::default()
        }
    }
    fn some() -> Vec<PinnedApp> {
        let mut group = pin("g", "group");
        group.children = vec![pin("in1", "app"), pin("in2", "app")];
        vec![pin("a", "app"), group, pin("b", "app"), pin("w", "widget")]
    }
    fn rows() -> Vec<(String, Box4)> {
        let ids = ["a", "g", "in1", "in2", "b", "w"];
        let place =
            |(at, id): (usize, &&str)| (id.to_string(), [0.0, at as f32 * 50.0, 300.0, 50.0]);
        ids.iter().enumerate().map(place).collect()
    }

    #[test]
    fn an_address_is_told_from_the_name_of_an_app() {
        for (text, is) in [
            ("example.com", "https://example.com"),
            ("HTTP://a.b.es/C", "http://a.b.es/C"),
        ] {
            assert_eq!(super::site(text).as_deref(), Some(is));
        }
        for text in [
            "",
            "notepad",
            "notepad.exe",
            "paint 3.0",
            "3.14",
            "file://a.b/c",
            "me@x.",
            ".com",
        ] {
            assert_eq!(super::site(text), None, "{text}");
        }
    }

    #[test]
    fn a_pin_goes_with_another_before_it_or_inside_its_group() {
        let to = |carried: &str, y: f32| goes(&some(), &rows(), carried, y).unwrap().0;
        let before = |group: Option<&str>, id: Option<&str>| {
            Goes::Before(group.map(str::to_string), id.map(str::to_string))
        };
        assert_eq!(to("b", 25.0), Goes::With("a".into()));
        assert_eq!(to("b", 4.0), before(None, Some("a")));
        assert_eq!(to("b", 75.0), Goes::With("g".into()));
        assert_eq!(to("b", 97.0), before(Some("g"), Some("in1")), "its first");
        assert_eq!(to("b", 125.0), before(Some("g"), Some("in2")));
        assert_eq!(to("b", 197.0), before(Some("g"), None), "its last");
        assert_eq!(to("a", 900.0), before(None, None), "under all of them");
        assert_eq!(to("g", 125.0), before(None, Some("b")), "a group stays out");
        assert_eq!(
            to("w", 25.0),
            before(None, Some("g")),
            "a widget groups nobody"
        );
    }

    #[test]
    fn an_order_does_not_go_over_a_line() {
        let pins = vec![
            pin("c", "app"),
            pin("w", "widget"),
            pin("a", "app"),
            pin("-", "separator"),
            pin("b", "app"),
            pin("á", "app"),
        ];
        let ids = |by: &str| -> Vec<String> {
            let all = sorted(
                pins.clone(),
                by,
                |pin| pin.name.clone(),
                |pin| usize::from(pin.id != "b"),
            );
            all.into_iter().map(|pin| pin.id).collect()
        };
        assert_eq!(ids("name"), ["a", "w", "c", "-", "á", "b"]);
        assert_eq!(ids("kind"), ["c", "a", "w", "-", "b", "á"]);
        assert_eq!(ids("used"), ["c", "w", "a", "-", "b", "á"]);
    }

    #[test]
    fn a_search_finds_what_is_there_and_what_could_be() {
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["pinned"] = serde_json::to_value(some()).unwrap();
        let mut prefs = Prefs {
            page: "apps",
            ..Default::default()
        };
        let offer = |name: &str| Offer {
            name: name.into(),
            path: format!("C:/{name}.exe"),
            key: name.into(),
            ..Default::default()
        };
        prefs.facts.shelf = Some(super::super::Shelf {
            apps: vec![offer("Zed"), offer("Zeta")],
            keys: Default::default(),
        });
        let looks = |prefs: &Prefs| {
            let sheet = drawn(prefs, &now, 900.0, "en");
            let rows = sheet
                .cells
                .iter()
                .filter(|cell| !cell.id.is_empty())
                .count();
            let offers = sheet
                .cells
                .iter()
                .filter(|cell| matches!(cell.look, Look::Offer(_)));
            (rows, offers.count())
        };
        assert_eq!(looks(&prefs), (6, 0));
        prefs.writing = "apps";
        prefs.written = "in1".into();
        assert_eq!(looks(&prefs), (2, 0), "with the group it is in");
        prefs.written = "zed".into();
        assert_eq!(looks(&prefs), (0, 1));
        prefs.writing = "search";
        prefs.written.clear();
        prefs.folded.insert("g".into());
        assert_eq!(looks(&prefs), (4, 0));
        for id in ["a", "g", "b"] {
            prefs.pin = Some(id.into());
            for lang in ["es", "de"] {
                let sheet = drawn(&prefs, &now, 720.0, lang);
                assert!(sheet
                    .cells
                    .iter()
                    .all(|cell| cell.at[0] + cell.at[2] <= 720.5));
            }
        }
    }
}
