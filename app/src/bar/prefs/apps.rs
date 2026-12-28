//! The page of the apps and folders: all that is on the dock in its order,
//! what can be added, and what each one can be told.
use super::super::cards;
use super::super::flyout::COLOURS;
use super::super::sheet::{Act, Box4, Cell, Kind, Look, Menu};
use super::super::tiles::{name_of, picture, stand, Picture};
use super::super::words::{library, Words};
use super::build::{words, Build, IN, TIP};
use super::widgets::{crumbs, head};
use super::{strip, Pref};
use crate::colour::parse;
use crate::config::PinnedApp;
use serde_json::{json, Value};

/// A thing of the dock on the board, with a name of one line, and between two.
const TILE: [f32; 2] = [96.0, 80.0];
const GAP: f32 = 6.0;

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
    /// On how many of the last days it was used.
    pub days: usize,
    /// How long it has been in front in all, in minutes.
    pub minutes: u32,
    /// How many days ago it was installed, if that was lately.
    pub new: Option<u32>,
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

pub(super) fn act(what: &'static str, about: &str) -> Act {
    Act::Pref(Pref::Do(what, about.into()))
}

fn pins(now: &Value) -> Vec<PinnedApp> {
    serde_json::from_value(now["pinned"].clone()).unwrap_or_default()
}

