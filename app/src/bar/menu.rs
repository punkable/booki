//! What each menu offers. An app's windows come first, then what can be done
//! with it, then how it sits on the dock, and leaving it last.
use super::cards::Style;
use super::clips::{Clip, Mind};
use super::fresh::New;
use super::menus::{self, Where};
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
    /// How wide the page of this menu is that one comes from: it is not
    /// narrower than that.
    pub least: f32,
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

/// Something a menu may have, by what it is known by.
type Own = (&'static str, Item);

/// An app: what is done with it, whatever it is, and what is done to it on the
/// dock. In which order, and what is a step away, is of the person.
fn of_app(pin: &PinnedApp, on: &Around) -> Vec<Own> {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let id = || pin.id.clone();
    let windows = on.open.of(pin);
    let mut all = Vec::new();
    match windows.len() {
        0 => all.push(("open", row("app", text("m.open"), Act::NewWindow(id())))),
        1..=3 => {
            for one in &windows {
                let goes = Act::Focus(one.hwnd);
                all.push(("open", row("app", title(one, pin, words), goes)));
            }
        }
        many => {
            let says = words.with("m.windows", "n", &many.to_string());
            all.push(("open", Item::Next("app", says, Menu::Windows(id()))));
        }
    }
    if let Some((song, playing)) = on.plays {
        let (glyph, key) = match playing {
            true => ("media:pause", "m.hold"),
            false => ("media:play", "m.goOn"),
        };
        let song: String = song.chars().take(40).collect();
        let says = words.with(key, "name", &song);
        all.push(("song", row(glyph, says, Act::Song("toggle"))));
        let next = row("media:next", text("m.nextSong"), Act::Song("next"));
        all.push(("song", next));
    }
    if let Some((session, percent, muted)) = on.sound {
        all.push(("sound", Item::Level(session.into(), percent, muted)));
    }
    let recents = on.recents.unwrap_or_default();
    let near = recents.iter().take(NEAR);
    all.extend(near.map(|file| ("recents", opens(pin, file))));
    if on.recents.is_none() || recents.len() > NEAR {
        let more = Item::Next("external", text("m.recent"), Menu::Recents(id()));
        all.push(("recents", more));
    }
    if !windows.is_empty() {
        let new = row("plus", text("m.newWindow"), Act::NewWindow(id()));
        all.push(("new", new));
        let key = if windows.len() == 1 {
            "m.closeWindow"
        } else {
            "m.closeAll"
        };
        let close = Act::CloseWindows(windows.iter().map(|one| one.hwnd).collect());
        all.push(("close", row("x", text(key), close)));
    }
    if let Some((id, _, new)) = on.newer {
        let says = words.with("m.update", "v", new);
        let act = Act::New(New::One(id.into()));
        all.push(("update", row("download", says, act)));
    }
    if !pin.path.is_empty() {
        all.push((
            "admin",
            row("shield", text("m.runAsAdmin"), Act::Admin(id())),
        ));
        let place = Act::Location(pin.path.clone());
        all.push(("explorer", row("folder", text("m.showInExplorer"), place)));
    }
    let says = text("refine.customize");
    let looks = Item::Next("pencil", says, Menu::Customize(id()));
    all.push(("customize", looks));
    leaves(pin, on, &mut all);
    all
}

/// Where it is on the dock, how it goes from there, and what is a step further.
fn leaves(pin: &PinnedApp, on: &Around, all: &mut Vec<Own>) {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let id = || pin.id.clone();
    let parent = group_of(&on.cfg.pinned, &pin.id);
    // Inside a group nothing is said of the dock.
    let inside = on.inside == Some(&*pin.id);
    if parent.is_none() && pin.kind != "separator" && !inside {
        let says = text("refine.organize");
        let organize = Item::Next("grid", says, Menu::Organize(id()));
        all.push(("organize", organize));
    }
    if let Some(group) = parent {
        let first = group.children.first();
        if first.is_some_and(|first| first.id != pin.id) {
            let first = row("chevron-left", text("m.first"), Act::First(id()));
            all.push(("first", first));
        }
        let out = row("take-out", text("group.takeOut"), Act::TakeOut(id()));
        all.push(("out", out));
        // From one of its apps, what is of the group is a step away.
        let says = words.with("m.ofGroup", "name", &name_of(group, words));
        let group = Item::Next("grid", says, Menu::Pin(group.id.clone()));
        all.push(("group", group));
    }
    let says = match (parent, pin.kind.as_str()) {
        (Some(_), _) => "m.removeMember",
        (_, "group") => "m.removeGroup",
        _ => "m.remove",
    };
    let gone = Item::Row("trash", text(says), Act::Remove(id()), Kind::Danger);
    all.push(("remove", gone));
    if parent.is_none() && !inside {
        let dock = Item::Next("settings", text("m.dockMenu"), Menu::Dock);
        all.push(("dock", dock));
    }
}

/// What there is to do with a pin now.
fn own_of(pin: &PinnedApp, on: &Around) -> Vec<Own> {
    if pin.kind == "app" {
        return of_app(pin, on);
    }
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let id = || pin.id.clone();
    let parent = group_of(&on.cfg.pinned, &pin.id);
    let kind = pin.kind.as_str();
    let mut all: Vec<Own> = Vec::new();
    let windows = match kind {
        "group" => on.open.of(pin),
        _ => Vec::new(),
    };
    match windows.as_slice() {
        [] => {}
        [one] => {
            let goes = Act::Focus(one.hwnd);
            all.push(("open", row("app", title(one, pin, words), goes)));
        }
        more => {
            let says = words.with("m.windows", "n", &more.len().to_string());
            all.push(("open", Item::Next("app", says, Menu::Windows(id()))));
        }
    }
    match kind {
        "action" if pin.action.as_deref() == Some("dictate") => {
            all.push(("open", row("mic", text("hex.dictate"), Act::Dictate)));
            if let Some(path) = on.hex {
                let opens = Act::Launch(path.into(), Vec::new());
                all.push(("open", row("external", text("hex.open"), opens)));
            }
        }
        "action" => {
            let opens = row("settings", text("m.open"), Act::Settings(None));
            all.push(("open", opens));
        }
        // It is open: nobody asks it to open.
        "group" if on.inside == Some(&*pin.id) => {}
        "folder" | "group" | "widget" => {
            let glyph = if kind == "widget" { "app" } else { "folder" };
            all.push(("open", row(glyph, text("m.open"), Act::Open(id()))));
        }
        "trash" => {
            let bin = Act::Launch("shell:RecycleBinFolder".into(), Vec::new());
            all.push(("open", row("trash", text("m.open"), bin)));
            let empty = text("trash.empty");
            let empty = Item::Row("trash", empty, Act::AskEmptyBin, Kind::Danger);
            all.push(("open", empty));
        }
        _ => {}
    }
    match kind {
        "group" => of_group(pin, on, &mut all),
        "widget" => {
            if matches!(pin.widget.as_deref(), Some("media" | "volume")) {
                let more = Act::Panel(Some(pin.id.clone()));
                all.push(("details", row("sliders", text("m.details"), more)));
            }
            let shapes = Act::Gallery(Some(pin.id.clone()));
            let says = text("gallery.change");
            all.push(("form", row("palette", says, shapes)));
            let page = Act::Settings(Some(format!("widget:{}", pin.id)));
            all.push(("settings", row("settings", text("m.settings"), page)));
            let now = hub_size(pin);
            for size in ["small", "medium", "wide"] {
                if parent.is_none() {
                    break;
                }
                let glyph = if size == now { "check" } else { "grid" };
                let act = Act::Style(id(), "hubSize", json!(size));
                let says = text(&format!("hub.size.{size}"));
                all.push(("size", row(glyph, says, act)));
            }
        }
        "folder" => {
            if parent.is_none() {
                let opens = Act::Launch(pin.path.clone(), Vec::new());
                let opens = row("external", text("stack.openExplorer"), opens);
                all.push(("explorer", opens));
                if on.pastes {
                    let into = Act::Files(Files::Paste(pin.path.clone()));
                    all.push(("paste", row("clipboard", text("m.pasteIn"), into)));
                }
            } else if !pin.path.is_empty() {
                let place = Act::Location(pin.path.clone());
                let place = row("folder", text("m.showInExplorer"), place);
                all.push(("explorer", place));
            }
            if on.blip {
                let sends = Act::Blip(vec![pin.path.clone()], None);
                all.push(("send", row("send", text("blip.send"), sends)));
            }
            let says = text("refine.customize");
            let looks = Item::Next("pencil", says, Menu::Customize(id()));
            all.push(("customize", looks));
        }
        _ => {}
    }
    if let [one] = windows.as_slice() {
        let close = Act::CloseWindows(vec![one.hwnd]);
        all.push(("close", row("x", text("m.closeWindow"), close)));
    }
    leaves(pin, on, &mut all);
    all
}

fn of_group(pin: &PinnedApp, on: &Around, all: &mut Vec<Own>) {
    let text = |key: &str| on.words.get(key).to_string();
    let id = || pin.id.clone();
    if together(pin) > 1 {
        let opens = row("external", text("group.openAll"), Act::OpenAll(id()));
        all.push(("all", opens));
        let whole = Style::of(pin).on("openAll");
        let next = if whole { Value::Null } else { json!(true) };
        let glyph = if whole { "check" } else { "launch" };
        let act = Act::Style(id(), "openAll", next);
        all.push(("allClick", row(glyph, text("group.openAllClick"), act)));
    }
    let app = Act::AddTo(id(), false);
    all.push(("addApp", row("plus", text("m.addApp"), app)));
    let folder = Act::AddTo(id(), true);
    let folder = row("folder-plus", text("m.addFolder"), folder);
    all.push(("addFolder", folder));
    let look = Act::Customize(id());
    all.push(("edit", row("pencil", text("m.editGroup"), look)));
    if on.inside == Some(&*pin.id) {
        // A list is only a list.
        if on.cfg.group_opens != "list" {
            let views = Item::Next("grid", text("refine.groupView"), Menu::Views);
            all.push(("views", views));
        }
        let seek = row("search", text("refine.searchGroup"), Act::Search);
        all.push(("search", seek));
    }
    let apart = row("ungroup", text("group.ungroup"), Act::Ungroup(id()));
    all.push(("apart", apart));
}

/// The dock itself.
fn own_of_dock(on: &Around) -> Vec<Own> {
    let text = |key: &str| on.words.get(key).to_string();
    let page = |tab: &str| Act::Settings(Some(tab.into()));
    let mut all = vec![
        ("add", row("plus", text("add.open"), page("apps:add"))),
        ("search", row("search", text("launcher.menu"), Act::Search)),
        ("widgets", row("grid", text("refine.hub"), Act::Widgets)),
        (
            "gallery",
            row("palette", text("gallery.open"), Act::Gallery(None)),
        ),
        (
            "audio",
            row("volume", text("refine.audio"), Act::Panel(None)),
        ),
        (
            "organize",
            Item::Next("pencil", text("refine.organize"), Menu::DockOrganize),
        ),
        (
            "style",
            Item::Next("sliders", text("m.style"), Menu::DockStyle),
        ),
        (
            "settings",
            row("settings", text("m.settings"), page("home")),
        ),
    ];
    // Of the ones who have some: nobody chooses from none.
    if on.cfg.uses("profiles") && !on.cfg.last_profile.is_empty() {
        let docks = Item::Next("sparkles", text("prof.title"), Menu::Profiles);
        all.push(("profiles", docks));
    }
    all
}

/// The menu of a pin, or of the dock with no pin: what is in sight, or what is
/// a step away.
fn laid(pin: Option<&PinnedApp>, on: &Around, place: Where) -> Vec<Item> {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let own = pin.map_or_else(|| own_of_dock(on), |pin| own_of(pin, on));
    let kind = pin.map_or("dock", |pin| pin.kind.as_str());
    let id = pin.map(|pin| pin.id.clone()).unwrap_or_default();
    // One of another kind is as it comes.
    if menus::entries(kind).is_empty() {
        let mut all = vec![pin.map_or(Item::Line, |pin| head(pin, on))];
        for (key, item) in own {
            if key == "remove" || key == "dock" {
                all.push(Item::Line);
            }
            all.push(item);
        }
        return all;
    }
    let opens = |one: &menus::Entry| {
        let (name, path) = one.own.clone()?;
        Some(row(one.glyph, name, Act::Launch(path, Vec::new())))
    };
    let (own, waits) = menus::arrange(on.cfg, kind, own, place, opens);
    let mut all = match (place, pin) {
        (Where::Front, Some(pin)) => vec![head(pin, on)],
        (Where::Front, None) => vec![Item::Head("Booki".into(), text("m.dockMenu"))],
        (_, Some(pin)) => vec![
            Item::Back(Menu::Pin(id.clone())),
            Item::Head(name_of(pin, words), String::new()),
        ],
        (_, None) => vec![
            Item::Back(Menu::Dock),
            Item::Head("Booki".into(), String::new()),
        ],
    };
    for (line, item) in own {
        if line {
            all.push(Item::Line);
        }
        all.push(item);
    }
    if place == Where::Front && waits {
        // What is there is told while it is what it was.
        let usual = kind == "app" && !menus::changed(&on.cfg.menus, kind);
        let says = if usual { "m.moreOf" } else { "menus.moreShort" };
        all.push(Item::Line);
        all.push(Item::Next("more", text(says), Menu::More(id)));
    } else if place == Where::More {
        all.push(Item::Line);
        all.push(changes(kind, words));
    }
    all
}

/// To where a menu is made one's own.
fn changes(kind: &str, words: &Words) -> Item {
    let page = Act::Settings(Some(format!("menus:{kind}")));
    row("sliders", words.get("menus.edit"), page)
}

/// Whose menu it is.
fn head(pin: &PinnedApp, on: &Around) -> Item {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let parent = group_of(&on.cfg.pinned, &pin.id);
    let kind = pin.kind.as_str();
    let says = match kind {
        _ if parent.is_some() => {
            let group = parent.map(|group| name_of(group, words));
            words.with("m.inside", "group", &group.unwrap_or_default())
        }
        "separator" => String::new(),
        "action" if pin.action.as_deref() == Some("dictate") => "Hex".into(),
        "action" => text("m.settings"),
        "widget" => text("m.widgets"),
        "folder" => text("m.folder"),
        "group" => text("m.group"),
        "trash" => text("trash.name"),
        _ if on.open.of(pin).is_empty() => text("m.app"),
        _ => text("m.openNow"),
    };
    let name = if kind == "separator" {
        text("m.separator")
    } else {
        name_of(pin, words)
    };
    Item::Head(name, says)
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

/// The menu that led to what is done to a pin: this one of its entries is in
/// sight, or a step away.
fn before(pin: &PinnedApp, on: &Around, key: &str) -> Menu {
    let all = menus::shape(&on.cfg.menus, &pin.kind);
    let far = |(one, place): &(menus::Entry, Where)| one.key == key && *place == Where::More;
    if all.iter().any(far) {
        Menu::More(pin.id.clone())
    } else {
        Menu::Pin(pin.id.clone())
    }
}

fn items(which: &Menu, on: &Around) -> Option<Vec<Item>> {
    let words = on.words;
    let text = |key: &str| words.get(key).to_string();
    let pin = |id: &str| find(&on.cfg.pinned, id);
    let mut all = Vec::new();
    match which {
        Menu::Pin(id) => return Some(laid(Some(pin(id)?), on, Where::Front)),
        Menu::More(id) if id.is_empty() => return Some(laid(None, on, Where::More)),
        Menu::More(id) => return Some(laid(Some(pin(id)?), on, Where::More)),
        Menu::Dock => return Some(laid(None, on, Where::Front)),
        Menu::Pulso => {
            let opts = &on.cfg.media_tools;
            if !opts.pulso || super::studio::state().active() {
                return None;
            }
            let audio = text(if opts.silent {
                "pulso.silent"
            } else if opts.mic {
                "pulso.mix"
            } else {
                "pulso.output"
            });
            let height = if opts.qhd { 1440 } else { 1080 };
            let rate = if opts.fast { 60 } else { 30 };
            all.push(Item::Head(
                "Pulso".into(),
                format!("{height}p · {rate} fps · {audio}"),
            ));
            all.push(row("pulso-grabar", text("pulso.start"), Act::RecordScreen));
            all.push(row("app", text("pulso.window"), Act::RecordWindow));
            if super::studio::state() == super::studio::State::Saved {
                all.push(row("folder", text("pulso.openFolder"), Act::OpenTakes));
            }
            if super::studio::state() == super::studio::State::Failed {
                if super::studio::state().label() == "pulso.destination" {
                    all.push(row("folder", text("pulso.chooseFolder"), Act::ChooseTakes));
                } else {
                    all.push(row(
                        "pulso-grabar",
                        text("pulso.safeScreen"),
                        Act::RecordSilent,
                    ));
                }
            }
            all.push(Item::Line);
            all.push(row(
                "settings",
                text("m.settings"),
                Act::Settings(Some("pulso".into())),
            ));
        }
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
            all.push(Item::Back(before(pin, on, "customize")));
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
            all.push(Item::Back(before(pin, on, "organize")));
            all.push(Item::Head(text("refine.organize"), String::new()));
            let line = Act::Separator(id.clone());
            all.push(row("minus", text("m.addSep"), line));
            if pin.kind == "app" && is_link(pin) {
                let store = Act::Shortcut(id.clone(), false);
                all.push(row("folder", text("shortcut.store"), store));
                let desktop = Act::Shortcut(id.clone(), true);
                all.push(row("external", text("shortcut.desktop"), desktop));
            }
            // Where there is no more to it, that is where it is told.
            let shape = menus::shape(&on.cfg.menus, &pin.kind);
            let more = shape.iter().any(|(_, place)| *place == Where::More);
            if !shape.is_empty() && !more {
                all.push(Item::Line);
                all.push(changes(&pin.kind, words));
            }
        }
        Menu::DockOrganize => {
            let page = |tab: &str| Act::Settings(Some(tab.into()));
            all.push(Item::Back(Menu::Dock));
            all.push(Item::Head(text("refine.organize"), String::new()));
            let tidy = Act::Deed("tidy");
            all.push(row("sparkles", text("assist.ideaTidy"), tidy));
            all.push(row("check", text("assist.ideaFix"), Act::Deed("fix")));
            if on.cfg.uses("assistant") {
                all.push(row("agent-working", text("assist.menu"), page("assistant")));
            }
            all.push(row("grid", text("workspace.library"), page("apps")));
            for id in on.away {
                if let Some(pin) = pin(id) {
                    let show = Act::Style(id.clone(), "hideWhenUnavailable", json!(false));
                    all.push(row("eye", name_of(pin, words), show));
                }
            }
            all.push(Item::Line);
            all.push(changes("dock", words));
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
                    all.any(|pin| pin.action.as_deref().unwrap_or(&pin.kind) == kind)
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
                if on.hex.is_some() && !has("dictate") {
                    all.push(row("mic", text("hex.pin"), act("also", "dictate")));
                }
                if !has("settings") {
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
            let sorts = Act::Sort(super::sorting::Sort::Open);
            all.push(row("sort", text("sort.open"), sorts));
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
                all.push(Item::Line);
                let sorts = Act::Sort(super::sorting::Sort::Open);
                all.push(row("sort", text("sort.open"), sorts));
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
            for (says, act) in &one.useful {
                let glyph = match act {
                    Clip::Fetch(_) => "download",
                    Clip::As(_) => "copy",
                    Clip::Wear(_) => "palette",
                    Clip::Note(_) => "note",
                    Clip::Remind(_) => "bell",
                    _ => "external",
                };
                all.push(row(glyph, text(says), does(act.clone())));
            }
            if one.writes {
                let picks = does(Clip::Pick(one.id));
                all.push(row("plus", text("clip.pick"), picks));
            }
            all.push(Item::Line);
            all.push(row("pencil", text("clip.name"), does(Clip::Name(one.id))));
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
                let page = Act::Settings(Some("mind".into()));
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
        .fold(LEAST.max(on.least), f32::max)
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
        comes: super::sheet::Comes::Points,
        ..Default::default()
    })
}

/// Which page of a menu it is: what has a way back is further in.
pub(crate) fn place(menu: &Menu) -> super::walks::Place {
    let pin = |id: &str| match id.is_empty() {
        true => "menu of the dock".to_string(),
        false => format!("menu {id}"),
    };
    let (of, deep) = match menu {
        Menu::Dock => (pin(""), 0),
        Menu::DockOrganize | Menu::DockStyle | Menu::Profiles => (pin(""), 2),
        Menu::Pin(id) => (pin(id), 0),
        Menu::More(id) => (pin(id), 1),
        Menu::Windows(id) | Menu::Recents(id) | Menu::Customize(id) | Menu::Organize(id) => {
            (pin(id), 2)
        }
        _ => return Default::default(),
    };
    super::walks::Place::new(of, deep)
}

#[cfg(test)]
pub(super) mod tests {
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
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.5;
        measured(which, cfg, open, recents, words("en"), &measure)
    }

    fn measured(
        which: Menu,
        cfg: &Config,
        open: Value,
        recents: Option<&[(String, String, bool)]>,
        words: &Words,
        measure: &dyn Fn(&str, f32, i32) -> f32,
    ) -> Option<Sheet> {
        let (world, open) = (World::default(), serde_json::from_value(open).unwrap());
        let around = Around {
            cfg,
            world: &world,
            open: &open,
            words,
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
            measure,
            least: 0.0,
        };
        menu(&which, &around, 600.0)
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "requires Direct2D with WARP"]
    fn pulso_menu_preview() -> windows::core::Result<()> {
        use crate::bar::{paint, parts, skin};
        let mut cfg = cfg(json!([]));
        cfg.media_tools.pulso = true;
        cfg.theme = "dark".into();
        let mut skin = skin::skin(&cfg, &Default::default(), 12);
        skin.fill = ([32; 3], 1.);
        let data = paint::snapshot(360, 210, |pen| {
            let measure = |t: &str, size, weight| pen.wide(t, paint::Type::new(size, weight));
            let sheet =
                measured(Menu::Pulso, &cfg, json!({}), None, words("es"), &measure).unwrap();
            let [w, h] = sheet.size;
            assert!(w <= 360. && h <= 210.);
            let (x, y) = ((360. - w) * 0.5, (210. - h) * 0.5);
            pen.plate([x, y, w, h], paint::Corner::Round(12.), skin.fill)?;
            for cell in &sheet.cells {
                let [cx, cy, cw, ch] = cell.at;
                let mood = parts::Mood {
                    skin: &skin,
                    find: &|_| None,
                    over: cell.act == Some(Act::RecordScreen),
                    pressed: false,
                    focus: false,
                    grow: 0.,
                    turn: 1.,
                    slides: None,
                    field: None,
                    hint: &sheet.hint,
                    caret: false,
                    shift: 0.,
                    nested: None,
                };
                parts::cell(pen, cell, [x + cx, y + cy, cw, ch], &mood)?;
            }
            Ok(())
        })?;
        image::save_buffer(
            std::env::temp_dir().join("pulso-menu.png"),
            &data,
            360,
            210,
            image::ColorType::Rgba8,
        )
        .unwrap();
        Ok(())
    }
    #[cfg(windows)]
    pub(in crate::bar) fn recovery_image(file: &str, focus: Act) -> windows::core::Result<()> {
        use crate::bar::{paint, parts, skin};
        let mut cfg = cfg(json!([]));
        cfg.media_tools.pulso = true;
        cfg.theme = "dark".into();
        let mut skin = skin::skin(&cfg, &Default::default(), 12);
        skin.fill = ([32; 3], 1.);
        let data = paint::snapshot(360, 260, |pen| {
            let measure = |t: &str, size, weight| pen.wide(t, paint::Type::new(size, weight));
            let sheet =
                measured(Menu::Pulso, &cfg, json!({}), None, words("es"), &measure).unwrap();
            assert!(sheet.cells.iter().any(|v| v.act.as_ref() == Some(&focus)));
            let [w, h] = sheet.size;
            assert!(w <= 360. && h <= 260.);
            let (x, y) = ((360. - w) * 0.5, (260. - h) * 0.5);
            pen.plate([x, y, w, h], paint::Corner::Round(12.), skin.fill)?;
            for cell in &sheet.cells {
                let [cx, cy, cw, ch] = cell.at;
                let mood = parts::Mood {
                    skin: &skin,
                    find: &|_| None,
                    over: cell.act == Some(focus.clone()),
                    pressed: false,
                    focus: false,
                    grow: 0.,
                    turn: 1.,
                    slides: None,
                    field: None,
                    hint: &sheet.hint,
                    caret: false,
                    shift: 0.,
                    nested: None,
                };
                parts::cell(pen, cell, [x + cx, y + cy, cw, ch], &mood)?;
            }
            Ok(())
        })?;
        image::save_buffer(
            std::env::temp_dir().join(file),
            &data,
            360,
            260,
            image::ColorType::Rgba8,
        )
        .unwrap();
        Ok(())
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
    fn pulso_offers_primary_before_the_window_picker_and_settings() {
        let mut cfg = cfg(json!([]));
        assert!(sheet(Menu::Pulso, &cfg, json!({}), None).is_none());
        cfg.media_tools.pulso = true;
        cfg.media_tools.mic = true;
        let menu = sheet(Menu::Pulso, &cfg, json!({}), None).unwrap();
        assert!(menu.cells[0].detail.contains(words("en").get("pulso.mix")));
        assert_eq!(menu.cells[1].act, Some(Act::RecordScreen));
        assert_eq!(menu.cells[2].act, Some(Act::RecordWindow));
        assert_eq!(
            menu.cells.last().unwrap().act,
            Some(Act::Settings(Some("pulso".into())))
        );
        cfg.media_tools.silent = true;
        let menu = sheet(Menu::Pulso, &cfg, json!({}), None).unwrap();
        assert!(menu.cells[0]
            .detail
            .contains(words("en").get("pulso.silent")));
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
                "Dock menu",
                "—",
                "Change this menu…"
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
                "—",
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
            "Group «Work»",
            "—",
            "Change this menu…"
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
