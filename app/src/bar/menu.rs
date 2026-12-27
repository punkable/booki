//! What each menu offers. An app's windows come first, then what can be done
//! with it, then how it sits on the dock, and leaving it last.
use super::cards::Style;
use super::clips::{Clip, Mind};
use super::fresh::New;
use super::pins::{find, group_of};
use super::prefs::Pref;
use super::sheet::{Act, Cell, Files, Kind, Look, Menu, Sheet};
use super::skin::{skin, World, STYLES};
use super::tiles::{app_card, name_of, Open, Window};
use super::words::Words;
use crate::config::{Config, PinnedApp};
use serde_json::{json, Value};

const PAD: f32 = 6.0;
/// A row and the air under it.
const ROW: f32 = 34.0;
const LEAST: f32 = 220.0;
const MOST: f32 = 340.0;

/// What the menus are made from.
pub(crate) struct Around<'a> {
    pub cfg: &'a Config,
    pub world: &'a World,
    pub open: &'a Open,
    pub words: &'a Words,
    /// Blip is on this PC, and where Hex is.
    pub blip: bool,
    pub hex: Option<&'a str>,
    /// Lists that take a moment to read. None: they are on their way.
    pub recents: Option<&'a [(String, String, bool)]>,
    pub profiles: Option<&'a [crate::profiles::Small]>,
    /// The update of the app this is of: its id, its name and the version.
    pub newer: Option<(&'a str, &'a str, &'a str)>,
    /// Widgets that hid themselves as there is nothing to show.
    pub away: &'a [String],
    /// How the group or the folder that is open is seen: its view, and the
    /// order of a folder.
    pub seen: Option<(&'a str, Option<&'a str>)>,
    /// The group that is open: its menu is asked for inside it.
    pub inside: Option<&'a str>,
    /// Files were copied, here or anywhere, and can be pasted.
    pub pastes: bool,
    /// OpenCode can be asked about what was copied, or could be with a key.
    /// None: it is not known yet, or not wanted there.
    pub minds: Option<bool>,
    pub guess: Option<(&'a str, &'a str, &'a str, String)>,
    /// What plays, when it is this app that does: its title, and whether it
    /// is not paused.
    pub plays: Option<(&'a str, bool)>,
    /// How this app sounds by itself: its session, how loud and if it is mute.
    pub sound: Option<(&'a str, u32, bool)>,
    /// How wide a text of this size and weight is.
    pub measure: &'a dyn Fn(&str, f32, i32) -> f32,
}

enum Item {
    Head(String, String),
    Row(&'static str, String, Act, Kind),
    Next(&'static str, String, Menu),
    Back(Menu),
    Label(String),
    Samples,
    Line,
    /// A profile, by its name, when it is put on and what its dock begins with.
    Dock(crate::profiles::Small),
    /// How loud an app is by itself: whose it is, how much and whether at all.
    Level(String, u32, bool),
}

fn row(glyph: &'static str, text: impl Into<String>, act: Act) -> Item {
    Item::Row(glyph, text.into(), act, Kind::Plain)
}

fn title(window: &Window, pin: &PinnedApp, words: &Words) -> String {
    if window.title.is_empty() {
        name_of(pin, words)
    } else {
        window.title.clone()
    }
}

/// The apps and folders of a group, which can be opened together.
fn together(group: &PinnedApp) -> usize {
    let opens = |pin: &&PinnedApp| matches!(pin.kind.as_str(), "app" | "folder");
    group
        .children
        .iter()
        .filter(opens)
        .filter(|pin| !pin.path.is_empty())
        .count()
}

fn is_link(pin: &PinnedApp) -> bool {
    pin.path.to_lowercase().ends_with(".lnk")
}

/// The recent files that are at hand in the menu itself.
const NEAR: usize = 4;

fn opens(pin: &PinnedApp, (name, path, by_app): &(String, String, bool)) -> Item {
    let does = if *by_app {
        Act::Launch(pin.path.clone(), vec![path.clone()])
    } else {
        Act::Launch(path.clone(), Vec::new())
    };
    row("file", name, does)
}

/// An app: what is done with it first, whatever it is; what is done to it on
/// the dock is a step away.
fn of_app(pin: &PinnedApp, on: &Around) -> Vec<Item> {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let id = || pin.id.clone();
    let parent = group_of(&on.cfg.pinned, &pin.id);
    let windows = on.open.of(pin);
    let says = match parent {
        Some(group) => words.with("m.inside", "group", &name_of(group, words)),
        None if windows.is_empty() => text("m.app"),
        None => text("m.openNow"),
    };
    let mut all = vec![Item::Head(name_of(pin, words), says)];
    match windows.len() {
        0 => all.push(row("app", text("m.open"), Act::NewWindow(id()))),
        1..=3 => {
            for one in &windows {
                all.push(row("app", title(one, pin, words), Act::Focus(one.hwnd)));
            }
        }
        many => {
            let says = words.with("m.windows", "n", &many.to_string());
            all.push(Item::Next("app", says, Menu::Windows(id())));
        }
    }
    if let Some((song, playing)) = on.plays {
        all.push(Item::Line);
        let (glyph, key) = match playing {
            true => ("media:pause", "m.hold"),
            false => ("media:play", "m.goOn"),
        };
        let song: String = song.chars().take(40).collect();
        all.push(row(
            glyph,
            words.with(key, "name", &song),
            Act::Song("toggle"),
        ));
        all.push(row("media:next", text("m.nextSong"), Act::Song("next")));
    }
    if let Some((session, percent, muted)) = on.sound {
        if on.plays.is_none() {
            all.push(Item::Line);
        }
        all.push(Item::Level(session.into(), percent, muted));
    }
    let recents = on.recents.unwrap_or_default();
    if !recents.is_empty() {
        all.push(Item::Line);
        all.extend(recents.iter().take(NEAR).map(|file| opens(pin, file)));
    }
    if on.recents.is_none() || recents.len() > NEAR {
        all.push(Item::Next(
            "external",
            text("m.recent"),
            Menu::Recents(id()),
        ));
    }
    all.push(Item::Line);
    if !windows.is_empty() {
        all.push(row("plus", text("m.newWindow"), Act::NewWindow(id())));
    }
    if let Some((id, _, new)) = on.newer {
        let says = words.with("m.update", "v", new);
        all.push(row("download", says, Act::New(New::One(id.into()))));
    }
    if !windows.is_empty() {
        let key = if windows.len() == 1 {
            "m.closeWindow"
        } else {
            "m.closeAll"
        };
        let close = Act::CloseWindows(windows.iter().map(|one| one.hwnd).collect());
        all.push(row("x", text(key), close));
    }
    all.push(Item::Next("grid", text("m.moreOf"), Menu::More(id())));
    all
}

/// What is done to an app on the dock.
fn more_of(pin: &PinnedApp, on: &Around) -> Vec<Item> {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let id = || pin.id.clone();
    let parent = group_of(&on.cfg.pinned, &pin.id);
    let mut all = vec![
        Item::Back(Menu::Pin(id())),
        Item::Head(name_of(pin, words), String::new()),
    ];
    if !pin.path.is_empty() {
        all.push(row("shield", text("m.runAsAdmin"), Act::Admin(id())));
        let place = Act::Location(pin.path.clone());
        all.push(row("folder", text("m.showInExplorer"), place));
    }
    all.push(Item::Next(
        "pencil",
        text("refine.customize"),
        Menu::Customize(id()),
    ));
    if parent.is_none() {
        all.push(Item::Next(
            "grid",
            text("refine.organize"),
            Menu::Organize(id()),
        ));
    }
    all.push(Item::Line);
    leaves(pin, on, &mut all);
    all
}

/// How it goes from where it is, and what is a step further.
fn leaves(pin: &PinnedApp, on: &Around, all: &mut Vec<Item>) {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let id = || pin.id.clone();
    let parent = group_of(&on.cfg.pinned, &pin.id);
    let inside = on.inside == Some(&*pin.id);
    if let Some(group) = parent {
        let first = group.children.first();
        if first.is_some_and(|first| first.id != pin.id) {
            all.push(row("chevron-left", text("m.first"), Act::First(id())));
        }
        all.push(row("take-out", text("group.takeOut"), Act::TakeOut(id())));
    }
    let says = match (parent, pin.kind.as_str()) {
        (Some(_), _) => "m.removeMember",
        (_, "group") => "m.removeGroup",
        _ => "m.remove",
    };
    all.push(Item::Row(
        "trash",
        text(says),
        Act::Remove(id()),
        Kind::Danger,
    ));
    if let Some(group) = parent {
        // From one of its apps, what is of the group is a step away.
        all.push(Item::Line);
        let says = words.with("m.ofGroup", "name", &name_of(group, words));
        all.push(Item::Next("grid", says, Menu::Pin(group.id.clone())));
    }
    if parent.is_none() && !inside {
        all.push(Item::Line);
        all.push(Item::Next("settings", text("m.dockMenu"), Menu::Dock));
    }
}

fn of_pin(pin: &PinnedApp, on: &Around) -> Vec<Item> {
    if pin.kind == "app" {
        return of_app(pin, on);
    }
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let id = || pin.id.clone();
    let parent = group_of(&on.cfg.pinned, &pin.id);
    let kind = pin.kind.as_str();
    let dictates = pin.action.as_deref() == Some("dictate");
    let says = match kind {
        _ if parent.is_some() => {
            let group = parent
                .map(|group| name_of(group, words))
                .unwrap_or_default();
            words.with("m.inside", "group", &group)
        }
        "separator" => String::new(),
        "action" if dictates => "Hex".into(),
        "action" => text("m.settings"),
        "widget" => text("m.widgets"),
        "folder" => text("m.folder"),
        "group" => text("m.group"),
        "trash" => text("trash.name"),
        _ => String::new(),
    };
    let head = if kind == "separator" {
        text("m.separator")
    } else {
        name_of(pin, words)
    };
    let mut all = vec![Item::Head(head, says)];
    let windows = match kind {
        "group" => on.open.of(pin),
        _ => Vec::new(),
    };
    match windows.as_slice() {
        [] => {}
        [one] => {
            all.push(row("app", title(one, pin, words), Act::Focus(one.hwnd)));
            all.push(Item::Line);
        }
        more => {
            let says = words.with("m.windows", "n", &more.len().to_string());
            all.push(Item::Next("app", says, Menu::Windows(id())));
            all.push(Item::Line);
        }
    }
    match kind {
        "action" if dictates => {
            all.push(row("mic", text("hex.dictate"), Act::Dictate));
            if let Some(path) = on.hex {
                let opens = Act::Launch(path.into(), Vec::new());
                all.push(row("external", text("hex.open"), opens));
            }
        }
        "action" => all.push(row("settings", text("m.open"), Act::Settings(None))),
        // It is open: nobody asks it to open.
        "group" if on.inside == Some(&*pin.id) => {}
        "folder" | "group" | "widget" => {
            let glyph = if kind == "widget" { "app" } else { "folder" };
            all.push(row(glyph, text("m.open"), Act::Open(id())));
        }
        "trash" => {
            let bin = Act::Launch("shell:RecycleBinFolder".into(), Vec::new());
            all.push(row("trash", text("m.open"), bin));
            let empty = text("trash.empty");
            all.push(Item::Row("trash", empty, Act::AskEmptyBin, Kind::Danger));
        }
        _ => {}
    }
    if kind == "group" {
        if together(pin) > 1 {
            all.push(row("external", text("group.openAll"), Act::OpenAll(id())));
            let on = Style::of(pin).on("openAll");
            let next = if on { Value::Null } else { json!(true) };
            let glyph = if on { "check" } else { "launch" };
            let act = Act::Style(id(), "openAll", next);
            all.push(row(glyph, text("group.openAllClick"), act));
        }
        all.push(Item::Line);
        let app = Act::AddTo(id(), false);
        all.push(row("plus", text("m.addApp"), app));
        let folder = Act::AddTo(id(), true);
        all.push(row("folder-plus", text("m.addFolder"), folder));
        all.push(Item::Line);
        let look = Act::Customize(id());
        all.push(row("pencil", text("m.editGroup"), look));
        if on.inside == Some(&*pin.id) {
            // A list is only a list.
            if on.cfg.group_opens != "list" {
                all.push(Item::Next("grid", text("refine.groupView"), Menu::Views));
            }
            all.push(row("search", text("refine.searchGroup"), Act::Search));
        }
        all.push(row("ungroup", text("group.ungroup"), Act::Ungroup(id())));
    }
    if kind == "widget" {
        if matches!(pin.widget.as_deref(), Some("media" | "volume")) {
            let more = Act::Panel(Some(pin.id.clone()));
            all.push(row("sliders", text("m.details"), more));
        }
        let page = Act::Settings(Some(format!("widget:{}", pin.id)));
        all.push(row("settings", text("m.settings"), page));
    }
    if kind == "folder" && parent.is_none() {
        let opens = Act::Launch(pin.path.clone(), Vec::new());
        all.push(row("external", text("stack.openExplorer"), opens));
        if on.pastes {
            let into = Act::Files(Files::Paste(pin.path.clone()));
            all.push(row("clipboard", text("m.pasteIn"), into));
        }
    }
    if kind == "folder" && on.blip {
        let sends = Act::Blip(vec![pin.path.clone()], None);
        all.push(row("send", text("blip.send"), sends));
    }
    if kind == "folder" && parent.is_some() && !pin.path.is_empty() {
        let place = Act::Location(pin.path.clone());
        all.push(row("folder", text("m.showInExplorer"), place));
    }
    if let [one] = windows.as_slice() {
        let close = Act::CloseWindows(vec![one.hwnd]);
        all.push(row("x", text("m.closeWindow"), close));
    }
    if kind == "folder" {
        let says = text("refine.customize");
        all.push(Item::Next("pencil", says, Menu::Customize(id())));
    }
    if parent.is_some() && kind == "widget" {
        all.push(Item::Line);
        let now = hub_size(pin);
        for size in ["small", "medium", "wide"] {
            let glyph = if size == now { "check" } else { "grid" };
            let act = Act::Style(id(), "hubSize", json!(size));
            all.push(row(glyph, text(&format!("hub.size.{size}")), act));
        }
    }
    // Inside a group nothing is said of the dock.
    let inside = on.inside == Some(&*pin.id);
    if parent.is_none() && kind != "separator" && !inside {
        let says = text("refine.organize");
        all.push(Item::Next("grid", says, Menu::Organize(id())));
    }
    all.push(Item::Line);
    leaves(pin, on, &mut all);
    all
}

/// How much room a widget takes inside a group.
pub(crate) fn hub_size(pin: &PinnedApp) -> &str {
    match Style::of(pin).text("hubSize") {
        size @ ("small" | "medium" | "wide") => size,
        _ => match super::cards::widget_of(pin) {
            "system" | "media" | "clipboard" | "notes" => "wide",
            "battery" | "volume" | "updates" | "collector" | "devices" | "ai" => "small",
            _ => "medium",
        },
    }
}

/// When a profile is put on by itself; and of the one that is on, whether it
/// was that or someone.
pub(crate) fn why_on(
    rules: &crate::config::ProfileRules,
    name: &str,
    used: bool,
    words: &Words,
) -> String {
    use crate::auto_profile::{when, why};
    let rule = when(rules, name).map(|why| why.told(rules, words));
    match why(name).filter(|_| used) {
        Some(why) => words.with("prof.byItself", "why", &lower(&why.told(rules, words))),
        None if used => rule.unwrap_or_else(|| words.get("prof.byHand").into()),
        None => rule.unwrap_or_default(),
    }
}

/// To go on inside a sentence.
fn lower(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_lowercase);
    first.chain(letters).collect()
}

/// The menu that led to what is done to a pin.
fn before(pin: &PinnedApp) -> Menu {
    match pin.kind.as_str() {
        "app" => Menu::More(pin.id.clone()),
        _ => Menu::Pin(pin.id.clone()),
    }
}

fn items(which: &Menu, on: &Around) -> Option<Vec<Item>> {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let pin = |id: &str| find(&on.cfg.pinned, id);
    let mut all = Vec::new();
    match which {
        Menu::Pin(id) => return Some(of_pin(pin(id)?, on)),
        Menu::More(id) => return Some(more_of(pin(id)?, on)),
        Menu::Windows(id) => {
            let pin = pin(id)?;
            let windows = on.open.of(pin);
            let count = windows.len().to_string();
            all.push(Item::Back(Menu::Pin(id.clone())));
            all.push(Item::Head(
                words.with("m.windows", "n", &count),
                String::new(),
            ));
            for one in windows.iter().take(20) {
                all.push(row("app", title(one, pin, words), Act::Focus(one.hwnd)));
            }
            all.push(Item::Line);
            all.push(row("plus", text("m.newWindow"), Act::NewWindow(id.clone())));
            let close = Act::CloseWindows(windows.iter().map(|one| one.hwnd).collect());
            all.push(row("x", text("m.closeAll"), close));
        }
        Menu::Recents(id) => {
            let pin = pin(id)?;
            all.push(Item::Back(Menu::Pin(id.clone())));
            all.push(Item::Head(text("m.recent"), String::new()));
            match on.recents {
                None => all.push(Item::Label(text("overhaul.loading"))),
                Some([]) => all.push(Item::Label(text("refine.noRecent"))),
                Some(recents) => {
                    all.extend(recents.iter().map(|file| opens(pin, file)));
                }
            }
        }
        Menu::Customize(id) => {
            let pin = pin(id)?;
            all.push(Item::Back(before(pin)));
            all.push(Item::Head(name_of(pin, words), String::new()));
            let rename = format!("{}…", text("apps.rename"));
            all.push(row("pencil", rename, Act::Rename(id.clone())));
            let icon = Act::ChangeIcon(id.clone());
            all.push(row("image", text("m.changeIcon"), icon));
            if group_of(&on.cfg.pinned, id).is_none() && app_card(pin).is_some() {
                let wide = Style::of(pin).text("appWidget") == "wide";
                let (glyph, says, next) = if wide {
                    ("app", "aw.showIcon", Value::Null)
                } else {
                    ("grid", "aw.showWide", json!("wide"))
                };
                let act = Act::Style(id.clone(), "appWidget", next);
                all.push(row(glyph, text(says), act));
            }
            if pin.icon.is_some() {
                let clear = Act::ClearIcon(id.clone());
                all.push(row("undo", text("m.removeIcon"), clear));
            }
        }
        Menu::Organize(id) => {
            let pin = pin(id)?;
            all.push(Item::Back(before(pin)));
            all.push(Item::Head(text("refine.organize"), String::new()));
            let line = Act::Separator(id.clone());
            all.push(row("minus", text("m.addSep"), line));
            if pin.kind == "app" && is_link(pin) {
                let store = Act::Shortcut(id.clone(), false);
                all.push(row("folder", text("shortcut.store"), store));
                let desktop = Act::Shortcut(id.clone(), true);
                all.push(row("external", text("shortcut.desktop"), desktop));
            }
        }
        Menu::Dock => {
            let add = Act::Settings(Some("apps:add".into()));
            all.push(Item::Head("Booki".into(), text("m.dockMenu")));
            all.push(row("plus", text("add.open"), add));
            all.push(row("search", text("launcher.menu"), Act::Search));
            all.push(row("grid", text("refine.hub"), Act::Widgets));
            all.push(row("volume", text("refine.audio"), Act::Panel(None)));
            all.push(Item::Line);
            let organize = text("refine.organize");
            all.push(Item::Next("pencil", organize, Menu::DockOrganize));
            all.push(Item::Next("sliders", text("m.style"), Menu::DockStyle));
            all.push(Item::Next("sparkles", text("prof.title"), Menu::Profiles));
            all.push(Item::Line);
            let home = Act::Settings(Some("home".into()));
            all.push(row("settings", text("m.settings"), home));
        }
        Menu::DockOrganize => {
            let page = |tab: &str| Act::Settings(Some(tab.into()));
            all.push(Item::Back(Menu::Dock));
            all.push(Item::Head(text("refine.organize"), String::new()));
            let tidy = Act::Deed("tidy");
            all.push(row("sparkles", text("assist.ideaTidy"), tidy));
            all.push(row("check", text("assist.ideaFix"), Act::Deed("fix")));
            all.push(row("agent-working", text("assist.menu"), page("assistant")));
            all.push(row("grid", text("workspace.library"), page("apps")));
            for id in on.away {
                if let Some(pin) = pin(id) {
                    let show = Act::Style(id.clone(), "hideWhenUnavailable", json!(false));
                    all.push(row("eye", name_of(pin, words), show));
                }
            }
        }
        Menu::Library(which) => {
            let act = |what, about: &str| Act::Pref(Pref::Do(what, about.into()));
            if *which == "sort" {
                all.push(row("list", text("library.sortName"), act("sort", "name")));
                if on.cfg.usage_recommendations_enabled {
                    all.push(row("clock", text("library.sortUsed"), act("sort", "used")));
                }
                all.push(row("grid", text("library.sortKind"), act("sort", "kind")));
            } else {
                let has = |kind: &str| {
                    let pins = on.cfg.pinned.iter();
                    let mut all = pins.flat_map(|pin| std::iter::once(pin).chain(&pin.children));
                    all.any(|pin| pin.kind == kind)
                };
                all.push(row("app", text("add.browse"), act("browse", "")));
                all.push(row(
                    "folder",
                    text("apps.addFolder"),
                    act("browse-folder", ""),
                ));
                all.push(Item::Line);
                all.push(row(
                    "folder-plus",
                    text("library.newGroup"),
                    act("also", "group"),
                ));
                all.push(row("minus", text("m.separator"), act("also", "separator")));
                if !has("action") {
                    all.push(row(
                        "settings",
                        text("next.addSettings"),
                        act("also", "action"),
                    ));
                }
                if !has("trash") {
                    all.push(row("trash", text("apps.addTrash"), act("also", "trash")));
                }
            }
        }
        Menu::Profile(name) => {
            all.push(Item::Head(name.clone(), String::new()));
            let act = |what| Act::Pref(Pref::Do(what, name.clone()));
            all.push(row(
                "pencil",
                text("integral.renameProfile"),
                act("profile-name"),
            ));
            all.push(row(
                "copy",
                text("integral.duplicateProfile"),
                act("profile-copy"),
            ));
            all.push(Item::Line);
            all.push(row("trash", text("apps.remove"), act("profile-gone")));
        }
        Menu::Choices(choice) => {
            for (value, says) in &choice.all {
                let glyph = if *value == choice.now { "check" } else { "" };
                let act = Act::Pref(Pref::Set(choice.path, value.clone()));
                all.push(row(glyph, says, act));
            }
        }
        Menu::DockStyle => {
            all.push(Item::Back(Menu::Dock));
            all.push(Item::Head(text("m.style"), String::new()));
            all.push(Item::Samples);
        }
        Menu::Profiles => {
            all.push(Item::Back(Menu::Dock));
            all.push(Item::Head(text("prof.title"), String::new()));
            match on.profiles {
                None => all.push(Item::Label(text("overhaul.loading"))),
                Some([]) => all.push(Item::Label(text("design.profileEmpty"))),
                Some(docks) => all.extend(docks.iter().cloned().map(Item::Dock)),
            }
            all.push(Item::Line);
            let page = Act::Settings(Some("system".into()));
            all.push(row("settings", text("m.settings"), page));
        }
        Menu::Guess => {
            let (name, path, program, why) = on.guess.as_ref()?;
            all.push(Item::Head(name.to_string(), why.clone()));
            let opens = Act::Launch(path.to_string(), Vec::new());
            all.push(row("external", text("m.open"), opens));
            let pins = Act::PinGuess(name.to_string(), path.to_string());
            all.push(row("pin", text("suggest.pin"), pins));
            all.push(Item::Line);
            let never = Act::NeverGuess(program.to_string());
            all.push(row("eye-off", text("suggest.never"), never));
            let page = Act::Settings(Some("learning".into()));
            all.push(row("settings", text("suggest.settings"), page));
        }
        Menu::File(path, name, folder) => {
            let says = if *folder { "m.folder" } else { "m.file" };
            all.push(Item::Head(name.clone(), text(says)));
            let opens = if *folder {
                Act::Enter(path.clone(), name.clone())
            } else {
                Act::Launch(path.clone(), Vec::new())
            };
            all.push(row("external", text("m.open"), opens));
            if !folder {
                let with = Act::OpenWith(path.clone());
                all.push(row("app", text("stack.openWith"), with));
            }
            all.push(Item::Line);
            let does = |act: Files| Act::Files(act);
            let one = || vec![path.clone()];
            all.push(row("copy", text("m.copyFile"), does(Files::Copy(one()))));
            if *folder && on.pastes {
                let into = does(Files::Paste(path.clone()));
                all.push(row("clipboard", text("m.pasteIn"), into));
            }
            let table = does(Files::ToTable(one()));
            all.push(row("lib:monitor", text("m.toTable"), table));
            all.push(row(
                "pin",
                text("suggest.pin"),
                does(Files::Pin(path.clone())),
            ));
            all.push(Item::Line);
            all.push(row("list", text("stack.copyPath"), Act::Copy(path.clone())));
            let place = Act::Location(path.clone());
            all.push(row("folder", text("stack.showInExplorer"), place));
            if on.blip {
                let sends = Act::Blip(vec![path.clone()], None);
                all.push(row("send", text("blip.send"), sends));
            }
            all.push(Item::Line);
            all.push(row(
                "pencil",
                text("m.callFile"),
                does(Files::Call(path.clone())),
            ));
            let gone = does(Files::Bin(path.clone(), name.clone()));
            all.push(Item::Row("trash", text("m.binFile"), gone, Kind::Danger));
        }
        Menu::Place(path) => {
            if on.pastes {
                let paste = Act::Files(Files::Paste(path.clone()));
                all.push(row("clipboard", text("m.paste"), paste));
            }
            let new = Act::Files(Files::NewFolder(path.clone()));
            all.push(row("folder-plus", text("m.newFolder"), new));
            all.push(Item::Line);
            all.push(Item::Next("sliders", text("folder.look"), Menu::Views));
            let opens = Act::Launch(path.clone(), Vec::new());
            all.push(row("external", text("stack.openExplorer"), opens));
        }
        Menu::Views => {
            let (view, order) = on.seen?;
            let choice = |key: String, now: bool, glyph: &'static str, act: Act| {
                row(if now { "check" } else { glyph }, text(&key), act)
            };
            if let Some(order) = order {
                for one in super::flyout::ORDERS {
                    let key = match one {
                        "modified" => "integral.sortModified",
                        "name" => "integral.sortName",
                        _ => "integral.sortNameDescending",
                    };
                    all.push(choice(key.into(), one == order, "list", Act::Order(one)));
                }
                all.push(Item::Line);
                for one in super::flyout::FOLDER_VIEWS {
                    let glyph = if one == "gallery" { "image" } else { "grid" };
                    all.push(choice(
                        format!("folder.{one}"),
                        one == view,
                        glyph,
                        Act::View(one),
                    ));
                }
            } else {
                for one in super::flyout::GROUP_VIEWS {
                    all.push(choice(
                        format!("refine.{one}"),
                        one == view,
                        "grid",
                        Act::View(one),
                    ));
                }
            }
        }
        Menu::Add(id) => {
            let app = Act::AddTo(id.clone(), false);
            all.push(row("app", text("m.app"), app));
            let folder = Act::AddTo(id.clone(), true);
            all.push(row("folder", text("m.folder"), folder));
        }
        Menu::Clip(one) => {
            let does = |act: Clip| Act::Clip(act);
            all.push(row("copy", text("clip.save"), does(Clip::Copy(one.id))));
            let (glyph, says) = if one.kept {
                ("pin-off", "clip.unfavorite")
            } else {
                ("pin", "clip.favorite")
            };
            all.push(row(glyph, text(says), does(Clip::Keep(one.id, !one.kept))));
            let (glyph, says) = if one.private {
                ("check", "clip.makePersistent")
            } else {
                ("lock", "clip.private")
            };
            let private = Clip::Private(one.id, !one.private);
            all.push(row(glyph, text(says), does(private)));
            if one.writes {
                all.push(row("pencil", text("clip.edit"), does(Clip::Edit(one.id))));
            }
            if one.minds && on.minds == Some(true) {
                all.push(Item::Line);
                all.push(Item::Label(text("clip.goes")));
                for (mind, says, _) in Mind::ALL {
                    all.push(row("sparkles", text(says), does(Clip::Mind(one.id, mind))));
                }
            } else if one.minds && on.minds == Some(false) {
                all.push(Item::Line);
                let page = Act::Settings(Some("assistant".into()));
                all.push(row("sparkles", text("clip.connect"), page));
            }
            all.push(Item::Line);
            let forget = does(Clip::Forget(one.id));
            all.push(Item::Row(
                "trash",
                text("clip.delete"),
                forget,
                Kind::Danger,
            ));
        }
        Menu::People(paths, names) => {
            all.push(Item::Head(text("blip.choose"), String::new()));
            for name in names {
                all.push(match name.as_str() {
                    "" => Item::Line,
                    name => {
                        let sends = Act::Blip(paths.clone(), Some(name.into()));
                        row("send", name, sends)
                    }
                });
            }
        }
    }
    Some(all)
}

/// The menu, laid out. None when what it was for is not there any more.
pub(crate) fn menu(which: &Menu, on: &Around, tallest: f32) -> Option<Sheet> {
    let mut items = items(which, on)?;
    // Two lines never meet, nor does one begin or end it.
    let mut last_line = true;
    items.retain(|item| {
        let line = matches!(item, Item::Line);
        !(std::mem::replace(&mut last_line, line || matches!(item, Item::Head(..))) && line)
    });
    if matches!(items.last(), Some(Item::Line)) {
        items.pop();
    }
    let wide = items
        .iter()
        .map(|item| match item {
            Item::Head(name, says) => {
                let name = (on.measure)(name, 14.0, 600);
                name.max((on.measure)(says, 12.0, 400)) + 34.0
            }
            Item::Row(_, text, ..) => (on.measure)(text, 14.0, 400) + 62.0,
            Item::Next(_, text, _) => (on.measure)(text, 14.0, 400) + 86.0,
            // What a profile is called, when it is put on and its dock.
            Item::Dock(one) => {
                let used = one.name == on.cfg.last_profile;
                let says = why_on(&on.cfg.profile_rules, &one.name, used, on.words);
                let name = (on.measure)(&one.name, 13.0, 600);
                let says = (on.measure)(&says, 11.5, 400);
                name.max(says) + 70.0 + one.faces.len() as f32 * 24.0
            }
            _ => 0.0,
        })
        .fold(LEAST, f32::max)
        .min(MOST)
        .ceil();
    let inner = wide - PAD * 2.0;
    let mut cells = Vec::new();
    let mut y = PAD;
    let mut title = String::new();
    let mut fixed = 0.0;
    for item in items {
        let tall = match item {
            Item::Back(menu) => {
                let look = Look::Row {
                    glyph: "chevron-left",
                    kind: Kind::Quiet,
                    next: false,
                };
                let back = Cell::new(
                    [PAD, y, inner, ROW - 2.0],
                    look,
                    on.words.get("refine.back"),
                );
                cells.push(back.does(Act::Menu(menu)).stays());
                fixed = y + ROW;
                ROW
            }
            Item::Head(name, says) => {
                let tall = if says.is_empty() { 34.0 } else { 48.0 };
                title.clone_from(&name);
                let head = Cell::new([PAD + 11.0, y, inner - 22.0, tall], Look::Head, name);
                cells.push(head.says(says).stays());
                fixed = y + tall;
                tall
            }
            Item::Row(glyph, text, act, kind) => {
                let look = Look::Row {
                    glyph,
                    kind,
                    next: false,
                };
                cells.push(Cell::new([PAD, y, inner, ROW - 2.0], look, text).does(act));
                ROW
            }
            Item::Next(glyph, text, menu) => {
                let look = Look::Row {
                    glyph,
                    kind: Kind::Plain,
                    next: true,
                };
                let next = Cell::new([PAD, y, inner, ROW - 2.0], look, text);
                cells.push(next.does(Act::Menu(menu)));
                ROW
            }
            Item::Label(text) => {
                cells.push(Cell::new(
                    [PAD + 11.0, y, inner - 22.0, 30.0],
                    Look::Label,
                    text,
                ));
                30.0
            }
            Item::Samples => {
                const ROOM: f32 = 74.0;
                let each = (inner - 6.0) / 2.0;
                let now = on.cfg.surface_style.to_lowercase();
                for (at, style) in STYLES.into_iter().enumerate() {
                    let mut cfg = on.cfg.clone();
                    cfg.surface_style = style.into();
                    let look = skin(&cfg, on.world, 12);
                    let (column, row) = ((at % 2) as f32, (at / 2) as f32);
                    let from = [PAD + column * (each + 6.0), y + 2.0 + row * ROOM];
                    let place = [from[0], from[1], each, ROOM - 6.0];
                    let name = on.words.get(&format!("finish.{style}"));
                    let shown = Look::Sample {
                        style,
                        fill: look.fill,
                        line: look.line,
                    };
                    let sample = Cell::new(place, shown, name).does(Act::Finish(style));
                    cells.push(sample.chosen(now == style));
                }
                ROOM * STYLES.len().div_ceil(2) as f32
            }
            Item::Line => {
                cells.push(Cell::new([0.0, y + 2.0, wide, 1.0], Look::Line, ""));
                7.0
            }
            Item::Dock(one) => {
                const TALL: f32 = 46.0;
                let rules = &on.cfg.profile_rules;
                let used = one.name == on.cfg.last_profile;
                let says = why_on(rules, &one.name, used, on.words);
                let place = [PAD, y, inner, TALL - 4.0];
                let cell = Cell::new(place, Look::Two, &*one.name).says(says);
                cells.push(cell.chosen(used).does(Act::Profile(one.name.clone())));
                let many = one.faces.len() as f32;
                let from = PAD + inner - 36.0 - many * 24.0;
                for (nth, (name, path, kind)) in one.faces.iter().enumerate() {
                    let side = [from + nth as f32 * 24.0, y + 11.0, 20.0, 20.0];
                    let picture = super::tiles::Picture::Of(path.clone());
                    let stand = super::tiles::stand(name, path, kind);
                    cells.push(Cell::new(side, Look::Face(picture, stand), ""));
                }
                TALL
            }
            Item::Level(session, percent, muted) => {
                let words = on.words;
                let end = PAD + inner;
                let loud = |percent: u32, muted: bool| Act::Loud(session.clone(), percent, muted);
                let at = |x: f32| [x, y + 2.0, 28.0, 28.0];
                let glyph = if muted { "volume-x" } else { "volume" };
                let mute = Cell::new(at(PAD + 5.0), Look::Icon(glyph), words.get("launcher.mute"));
                cells.push(mute.does(loud(percent, !muted)));
                let said = |quiet: bool, middle: bool| Look::Words {
                    size: 13.0,
                    bold: false,
                    quiet,
                    middle,
                };
                let name = [PAD + 40.0, y, inner - 40.0 - 116.0, ROW - 2.0];
                cells.push(Cell::new(name, said(false, false), words.get("m.itsSound")));
                let less = Cell::new(at(end - 112.0), Look::Icon("minus"), "−");
                cells.push(less.does(loud(percent.saturating_sub(10), false)));
                let told = [end - 84.0, y, 52.0, ROW - 2.0];
                cells.push(Cell::new(told, said(muted, true), format!("{percent}%")));
                let more = Cell::new(at(end - 32.0), Look::Icon("plus"), "+");
                cells.push(more.does(loud((percent + 10).min(100), false)));
                ROW
            }
        };
        y += tall;
    }
    let whole = y + PAD;
    let tall = whole.min(tallest);
    Some(Sheet {
        title,
        size: [wide, tall],
        cells,
        view: [fixed, tall - fixed - PAD],
        long: whole - fixed - PAD,
        letters: true,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn cfg(pinned: Value) -> Config {
        Config {
            pinned: serde_json::from_value(pinned).unwrap(),
            ..Config::default()
        }
    }
    fn sheet(
        which: Menu,
        cfg: &Config,
        open: Value,
        recents: Option<&[(String, String, bool)]>,
    ) -> Option<Sheet> {
        let (world, open) = (World::default(), serde_json::from_value(open).unwrap());
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.5;
        let around = Around {
            cfg,
            world: &world,
            open: &open,
            words: words("en"),
            blip: false,
            hex: None,
            recents,
            profiles: None,
            away: &[],
            seen: None,
            inside: None,
            pastes: true,
            minds: Some(true),
            newer: None,
            guess: None,
            plays: None,
            sound: None,
            measure: &measure,
        };
        menu(&which, &around, 600.0)
    }
    fn says(sheet: &Sheet) -> Vec<&str> {
        sheet
            .cells
            .iter()
            .map(|cell| {
                if cell.look == Look::Line {
                    "—"
                } else {
                    &cell.name
                }
            })
            .collect()
    }

    #[test]
    fn an_app_offers_its_windows_first_and_leaving_near_the_end() {
        let cfg = cfg(json!([{ "id": "a", "name": "Notes", "path": "C:\\notes.exe" }]));
        let pin = || Menu::Pin("a".into());
        let files: Vec<_> = (0..6)
            .map(|n| (format!("File {n}"), format!("C:\\{n}.txt"), true))
            .collect();
        let shut = sheet(pin(), &cfg, json!({}), Some(&files[..2])).unwrap();
        assert_eq!(
            says(&shut),
            [
                "Notes",
                "Open",
                "—",
                "File 0",
                "File 1",
                "—",
                "Move, icon, remove…"
            ]
        );
        let many = sheet(pin(), &cfg, json!({}), Some(&files)).unwrap();
        assert_eq!(
            says(&many)[6..],
            ["File 3", "Recent", "—", "Move, icon, remove…"]
        );
        let none = sheet(pin(), &cfg, json!({}), Some(&[])).unwrap();
        assert_eq!(says(&none), ["Notes", "Open", "—", "Move, icon, remove…"]);
        let more = sheet(Menu::More("a".into()), &cfg, json!({}), None).unwrap();
        assert_eq!(
            says(&more)[1..],
            [
                "Notes",
                "Run as administrator",
                "Show in Explorer",
                "Customize",
                "Organize",
                "—",
                "Remove from dock",
                "—",
                "Dock menu"
            ]
        );
        let one = json!({ "windows": [{ "hwnd": 7, "title": "List" }], "pins": { "a": [7] } });
        let open = sheet(pin(), &cfg, one, Some(&[])).unwrap();
        assert_eq!(
            says(&open),
            [
                "Notes",
                "List",
                "—",
                "New window",
                "Close window",
                "Move, icon, remove…"
            ]
        );
        assert_eq!(open.cells[1].act, Some(Act::Focus(7)));
        let two = json!({ "windows": [{ "hwnd": 7 }, { "hwnd": 8, "title": "B" }], "pins": { "a": [7, 8] } });
        let many = sheet(pin(), &cfg, two.clone(), None).unwrap();
        assert_eq!(says(&many)[1..3], ["Notes", "B"], "a few are at hand");
        let list = sheet(Menu::Windows("a".into()), &cfg, two, None).unwrap();
        assert_eq!(says(&list)[2..4], ["Notes", "B"]);
        assert!(sheet(Menu::Pin("gone".into()), &cfg, json!({}), None).is_none());
    }

    #[test]
    fn inside_a_group_it_can_come_out_and_a_widget_choose_its_size() {
        let cfg = cfg(
            json!([{ "id": "g", "kind": "group", "name": "Work", "children": [
            { "id": "a", "name": "A", "path": "C:\\a.exe" }, { "id": "b", "name": "B", "path": "C:\\b.exe" },
            { "id": "w", "kind": "widget", "widget": "system" } ] }]),
        );
        let of = |id: &str| sheet(Menu::Pin(id.into()), &cfg, json!({}), None).unwrap();
        let group = of("g");
        assert!(says(&group).contains(&"Open all"), "{:?}", says(&group));
        let more = |id: &str| sheet(Menu::More(id.into()), &cfg, json!({}), None).unwrap();
        let app = more("a");
        let own = says(&app);
        assert!(own.ends_with(&[
            "Take out to the dock",
            "Remove from group",
            "—",
            "Group «Work»"
        ]));
        assert!(!own.contains(&"Make it the first"), "it is already");
        assert!(says(&more("b")).contains(&"Make it the first"));
        assert!(says(&group).ends_with(&["Remove the group", "—", "Dock menu"]));
        assert!(!own.contains(&"Organize"));
        let widget = of("w");
        let sizes: Vec<_> = widget
            .cells
            .iter()
            .filter(|cell| matches!(&cell.act, Some(Act::Style(_, "hubSize", _))))
            .collect();
        assert_eq!(sizes.len(), 3);
        assert!(matches!(sizes[2].look, Look::Row { glyph: "check", .. }));
    }

    #[test]
    fn a_long_menu_scrolls_under_its_name() {
        let cfg = cfg(json!([{ "id": "a", "name": "Notes", "path": "C:\\notes.exe" }]));
        let recents: Vec<_> = (0..40)
            .map(|n| (format!("File {n}"), format!("C:\\{n}.txt"), n == 0))
            .collect();
        let menu = sheet(Menu::Recents("a".into()), &cfg, json!({}), Some(&recents)).unwrap();
        assert_eq!(menu.size[1], 600.0);
        assert!(menu.beyond() > 700.0);
        assert!(menu.cells[0].fixed && menu.cells[1].fixed && !menu.cells[2].fixed);
        let first = Act::Launch("C:\\notes.exe".into(), vec!["C:\\0.txt".into()]);
        assert_eq!(menu.cells[2].act, Some(first), "through the app");
        assert_eq!(
            menu.at([20.0, 40.0], 300.0),
            None,
            "nothing shows under the head"
        );
        let none = sheet(Menu::Recents("a".into()), &cfg, json!({}), Some(&[]));
        assert_eq!(none.unwrap().cells.len(), 3);
    }

    #[test]
    fn the_dock_offers_its_styles_as_they_are() {
        let cfg = cfg(json!([]));
        let style = sheet(Menu::DockStyle, &cfg, json!({}), None).unwrap();
        let on: Vec<_> = style.cells.iter().filter_map(|cell| cell.on).collect();
        assert_eq!(on.len(), STYLES.len());
        assert_eq!(on.iter().filter(|on| **on).count(), 1);
        let dock = sheet(Menu::Dock, &cfg, json!({}), None).unwrap();
        assert_eq!(says(&dock).last(), Some(&"Settings…"));
    }
}