pub(super) fn kind(pin: &PinnedApp, words: &Words) -> String {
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
pub(super) fn face(pin: &PinnedApp, at: Box4, usual: &str) -> Cell {
    let look = match pin.kind.as_str() {
        "group" => super::super::tiles::badge(pin, usual),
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
    // The buttons are beside the name, that leaves them their room.
    let (y, whole) = (to.y, to.wide);
    to.wide -= heads(to, !all.is_empty(), y);
    to.title(
        "grid",
        to.t("overhaul.appsFolders"),
        to.t("library.pageHint"),
    );
    to.wide = whole;
    let query = if to.state.writing == "apps" {
        super::plain(&to.state.written)
    } else {
        String::new()
    };
    strip::strip(to, &all);
    if to.state.chosen.len() > 1 {
        chosen(to, &all);
    } else if let Some(pin) = all
        .iter()
        .find(|pin| Some(&pin.id) == to.state.opened.as_ref())
    {
        strip::picked(to, pin);
    } else if !all.is_empty() {
        let says = to.t("library.orderHint");
        let tall = to.tall(says, 12.0, to.wide - 8.0);
        let place = [to.x + 4.0, to.y - 4.0, to.wide - 8.0, tall + 2.0];
        to.push(Cell::new(place, words(12.0, false, true), says));
        to.y += tall + 18.0;
    }
    adds(to, &all, &query);
    if query.is_empty() && all.iter().any(|pin| pin.kind == "group") {
        groups(to);
    }
}

/// How groups are seen and how they open, for all of them.
fn groups(to: &mut Build) {
    to.section("grid", to.t("group.all"));
    let now = to.text("groupLook", "mosaic").to_string();
    let options = [
        ("mosaic", to.t("group.mosaic")),
        ("lead", to.t("group.lead")),
    ];
    let texts = (to.t("group.look"), to.t("group.lookHint"));
    to.segments("groupLook", &now, texts, &options);
    let now = to.text("groupOpens", "panel").to_string();
    let options = [("panel", to.t("group.panel")), ("list", to.t("group.list"))];
    let hint = to.t(match now.as_str() {
        "list" => "group.listHint",
        _ => "group.panelHint",
    });
    to.segments("groupOpens", &now, (to.t("group.opens"), hint), &options);
    to.end("");
}

/// Beside the name of the page: a step back, and to have it put in order.
fn heads(to: &mut Build, any: bool, y: f32) -> f32 {
    let mut end = to.x + to.wide;
    let y = y + 6.0;
    let tidy = ("sparkles", "strip.tidy", Act::Deed("tidy"));
    let undo = ("undo", "act.undo", act("strip-undo", ""));
    let room = to.wide > 560.0;
    let steps = to.state.steps > 0;
    let all = [any.then_some(tidy), steps.then_some(undo)];
    for (glyph, key, does) in all.into_iter().flatten() {
        let says = to.t(key);
        let long = if room {
            (to.measure)(says, 13.0, 600) + 48.0
        } else {
            34.0
        };
        end -= long;
        let look = if room {
            let kind = Kind::Plain;
            Look::Button { glyph, kind }
        } else {
            Look::Icon(glyph)
        };
        to.push(Cell::new([end, y, long, 32.0], look, says).does(does));
        end -= 8.0;
    }
    to.x + to.wide - end
}

/// All that can go on the dock, in one place: what is looked for, or one of
/// three lists; and beside them what has no list.
fn adds(to: &mut Build, all: &[PinnedApp], query: &str) {
    let find = super::super::pins::find;
    let aim = to.state.aims.as_ref().and_then(|id| find(all, id));
    let title = match aim {
        Some(group) => {
            let name = name_of(group, to.words);
            to.words.with("strip.addTo", "group", &name)
        }
        None => to.t("library.title").to_string(),
    };
    head(to, ("plus", &title), 0, None);
    let top = to.y - 42.0;
    let long = (to.measure)(&title, 15.0, 600) + 48.0;
    let wide = (to.wide - long).clamp(110.0, 270.0);
    let place = [to.x + to.wide - wide, top, wide, 32.0];
    to.field("apps", place, to.t("library.search"), "");
    if !query.is_empty() {
        let found: Vec<&PinnedApp> = all
            .iter()
            .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
            .filter(|pin| pin.kind != "separator" && fits(&name_of(pin, to.words), query))
            .collect();
        if !found.is_empty() {
            board(to, &found);
        }
        return offers(to, all, query, !found.is_empty());
    }
    let lists = [
        ("", "strip.forYou"),
        ("all", "add.all"),
        ("widgets", "tab.widgets"),
    ];
    let learns = to.on("usageRecommendationsEnabled", true);
    let lists = lists.into_iter().filter(|(id, _)| learns || !id.is_empty());
    let list = match to.state.list {
        "" if !learns => "all",
        list => list,
    };
    let (mut x, y) = (to.x, to.y);
    let wides: Vec<_> = lists
        .map(|(id, key)| (id, to.t(key), (to.measure)(to.t(key), 12.5, 600) + 28.0))
        .collect();
    let whole = wides.iter().map(|(_, _, wide)| wide).sum::<f32>() + 6.0;
    to.push(Cell::new([x, y, whole, 34.0], Look::Tray, ""));
    x += 3.0;
    for (id, says, wide) in wides {
        let cell = Cell::new([x, y + 3.0, wide, 28.0], Look::Segment, says);
        to.push(cell.chosen(id == list).does(act("list", id)));
        x += wide;
    }
    x += 13.0;
    for (glyph, key, does) in [
        ("folder", "strip.folder", act("browse-folder", "")),
        ("file", "strip.file", act("browse", "")),
        ("minus", "strip.line", act("also", "separator")),
        ("more", "strip.more", Act::Menu(Menu::Library("also"))),
    ] {
        let says = to.t(key);
        let long = (to.measure)(says, 13.0, 600) + 44.0;
        if x + long > to.x + to.wide {
            x = to.x;
            to.y += 40.0;
        }
        let kind = Kind::Plain;
        let look = Look::Button { glyph, kind };
        to.push(Cell::new([x, to.y + 1.0, long, 32.0], look, says).does(does));
        x += long + 6.0;
    }
    to.y += 46.0;
    if list == "widgets" {
        return super::widgets::few(to);
    }
    if list.is_empty() {
        return for_you(to, all);
    }
    offers(to, all, query, false);
}

/// Some pins, one after another and as many as fit beside each other.
fn board(to: &mut Build, pins: &[&PinnedApp]) {
    let room = to.wide - 20.0 + GAP;
    let many = (room / (TILE[0] + GAP)).floor().max(1.0);
    let wide = room / many - GAP;
    to.open();
    to.row_plain(10.0);
    for line in pins.chunks(many as usize) {
        let high = high(to, line.iter().copied(), wide);
        let [x, y, ..] = to.row_plain(high + GAP);
        for (at, pin) in line.iter().enumerate() {
            let place = [x + 10.0 + at as f32 * (wide + GAP), y, wide, high];
            tile(to, pin, place);
        }
    }
    to.row_plain(10.0 - GAP);
    to.end("");
}

/// How high a line is: as its longest name asks for.
fn high<'a>(to: &Build, line: impl Iterator<Item = &'a PinnedApp>, wide: f32) -> f32 {
    let missing = |pin: &PinnedApp| to.state.facts.missing.contains(&pin.id);
    let two =
        |pin: &PinnedApp| missing(pin) || to.tall(&name_of(pin, to.words), 12.0, wide - 8.0) > 20.0;
    let mut line = line.filter(|pin| pin.kind != "separator");
    TILE[1] + if line.any(two) { 16.0 } else { 0.0 }
}

/// A pin: a click opens it, and it is dragged to its place.
pub(super) fn tile(to: &mut Build, pin: &PinnedApp, at: Box4) {
    let [x, y, wide, _] = at;
    let name = match &pin.style {
        Some(style) if pin.kind == "widget" => {
            let own = style["device"].as_str().filter(|own| !own.is_empty());
            own.map_or_else(|| name_of(pin, to.words), str::to_string)
        }
        _ => name_of(pin, to.words),
    };
    // On the dock it is picked there; in a group, or found, it opens.
    let does = act("pin-open", &pin.id);
    let missing = to.state.facts.missing.contains(&pin.id);
    let kind = if missing {
        to.t("library.missing").to_string()
    } else {
        kind(pin, to.words)
    };
    let on = to.state.chosen.contains(&pin.id);
    let cell = Cell::new(at, Look::Line2, &*name).says(&*kind);
    let menu = Menu::Pin(pin.id.clone());
    to.push(cell.of(&*pin.id).chosen(on).does(does).menu(menu));
    let usual = to.text("groupLook", "mosaic").to_string();
    to.push(face(
        pin,
        [x + (wide - 40.0) / 2.0, y + 10.0, 40.0, 40.0],
        &usual,
    ));
    let room = wide - 8.0;
    let tall = to
        .tall(&name, 12.0, room)
        .min(if missing { 17.0 } else { 33.0 });
    let label = Look::Words {
        size: 12.0,
        bold: false,
        quiet: false,
        middle: true,
    };
    to.push(Cell::new([x + 4.0, y + 55.0, room, tall], label, name));
    if missing {
        let place = [x + 4.0, y + 73.0, room, 17.0];
        to.push(Cell::new(place, Look::Lost, kind));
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

/// A few things for this dock, each with its reason: what is used and is not on
/// it, what is new on this PC, and the folders and widgets it could have.
fn for_you(to: &mut Build, pins: &[PinnedApp]) {
    const MOST: usize = 6;
    let Some(shelf) = to.state.facts.shelf.clone() else {
        let place = [to.x + 2.0, to.y, to.wide, 40.0];
        let says = to.t("overhaul.loading");
        to.push(Cell::new(place, words(13.0, false, true), says));
        to.y += 44.0;
        return;
    };
    let all = || {
        pins.iter()
            .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
    };
    let slash = |path: &str| {
        let path = path.replace('\\', "/").to_lowercase();
        path.trim_end_matches('/').to_string()
    };
    let there: Vec<&str> = all()
        .filter(|pin| !pin.path.is_empty())
        .map(|pin| shelf.keys.get(&pin.path).unwrap_or(&pin.path).as_str())
        .collect();
    // One that is there under the same name is not missed, whatever opens it.
    let apps = all().filter(|pin| pin.kind == "app");
    let names: Vec<String> = apps.map(|pin| super::plain(&pin.name)).collect();
    let ignored: Vec<String> = super::build::at(to.now, "ignoredAppSuggestions")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| Some(slash(one.as_str()?)))
        .collect();
    let missing = |one: &&Offer| {
        !there.contains(&one.key.as_str())
            && !names.contains(&super::plain(&one.name))
            && !ignored.contains(&slash(&one.path))
    };
    let mut used: Vec<&Offer> = shelf.apps.iter().filter(missing).collect();
    used.retain(|one| one.used.is_some());
    used.sort_by_key(|one| one.used);
    used.truncate(MOST);
    let mut new: Vec<&Offer> = shelf.apps.iter().filter(missing).collect();
    new.retain(|one| one.new.is_some() && !used.iter().any(|had| had.key == one.key));
    new.sort_by_key(|one| one.new);
    new.truncate(MOST);

    small_head(to, "strip.usedTitle");
    if used.is_empty() {
        // Said so, and nothing in its place that nobody asked for.
        let says = to.t(match shelf.known {
            0 => "strip.soon",
            _ => "strip.none",
        });
        let tall = to.tall(says, 13.0, to.wide - 4.0);
        let place = [to.x + 2.0, to.y, to.wide - 4.0, tall + 2.0];
        to.push(Cell::new(place, words(13.0, false, true), says));
        to.y += tall + 20.0;
    }
    let why = |to: &Build, one: &Offer| -> String {
        if shelf.known > 0 && one.days > 0 {
            let says = to.words.with("strip.days", "n", &one.days.to_string());
            return says.replace("{all}", &shelf.known.to_string());
        }
        let (key, many) = match one.minutes {
            0..60 => ("strip.minutes", one.minutes),
            more => ("strip.hours", more / 60),
        };
        to.words.with(key, "n", &many.to_string())
    };
    let used: Vec<_> = used.into_iter().map(|one| (one, why(to, one))).collect();
    let came = |to: &Build, one: &Offer| match one.new {
        None | Some(0) => to.t("strip.cameToday").to_string(),
        Some(days) => {
            let ago = to.words.ago(i64::from(days) * 86_400_000, 0);
            to.words.with("strip.came", "ago", &ago)
        }
    };
    let new: Vec<_> = new.into_iter().map(|one| (one, came(to, one))).collect();
    for (nth, some) in [used, new].into_iter().enumerate() {
        if some.is_empty() {
            continue;
        }
        if nth == 1 {
            small_head(to, "strip.newTitle");
        }
        let homes = homes_of(to, pins, &some, &shelf.keys);
        rows(to, pins, &some, homes, true);
        to.y += 8.0;
    }

    let mine: Vec<String> = all().map(|pin| slash(&pin.path)).collect();
    let folders = shelf.folders.iter();
    let folders: Vec<_> = folders
        .filter(|(_, path)| !mine.contains(&slash(path)))
        .collect();
    if !folders.is_empty() {
        small_head(to, "strip.foldersTitle");
        let cells = folders.into_iter().map(|(key, path)| {
            let name = to.t(&format!("kf.{key}")).to_string();
            let row = json!([name, path]).to_string();
            let face = Look::Face(Picture::Of(path.clone()), stand(&name, path, "folder"));
            (name, path.clone(), face, act("folder-pin", &row))
        });
        let cells = cells.collect();
        few(to, cells);
    }
    let on: Vec<&str> = all()
        .filter(|pin| pin.kind == "widget")
        .map(cards::widget_of)
        .collect();
    let battery = to.eyes.around.readings.battery.flatten().is_some();
    let widgets: Vec<_> = WIDGETS
        .iter()
        .filter(|one| !on.contains(one) && (**one != "battery" || battery))
        .take(MOST)
        .map(|one| {
            let look = Look::Emblem(cards::glyph_of(one), cards::accent(one));
            let says = to.words.get(&format!("widget.{one}Desc")).to_string();
            let name = to.words.widget(one).to_string();
            (name, says, look, act("widget-add", one))
        })
        .collect();
    if !widgets.is_empty() {
        small_head(to, "strip.widgetsTitle");
        few(to, widgets);
    }
    let says = to.t("apps.refresh");
    let long = (to.measure)(says, 13.0, 600) + 48.0;
    let look = Look::Button {
        glyph: "refresh",
        kind: Kind::Quiet,
    };
    let place = [to.x - 6.0, to.y, long, 32.0];
    to.push(Cell::new(place, look, says).does(act("shelf-again", "")));
    to.y += 44.0;
}

/// Those that serve most people first, and by themselves.
const WIDGETS: [&str; 11] = [
    "weather",
    "calendar",
    "battery",
    "media",
    "focus",
    "notes",
    "clipboard",
    "volume",
    "clock",
    "system",
    "devices",
];

fn small_head(to: &mut Build, key: &str) {
    let says = to.t(key);
    to.places.push((says.into(), to.y));
    let place = [to.x + 2.0, to.y + 2.0, to.wide - 4.0, 20.0];
    to.push(Cell::new(place, words(13.0, true, false), says));
    to.y += 30.0;
}

/// Small ones, as many as fit beside each other: a name, what it is, how it
/// looks and what adds it.
fn few(to: &mut Build, all: Vec<(String, String, Look, Act)>) {
    let many = ((to.wide + 10.0) / 210.0).floor().clamp(1.0, 4.0);
    let wide = (to.wide - 10.0 * (many - 1.0)) / many;
    let count = all.len();
    for (at, (name, says, look, does)) in all.into_iter().enumerate() {
        let (column, line) = (at as f32 % many, (at as f32 / many).floor());
        let [x, y] = [to.x + column * (wide + 10.0), to.y + line * 54.0];
        let cell = Cell::new([x, y, wide, 46.0], Look::Offer(false), name);
        to.push(cell.says(says).does(does));
        to.push(Cell::new([x + 12.0, y + 9.0, 28.0, 28.0], look, ""));
    }
    to.y += (count as f32 / many).ceil() * 54.0 + 14.0;
}

/// Where each one would go: the group that was asked for, or the one that
/// suits it by what is learned of this dock.
fn homes_of(
    to: &Build,
    pins: &[PinnedApp],
    found: &[(&Offer, String)],
    keys: &std::collections::HashMap<String, String>,
) -> Vec<Option<String>> {
    if let Some(aim) = &to.state.aims {
        return vec![Some(aim.clone()); found.len()];
    }
    let all = found.iter();
    let all = all.map(|(one, _)| (one.name.as_str(), one.path.as_str(), one.key.as_str()));
    crate::assistant::homes(all, pins, keys)
}

/// Apps to add, each with why and where it goes; not `two`: only its name.
fn rows(
    to: &mut Build,
    pins: &[PinnedApp],
    found: &[(&Offer, String)],
    homes: Vec<Option<String>>,
    two: bool,
) {
    let least = if two { 330.0 } else { 220.0 };
    let many = ((to.wide + 10.0) / (least + 10.0)).floor().clamp(1.0, 3.0);
    let wide = (to.wide - 10.0 * (many - 1.0)) / many;
    let step = if two { 62.0 } else { 54.0 };
    for (at, ((one, says), home)) in found.iter().zip(homes).enumerate() {
        let (column, line) = (at as f32 % many, (at as f32 / many).floor());
        let place = [
            to.x + column * (wide + 10.0),
            to.y + line * step,
            wide,
            step - 8.0,
        ];
        let find = super::super::pins::find;
        let group = home.as_ref().and_then(|id| find(pins, id));
        let group = group.map(|group| name_of(group, to.words));
        let row = json!([one.name, one.path, home.unwrap_or_default()]).to_string();
        let mut cell = Cell::new(place, Look::Offer(one.open), &*one.name).says(says.as_str());
        if two {
            let goes = match &group {
                Some(group) => to.words.with("strip.toGroup", "group", group),
                None => to.t("strip.toDock").to_string(),
            };
            let goes = goes.as_str();
            let most = wide * 0.5;
            let long = ((to.measure)(goes, 12.5, 600) + 40.0).min(most);
            let chip = [wide - long - 38.0, (place[3] - 28.0) / 2.0, long, 28.0];
            cell.look = Look::Goes(chip, goes.to_string());
        }
        to.cells.push(cell.does(act("app-pin", &row)));
        if two {
            let place = [
                place[0] + wide - 34.0,
                place[1] + (place[3] - 26.0) / 2.0,
                26.0,
                26.0,
            ];
            let never = Cell::new(place, Look::Icon("x"), to.t("ideas.dismiss"));
            let never = never.says(&*one.name).does(act("offer-never", &one.path));
            to.cells.push(never);
        }
        let icon = [
            place[0] + 12.0,
            place[1] + (place[3] - 28.0) / 2.0,
            28.0,
            28.0,
        ];
        let look = Look::Face(
            Picture::Of(one.path.clone()),
            stand(&one.name, &one.path, "app"),
        );
        to.cells.push(Cell::new(icon, look, ""));
    }
    to.y += (found.len() as f32 / many).ceil() * step + 6.0;
}

/// The apps of this PC that are not there yet: those that are used most, or
/// all that a search finds.
fn offers(to: &mut Build, pins: &[PinnedApp], query: &str, any: bool) {
    if let Some(site) = site(&to.state.written).filter(|_| !query.is_empty()) {
        to.open();
        let label = (to.t("apps.web"), site.as_str());
        let add = act("site-add", &site);
        to.button(label, to.t("apps.webAdd"), Kind::Primary, add);
        if crate::favicon::favicon_host(&site).is_some() {
            to.button(
                (to.t("apps.webIcon"), to.t("apps.webGoogle")),
                to.t("apps.webAdd"),
                Kind::Plain,
                act("site-icon", &site),
            );
        }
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
    let inside = to.state.pin.is_some();
    let learns = to.on("usageRecommendationsEnabled", true);
    let whole = if inside {
        to.state.open.contains("shelf")
    } else {
        to.state.list == "all" || !learns
    };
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
    if inside {
        head(to, ("plus", to.t("library.title")), 0, None);
    }
    // Where each one would go: the group that was asked for, or the one that
    // suits it by what is learned of this dock.
    let aim = to.state.pin.as_ref().or(to.state.aims.as_ref()).cloned();
    let homes = if aim.is_some() || (whole && query.is_empty()) {
        vec![aim; found.len()]
    } else {
        let all = found.iter();
        let all = all.map(|one| (one.name.as_str(), one.path.as_str(), one.key.as_str()));
        crate::assistant::homes(all, pins, &shelf.keys)
    };
    let two = homes.iter().any(Option::is_some);
    let found: Vec<_> = found
        .into_iter()
        .map(|one| {
            let says = match (two, one.open) {
                (false, _) => "",
                (_, true) => to.t("strip.openNow"),
                _ => to.t("library.kind.app"),
            };
            (one, says.to_string())
        })
        .collect();
    rows(to, pins, &found, homes, two);
    if !inside {
        let says = to.t("apps.refresh");
        let long = (to.measure)(says, 13.0, 600) + 48.0;
        let look = Look::Button {
            glyph: "refresh",
            kind: Kind::Quiet,
        };
        let place = [to.x - 6.0, to.y, long, 32.0];
        to.push(Cell::new(place, look, says).does(act("shelf-again", "")));
        to.y += 44.0;
        return;
    }
    let mut x = to.x;
    let all_key = if whole { "library.done" } else { "add.all" };
    let all = (
        if whole { "chevron-up" } else { "grid" },
        all_key,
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
    let usual = to.text("groupLook", "mosaic").to_string();
    to.push(face(pin, [x + IN, y + 16.0, 52.0, 52.0], &usual));
    let title = [x + 84.0, y + 20.0, wide - 148.0, 22.0];
    to.push(Cell::new(title, words(16.0, true, false), &*name));
    let about = kind(pin, to.words);
    let under = [x + 84.0, y + 43.0, wide - 148.0, 18.0];
    to.push(Cell::new(under, words(12.5, false, true), about));
    let more = [x + wide - TIP - 32.0, y + 26.0, 32.0, 32.0];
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
        head(
            to,
            ("folder", to.t("apps.inDock")),
            pin.children.len(),
            None,
        );
        if pin.children.is_empty() {
            let says = to.t("library.groupEmpty");
            let tall = to.tall(says, 13.0, to.wide);
            let place = [to.x, to.y, to.wide, tall + 4.0];
            to.push(Cell::new(place, words(13.0, false, true), says));
            to.y += tall + 22.0;
        } else {
            let all: Vec<&PinnedApp> = pin.children.iter().collect();
            board(to, &all);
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

/// What it is over, or between which two; and where to show it. `tiles` are the
/// ones of the board with where each is.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn goes(
    pins: &[PinnedApp],
    tiles: &[(String, Box4)],
    carried: &str,
    [x, y]: [f32; 2],
) -> Option<(Goes, Box4)> {
    let find = super::super::pins::find;
    let kind = |id: &str| find(pins, id).map_or("", |pin| pin.kind.as_str());
    let group_of = |id: &str| {
        let holds = |pin: &&PinnedApp| pin.children.iter().any(|child| child.id == id);
        pins.iter().find(holds).map(|pin| pin.id.clone())
    };
    let joins = matches!(kind(carried), "app" | "folder" | "action" | "widget");
    let far = |[_, top, _, tall]: Box4| (top - y).max(y - top - tall).max(0.0);
    // In an open group, whatever is nearest at that height; a group, or a
    // line, does not go into another.
    let near = tiles
        .iter()
        .filter(|(id, _)| joins || group_of(id).is_none())
        .min_by(|(_, a), (_, b)| far(*a).total_cmp(&far(*b)))?;
    let inside = group_of(&near.0);
    let top = near.1[1];
    let line: Vec<&(String, Box4)> = tiles
        .iter()
        .filter(|(id, at)| (at[1] - top).abs() < 1.0 && group_of(id) == inside)
        .collect();
    let at = line
        .iter()
        .position(|(_, [left, _, wide, _])| x < left + wide + GAP / 2.0);
    let (id, [left, top, wide, tall]) = line.get(at.unwrap_or(line.len() - 1))?;
    let part = (x - left) / wide;
    let meets = match kind(id) {
        "group" => joins,
        "app" | "folder" | "action" => joins && inside.is_none() && kind(carried) != "widget",
        _ => false,
    };
    let over = far([*left, *top, *wide, *tall]) == 0.0;
    if id != carried && meets && over && (0.27..0.73).contains(&part) {
        return Some((Goes::With(id.clone()), [*left, *top, *wide, *tall]));
    }
    let row = match &inside {
        Some(group) => find(pins, group)?.children.as_slice(),
        None => pins,
    };
    let after = part >= 0.5;
    let here = row.iter().position(|pin| pin.id == *id)?;
    let next = if after {
        row.get(here + 1).map(|pin| pin.id.clone())
    } else {
        Some(id.clone())
    };
    let side = if after { left + wide + 1.5 } else { left - 4.5 };
    let mark = [side, top + 8.0, 3.0, tall - 16.0];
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
    /// Two lines of three, and the two of the group open under the first.
    fn tiles() -> Vec<(String, Box4)> {
        [
            ("a", 0.0, 0.0),
            ("g", 100.0, 0.0),
            ("in1", 10.0, 150.0),
            ("in2", 110.0, 150.0),
            ("b", 0.0, 300.0),
            ("w", 100.0, 300.0),
        ]
        .map(|(id, x, y)| (id.to_string(), [x, y, 96.0, 96.0]))
        .to_vec()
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
    fn a_pin_goes_with_another_beside_it_or_inside_its_group() {
        let to = |carried: &str, at: [f32; 2]| goes(&some(), &tiles(), carried, at).unwrap();
        let before = |group: Option<&str>, id: Option<&str>| {
            Goes::Before(group.map(str::to_string), id.map(str::to_string))
        };
        assert_eq!(to("b", [48.0, 40.0]).0, Goes::With("a".into()));
        assert_eq!(to("b", [5.0, 40.0]).0, before(None, Some("a")));
        assert_eq!(to("b", [92.0, 40.0]).0, before(None, Some("g")));
        assert_eq!(to("b", [148.0, 40.0]).0, Goes::With("g".into()));
        assert_eq!(to("b", [300.0, 40.0]).0, before(None, Some("b")), "its end");
        assert_eq!(to("b", [12.0, 200.0]).0, before(Some("g"), Some("in1")));
        assert_eq!(to("b", [112.0, 200.0]).0, before(Some("g"), Some("in2")));
        assert_eq!(to("b", [600.0, 200.0]).0, before(Some("g"), None), "last");
        assert_eq!(to("a", [900.0, 900.0]).0, before(None, None), "after all");
        let out = to("in1", [5.0, 340.0]).0;
        assert_eq!(out, before(None, Some("b")), "out of its group");
        let group = to("g", [60.0, 180.0]).0;
        assert!(matches!(group, Goes::Before(None, _)), "a group stays out");
        let widget = to("w", [48.0, 40.0]).0;
        assert!(matches!(widget, Goes::Before(None, _)), "it groups nobody");
        let ([x, _, wide, _], whole) = (to("b", [5.0, 40.0]).1, to("b", [48.0, 40.0]).1);
        assert!(x < 0.0 && wide < 5.0 && whole[2] == 96.0, "seen in between");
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
    fn for_you_has_reasons_and_nothing_that_is_there() {
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["pinned"] = json!([
            { "id": "a", "kind": "app", "name": "Mail", "path": "C:/mail.exe" },
            { "id": "f", "kind": "folder", "name": "D", "path": "C:\\Me\\Downloads\\" },
            { "id": "w", "kind": "widget", "widget": "weather" },
        ]);
        let offer = |name: &str, used, minutes, new| Offer {
            name: name.into(),
            path: format!("C:/{name}.exe"),
            key: format!("C:/{name}.exe"),
            used,
            minutes,
            new,
            ..Default::default()
        };
        let mut prefs = Prefs {
            page: "apps",
            ..Default::default()
        };
        let shelf = |apps| super::super::Shelf {
            apps,
            folders: ["Downloads", "Music"]
                .map(|name| (name.to_lowercase(), format!("C:/Me/{name}")))
                .into(),
            ..Default::default()
        };
        let mut draw = |apps| -> Vec<(String, String)> {
            prefs.facts.shelf = Some(shelf(apps));
            let sheet = drawn(&prefs, &now, 1000.0, "en");
            let cells = sheet.cells.into_iter();
            let offers = cells.filter(|cell| matches!(cell.look, Look::Offer(_) | Look::Goes(..)));
            offers.map(|cell| (cell.name, cell.detail)).collect()
        };
        let apps = vec![
            offer("Mail", Some(0), 900, None),
            offer("Editor", Some(1), 130, None),
            offer("Game", None, 0, Some(3)),
            offer("Once", None, 0, None),
        ];
        let all = draw(apps);
        let said = |name: &str| {
            all.iter()
                .find(|(one, _)| one == name)
                .map(|one| one.1.as_str())
        };
        assert_eq!(said("Editor"), Some("In use for 2 h"));
        assert_eq!(said("Game"), Some("Installed 3 days ago"));
        assert!(said("Once").is_none(), "there is no reason for it");
        assert!(said("Mail").is_none(), "it is on the dock");
        assert!(said("Music").is_some() && said("Downloads").is_none());
        assert!(said("Calendar").is_some() && said("Weather").is_none());
        // With nothing to say of apps, there is still what could be of use.
        assert!(draw(Vec::new()).iter().any(|(name, _)| name == "Calendar"));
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
            known: 0,
            apps: vec![offer("Zed"), offer("Zeta")],
            keys: Default::default(),
            ..Default::default()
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
                .filter(|cell| matches!(cell.look, Look::Offer(_) | Look::Goes(..)));
            (rows, offers.count())
        };
        // With no list picked there are widgets it could have, and no app.
        assert_eq!(looks(&prefs), (4, 6), "a group is one thing");
        prefs.opened = Some("g".into());
        assert_eq!(looks(&prefs), (6, 6), "until it is picked");
        prefs.list = "all";
        assert_eq!(looks(&prefs), (6, 2), "all that could be");
        prefs.writing = "apps";
        prefs.written = "in1".into();
        assert_eq!(looks(&prefs), (7, 0), "inside a group too");
        prefs.written = "zed".into();
        assert_eq!(looks(&prefs), (6, 1));
        prefs.writing = "search";
        prefs.written.clear();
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
