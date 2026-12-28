//! Between the dock and the model: it is told with short ids instead of
//! paths, and its answer is turned back into real pins. Nothing it leaves out
//! is lost, nothing it makes up gets in.
use super::tidy::Deed;
use crate::app_shelf::Shelf;
use crate::config::PinnedApp;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

/// Of the apps that are not on the dock, the names that go with any question.
const MOST_USED: usize = 20;
const AVAILABLE: usize = 150;

/// How far a question reaches among the apps that are not on the dock.
pub(super) enum Reach<'a> {
    /// The ones used most, and those it names.
    Near(&'a str),
    /// All of them: the person said yes to it.
    All,
}

/// Its words, to tell whether an app is being named.
fn words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() > 2)
        .map(str::to_string)
        .collect()
}

/// A place of the new dock, however the model wrote it.
#[derive(Default)]
struct Place {
    id: String,
    name: Option<String>,
    items: Option<Vec<String>>,
}

#[derive(Default)]
pub(super) struct Reply {
    say: String,
    dock: Option<Vec<Place>>,
    remove: Vec<String>,
    settings: Map<String, Value>,
    need_apps: bool,
    /// It means to change nothing: it only answers.
    only_says: bool,
    deeds: Vec<Deed>,
    pub(super) acts: Vec<Value>,
    types: Vec<(String, String)>,
    /// What the person likes, to be kept, and what is not so any more.
    pub(super) remember: Vec<String>,
    pub(super) forget: Vec<String>,
    /// The page of Settings where this is.
    pub(super) page: Option<String>,
    /// What the person may want to say next.
    next: Vec<String>,
}

fn id_of(value: &Value) -> Option<String> {
    let id = value.as_str().or_else(|| value["id"].as_str())?;
    Some(id.trim().to_string())
}
fn ids(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(id_of).collect()
}
fn texts(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|one| Some(one.as_str()?.trim().to_string()))
        .collect()
}
fn place(value: &Value) -> Option<Place> {
    let items = value["items"].is_array().then(|| ids(&value["items"]));
    let id = id_of(value).filter(|id| !id.is_empty());
    let id = id.or_else(|| match &items {
        Some(_) => Some("new".into()),
        None => (value["kind"] == "separator").then(|| "separator".into()),
    })?;
    let name = value["name"].as_str().map(str::to_string);
    Some(Place { id, name, items })
}

/// The object in what the model wrote, with or without words around it. Models
/// take liberties with the shape: whatever is understood counts.
pub(super) fn read(text: &str) -> Option<Reply> {
    const FIELDS: [&str; 6] = ["say", "do", "acts", "dock", "remove", "settings"];
    let starts = text.match_indices('{').take(60);
    let object = starts.into_iter().find_map(|(at, _)| {
        let mut all = serde_json::Deserializer::from_str(&text[at..]).into_iter::<Value>();
        let object = all.next()?.ok()?;
        let ours = FIELDS.iter().any(|field| object.get(field).is_some());
        ours.then_some(object)
    })?;
    let deeds = match &object["do"] {
        Value::String(one) => vec![one.clone()],
        all => ids(all),
    };
    Some(Reply {
        say: object["say"].as_str().unwrap_or_default().into(),
        dock: object["dock"]
            .as_array()
            .map(|all| all.iter().filter_map(place).collect()),
        remove: ids(&object["remove"]),
        settings: object["settings"].as_object().cloned().unwrap_or_default(),
        need_apps: object["needApps"] == true,
        only_says: object["onlySays"] == true,
        deeds: deeds.iter().filter_map(|name| Deed::of(name)).collect(),
        acts: object["acts"].as_array().cloned().unwrap_or_default(),
        types: object["types"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(id, kind)| Some((id.clone(), kind.as_str()?.to_string())))
            .collect(),
        remember: texts(&object["remember"]),
        forget: texts(&object["forget"]),
        page: object["page"].as_str().map(str::to_string),
        next: texts(&object["next"]),
    })
}

/// What it says, of an answer that is still being written.
pub(super) fn saying(text: &str) -> Option<String> {
    let after = &text[text.find("\"say\"")? + 5..];
    let after = after.trim_start().strip_prefix(':')?.trim_start();
    let after = after.strip_prefix('"')?;
    let mut end = after.len();
    let mut escaped = false;
    for (at, letter) in after.char_indices() {
        match letter {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => {
                end = at;
                break;
            }
            _ => {}
        }
    }
    // The last escape may be half there: "\u00e", or a lone "\".
    let mut said = &after[..end];
    for _ in 0..7 {
        if let Ok(text) = serde_json::from_str::<String>(&format!("\"{said}\"")) {
            return (!text.trim().is_empty()).then_some(text);
        }
        said = &said[..said.char_indices().last()?.0];
    }
    None
}

/// What a setting takes.
enum Takes {
    One(&'static [&'static str]),
    Number(i64, i64),
    Flag,
    /// "#dfaa75".
    Colour,
    /// One of these, or a colour.
    OneOrColour(&'static [&'static str]),
}
/// The settings it may propose, and only with values Settings itself offers.
/// What is about privacy, keys and other programs is not here: that is changed
/// by hand.
const SETTINGS: [(&str, Takes); 47] = [
    ("theme", Takes::One(&["system", "light", "dark", "auto"])),
    (
        "surfaceStyle",
        Takes::One(&["ink", "dew", "glass", "solid", "none"]),
    ),
    ("materialStrength", Takes::Number(0, 100)),
    ("animations", Takes::Flag),
    (
        "surfaceColor",
        Takes::OneOrColour(&["auto", "wallpaper", "accent"]),
    ),
    ("accent", Takes::Colour),
    (
        "colorSource",
        Takes::One(&["custom", "windows", "wallpaper"]),
    ),
    ("iconSize", Takes::Number(28, 80)),
    ("spacing", Takes::Number(0, 20)),
    ("cornerRadius", Takes::Number(0, 24)),
    ("magnification", Takes::Flag),
    ("appTiles", Takes::Flag),
    ("groupLook", Takes::One(&["mosaic", "lead"])),
    ("groupOpens", Takes::One(&["panel", "list"])),
    ("showLabels", Takes::Flag),
    ("showIndicators", Takes::Flag),
    ("edge", Takes::One(&["bottom", "top", "left", "right"])),
    ("notchPosition", Takes::One(&["start", "center", "end"])),
    ("edgeGap", Takes::Number(0, 72)),
    ("autoHideMode", Takes::One(&["off", "smart", "edge"])),
    ("autoHideDelay", Takes::Number(0, 2500)),
    ("hideInFullscreen", Takes::Flag),
    ("overflowMode", Takes::One(&["adapt", "scroll"])),
    ("focusIfRunning", Takes::Flag),
    ("alwaysOnTop", Takes::Flag),
    ("taskbarFollow", Takes::Flag),
    ("notchMode", Takes::One(&["attached", "floating", "smart"])),
    ("notchTrigger", Takes::One(&["click", "hover"])),
    ("notchVisibility", Takes::One(&["always", "auto"])),
    ("notchMusic", Takes::One(&["brief", "playing"])),
    ("notchAgents", Takes::Flag),
    ("notchLive.song", Takes::One(&["off", "see", "keys", "all"])),
    ("notchLive.film", Takes::One(&["off", "see", "keys", "all"])),
    (
        "notchLive.rest",
        Takes::One(&["none", "next", "weather", "text"]),
    ),
    ("notchLive.timer", Takes::Flag),
    ("notchLive.battery", Takes::Flag),
    ("notchLive.volume", Takes::Flag),
    ("notchLive.download", Takes::Flag),
    ("notchLive.tray", Takes::Flag),
    ("notchLive.hideVideo", Takes::Flag),
    ("gestures.wheelVolume", Takes::Flag),
    ("gestures.wheelLook", Takes::Flag),
    ("gestures.middle", Takes::Flag),
    ("gestures.doubleEmpty", Takes::Flag),
    ("gestures.dragOut", Takes::Flag),
    ("gestures.dragBar", Takes::Flag),
    ("suggestNext", Takes::Flag),
];

#[cfg(test)]
pub(super) fn known(key: &str) -> bool {
    SETTINGS.iter().any(|(name, _)| *name == key)
}

fn setting(key: &str, value: &Value) -> Option<Value> {
    let takes = &SETTINGS.iter().find(|(name, _)| *name == key)?.1;
    let one = |known: &[&str]| known.contains(&value.as_str()?).then(|| value.clone());
    let colour = || {
        let code = value.as_str()?.trim().to_lowercase();
        let digits = code.strip_prefix('#')?;
        (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| code.into())
    };
    match takes {
        Takes::One(known) => one(known),
        Takes::Number(least, most) => {
            let value = value.as_f64().filter(|n| n.is_finite())?.round() as i64;
            Some(value.clamp(*least, *most).into())
        }
        Takes::Flag => value.as_bool().map(Value::from),
        Takes::Colour => colour(),
        Takes::OneOrColour(known) => one(known).or_else(colour),
    }
}

/// What is inside of another one: "notchLive.media".
fn at<'v>(all: &'v Value, path: &str) -> &'v Value {
    path.split('.').fold(all, |value, part| &value[part])
}
pub(super) fn settings_now(config: &Value) -> Value {
    let known = SETTINGS.iter().map(|(key, _)| (*key, at(config, key)));
    let known = known.filter(|(_, value)| !value.is_null());
    let known = known.map(|(key, value)| (key.to_string(), value.clone()));
    known.collect::<Map<_, _>>().into()
}

/// Every widget there is: the ones that are not on the dock can be added.
const WIDGETS: [&str; 22] = [
    "assistant",
    "clock",
    "calendar",
    "weather",
    "system",
    "battery",
    "devices",
    "wifi",
    "bluetooth",
    "winsettings",
    "media",
    "volume",
    "ai",
    "notes",
    "clipboard",
    "focus",
    "collector",
    "updates",
    "lighting",
    "mail",
    "messages",
    "meetings",
];

impl Reply {
    pub(super) fn say(&self) -> String {
        // It is shown as it is: the marks of Markdown would be read.
        let plain = self.say.replace("**", "").replace('`', "");
        let mut lines: Vec<&str> = plain.lines().map(str::trim).collect();
        lines.retain(|line| !line.is_empty());
        lines.join("\n").chars().take(1_500).collect()
    }

    pub(super) fn next(&self) -> Vec<String> {
        let short = |one: &&String| (2..=60).contains(&one.chars().count());
        self.next.iter().filter(short).take(3).cloned().collect()
    }
    pub(super) fn need_apps(&self) -> bool {
        self.need_apps
    }
    pub(super) fn only_says(&self) -> bool {
        self.only_says
    }

    /// What Booki is asked to do by itself. With an order of its own there is
    /// nothing left to put in order.
    pub(super) fn deeds(&self) -> impl Iterator<Item = Deed> + '_ {
        let own = self.dock.as_ref().is_some_and(|all| !all.is_empty());
        let all = self.deeds.iter().copied();
        all.filter(move |deed| !own || !matches!(deed, Deed::Tidy | Deed::Group))
    }

    /// Only what is really different from now.
    pub(super) fn settings(&self, config: &Value) -> Map<String, Value> {
        let mut all = self.settings.clone();
        if all.contains_key("accent") {
            // A colour of one's own is not Windows' nor the wallpaper's.
            all.insert("colorSource".into(), "custom".into());
        }
        // Some write what is inside of another one as it is.
        if let Some(Value::Object(live)) = all.remove("notchLive") {
            let live = live.into_iter();
            all.extend(live.map(|(key, value)| (format!("notchLive.{key}"), value)));
        }
        all.iter()
            .filter_map(|(key, value)| Some((key.clone(), setting(key, value)?)))
            .filter(|(key, value)| at(config, key) != value)
            .collect()
    }
}

pub(super) struct Board {
    /// "p1", "p2"… for what is on the dock, in order, groups' insides included.
    pins: Vec<(String, PinnedApp)>,
    /// Id → the group it is in.
    inside: HashMap<String, String>,
    /// "a1", "a2"… for the apps that could be added.
    apps: Vec<(String, String, String, Option<usize>)>,
    /// How many more there are, that are not told.
    others: usize,
    ranks: HashMap<String, usize>,
    /// Id → days without opening it.
    unused: HashMap<String, u32>,
    /// Ids of what is not there any more, and of what is on the dock twice.
    missing: HashSet<String>,
    twice: HashSet<String>,
    /// Id → what the app is for, where Booki knows.
    kinds: HashMap<String, &'static str>,
}

/// The most things an answer adds.
const NEW: usize = 24;

/// Lines part things: not two together, nor one where there is nothing before
/// or after it, however many were written.
/// The ones there were are the person's.
fn few_lines(mut bar: Vec<PinnedApp>, there: &[(String, PinnedApp)]) -> Vec<PinnedApp> {
    let line = |pin: &PinnedApp| pin.kind == "separator";
    let fresh = |pin: &PinnedApp| line(pin) && !there.iter().any(|(_, own)| own.id == pin.id);
    let mut last = true;
    bar.retain(|pin| {
        let spare = fresh(pin) && last;
        last = line(pin);
        !spare
    });
    while bar.last().is_some_and(fresh) {
        bar.pop();
    }
    bar
}

fn can_be_grouped(pin: &PinnedApp) -> bool {
    matches!(pin.kind.as_str(), "app" | "widget" | "folder" | "action")
}

impl Board {
    pub(super) fn new(
        pins: &[PinnedApp],
        shelf: &Shelf,
        unused: &[(String, u32)],
        known: &super::tidy::Known,
        reach: Reach,
    ) -> Self {
        let (missing, twice) = (&known.missing, &super::tidy::twice(pins, known));
        let used: HashMap<&str, usize> = shelf
            .apps
            .iter()
            .filter_map(|app| Some((app.key.as_str(), app.used?)))
            .collect();
        let mut board = Board {
            pins: Vec::new(),
            inside: HashMap::new(),
            apps: Vec::new(),
            others: 0,
            ranks: HashMap::new(),
            unused: HashMap::new(),
            missing: HashSet::new(),
            twice: HashSet::new(),
            kinds: HashMap::new(),
        };
        for pin in pins {
            let id = board.keep(pin, shelf, &used);
            for child in &pin.children {
                let child = board.keep(child, shelf, &used);
                board.inside.insert(child, id.clone());
            }
        }
        for (id, pin) in &board.pins {
            if let Some((_, days)) = unused.iter().find(|(known, _)| *known == pin.id) {
                board.unused.insert(id.clone(), *days);
            }
            if missing.contains(&pin.id) {
                board.missing.insert(id.clone());
            }
            if let Some(kind) = known.kind(pin) {
                board.kinds.insert(id.clone(), kind);
            }
            if twice.contains(&pin.id) {
                board.twice.insert(id.clone());
            }
        }
        let paths: HashSet<&str> = board
            .pins
            .iter()
            .map(|(_, pin)| pin.path.as_str())
            .collect();
        let keys: HashSet<&String> = shelf
            .keys
            .iter()
            .filter(|(path, _)| paths.contains(path.as_str()))
            .map(|(_, key)| key)
            .collect();
        let mut free: Vec<_> = shelf
            .apps
            .iter()
            .filter(|app| {
                !app.tool && !keys.contains(&app.key) && !paths.contains(app.path.as_str())
            })
            .collect();
        free.sort_by_key(|app| app.used.unwrap_or(usize::MAX));
        let all = free.len();
        if let Reach::Near(request) = reach {
            let said = words(request);
            let mut place = 0;
            free.retain(|app| {
                place += 1;
                (app.used.is_some() && place <= MOST_USED) || !words(&app.name).is_disjoint(&said)
            });
        }
        free.truncate(AVAILABLE);
        board.others = all - free.len();
        board.apps = free
            .into_iter()
            .enumerate()
            .map(|(n, app)| {
                (
                    format!("a{}", n + 1),
                    app.name.clone(),
                    app.path.clone(),
                    app.used,
                )
            })
            .collect();
        board
    }

    fn keep(&mut self, pin: &PinnedApp, shelf: &Shelf, used: &HashMap<&str, usize>) -> String {
        let id = format!("p{}", self.pins.len() + 1);
        if let Some(rank) = shelf
            .keys
            .get(&pin.path)
            .and_then(|key| used.get(key.as_str()))
        {
            self.ranks.insert(id.clone(), *rank);
        }
        self.pins.push((id.clone(), pin.clone()));
        id
    }

    fn pin(&self, id: &str) -> Option<&PinnedApp> {
        self.pins
            .iter()
            .find(|(known, _)| known == id)
            .map(|(_, pin)| pin)
    }

    fn tell(&self, id: &str, pin: &PinnedApp) -> Value {
        let mut told = json!({ "id": id, "kind": pin.kind });
        match &pin.widget {
            Some(widget) if pin.kind == "widget" => told["name"] = widget.as_str().into(),
            _ if !pin.name.is_empty() => told["name"] = pin.name.as_str().into(),
            _ => {}
        }
        if let Some(rank) = self.ranks.get(id) {
            told["rank"] = (rank + 1).into();
        }
        if let Some(days) = self.unused.get(id) {
            told["unusedDays"] = (*days).into();
        }
        if let Some(kind) = self.kinds.get(id) {
            told["type"] = (*kind).into();
        }
        if self.missing.contains(id) {
            told["missing"] = true.into();
        }
        if self.twice.contains(id) {
            told["twice"] = true.into();
        }
        told
    }

    pub(super) fn describe(&self) -> Value {
        self.pins
            .iter()
            .filter(|(id, _)| !self.inside.contains_key(id))
            .map(|(id, pin)| {
                let mut told = self.tell(id, pin);
                if pin.kind == "group" {
                    told["items"] = self
                        .children(id)
                        .map(|(id, pin)| self.tell(id, pin))
                        .collect();
                }
                told
            })
            .collect()
    }

    fn children<'a>(&'a self, group: &'a str) -> impl Iterator<Item = &'a (String, PinnedApp)> {
        self.pins
            .iter()
            .filter(move |(id, _)| self.inside.get(id).is_some_and(|parent| parent == group))
    }

    pub(super) fn others(&self) -> usize {
        self.others
    }

    pub(super) fn available(&self) -> Value {
        self.apps
            .iter()
            .map(|(id, name, _, used)| match used {
                Some(rank) => json!({ "id": id, "name": name, "rank": rank + 1 }),
                None => json!({ "id": id, "name": name }),
            })
            .collect()
    }

    /// What a model says that some apps are, by their real pins.
    pub(super) fn sorted<'a>(
        &'a self,
        reply: &'a Reply,
    ) -> impl Iterator<Item = (&'a PinnedApp, &'static str)> + 'a {
        reply.types.iter().filter_map(|(id, kind)| {
            let pin = self.pin(id).filter(|pin| pin.kind == "app")?;
            Some((pin, super::tidy::kind_named(kind)?))
        })
    }

    /// "w:weather"… for the widgets that are not on the dock.
    pub(super) fn widgets(&self) -> Value {
        let there = |kind: &str| {
            let mut all = self.pins.iter();
            all.any(|(_, pin)| pin.widget.as_deref() == Some(kind))
        };
        let new = WIDGETS.iter().filter(|kind| !there(kind));
        new.map(|kind| Value::from(format!("w:{kind}"))).collect()
    }

    /// The app an id stands for, to open it.
    pub(super) fn opens(&self, id: &str) -> Option<PinnedApp> {
        let pin = self.take(id, &mut HashSet::new())?;
        (matches!(pin.kind.as_str(), "app" | "folder") && !pin.path.is_empty()).then_some(pin)
    }

    #[cfg(test)]
    pub(super) fn empty() -> Self {
        let known = super::tidy::Known::default();
        Self::new(&[], &Shelf::default(), &[], &known, Reach::All)
    }

    /// The real pin an id stands for, once. No answer fills the dock with more
    /// than a few new ones.
    fn take(&self, id: &str, taken: &mut HashSet<String>) -> Option<PinnedApp> {
        let new = taken.iter().filter(|one| self.pin(one).is_none()).count();
        if new >= NEW && self.pin(id).is_none() {
            return None;
        }
        let pin = match self.pin(id) {
            Some(pin) => pin.clone(),
            None if id.starts_with("w:") => PinnedApp {
                id: fresh(),
                kind: "widget".into(),
                widget: Some(WIDGETS.iter().find(|kind| **kind == &id[2..])?.to_string()),
                ..Default::default()
            },
            None => {
                let (_, name, path, _) = self.apps.iter().find(|(known, ..)| known == id)?;
                serde_json::from_value(
                    json!({ "id": fresh(), "kind": "app", "name": name, "path": path }),
                )
                .ok()?
            }
        };
        taken.insert(id.to_string()).then_some(pin)
    }

    pub(super) fn build(&self, reply: &Reply) -> Vec<PinnedApp> {
        let removed: HashSet<&str> = reply.remove.iter().map(String::as_str).collect();
        let places = reply.dock.as_deref().unwrap_or_default();
        // Said to be somewhere: it is not put back where it was.
        let placed: HashSet<&str> = places
            .iter()
            .flat_map(|place| {
                place
                    .items
                    .iter()
                    .flatten()
                    .map(String::as_str)
                    .chain([place.id.as_str()])
            })
            .collect();
        let mut taken = HashSet::new();
        // The bar, with the id of each one to find neighbours by.
        let mut bar: Vec<(String, PinnedApp)> = Vec::new();
        for place in places {
            let known = self.pin(&place.id);
            if place.id == "separator" {
                if let Ok(line) =
                    serde_json::from_value(json!({ "id": fresh(), "kind": "separator" }))
                {
                    bar.push((String::new(), line));
                }
            } else if place.id == "new" || known.is_some_and(|pin| pin.kind == "group") {
                let mut group = match known {
                    Some(_) => match self.take(&place.id, &mut taken) {
                        Some(group) => group,
                        None => continue,
                    },
                    None => match serde_json::from_value(json!({ "id": fresh(), "kind": "group" }))
                    {
                        Ok(group) => group,
                        Err(_) => continue,
                    },
                };
                let name: String = place
                    .name
                    .iter()
                    .flat_map(|name| name.trim().chars())
                    .take(60)
                    .collect();
                if !name.is_empty() {
                    group.name = name;
                }
                if let Some(items) = &place.items {
                    group.children = items
                        .iter()
                        .filter(|id| self.pin(id).is_none_or(can_be_grouped))
                        .filter_map(|id| self.take(id, &mut taken))
                        .collect();
                    // What it held and is not said to be anywhere stays.
                    for (id, pin) in self.children(&place.id) {
                        if !placed.contains(id.as_str()) && !removed.contains(id.as_str()) {
                            taken.insert(id.clone());
                            group.children.push(pin.clone());
                        }
                    }
                } else {
                    group.children = self
                        .children(&place.id)
                        .filter(|(id, _)| {
                            !placed.contains(id.as_str()) && !removed.contains(id.as_str())
                        })
                        .map(|(id, pin)| {
                            taken.insert(id.clone());
                            pin.clone()
                        })
                        .collect();
                }
                if known.is_some() || !group.children.is_empty() {
                    bar.push((place.id.clone(), group));
                }
            } else if let Some(pin) = self.take(&place.id, &mut taken) {
                bar.push((place.id.clone(), pin));
            }
        }
        // Everything else stays, beside the neighbour it had.
        let mut before: Option<&str> = None;
        for (id, pin) in &self.pins {
            if self.inside.contains_key(id) {
                continue;
            }
            if !taken.contains(id) && !removed.contains(id.as_str()) {
                let mut pin = pin.clone();
                pin.children = self
                    .children(id)
                    .filter(|(child, _)| {
                        !taken.contains(child) && !removed.contains(child.as_str())
                    })
                    .map(|(_, child)| child.clone())
                    .collect();
                // A group whose apps all went elsewhere is not needed.
                if pin.kind != "group"
                    || !pin.children.is_empty()
                    || self.children(id).next().is_none()
                {
                    let at = before
                        .and_then(|before| bar.iter().position(|(known, _)| known == before))
                        .map_or(0, |at| at + 1);
                    bar.insert(at, (id.clone(), pin));
                }
                taken.insert(id.clone());
            }
            if bar.iter().any(|(known, _)| known == id) {
                before = Some(id);
            }
        }
        // Said to be in a place that is not one: nothing is lost for that.
        let there: HashSet<String> = bar
            .iter()
            .flat_map(|(_, pin)| std::iter::once(pin).chain(&pin.children))
            .map(|pin| pin.id.clone())
            .collect();
        for (id, pin) in &self.pins {
            let group = self.inside.get(id);
            let goes = removed.contains(id.as_str())
                || group.is_some_and(|group| removed.contains(group.as_str()));
            let kept = there.contains(&pin.id);
            if goes || kept || matches!(pin.kind.as_str(), "group" | "separator") {
                continue;
            }
            let home = group.and_then(|group| bar.iter_mut().find(|(known, _)| known == group));
            match home {
                Some((_, group)) => group.children.push(pin.clone()),
                None => bar.push((id.clone(), pin.clone())),
            }
        }
        few_lines(bar.into_iter().map(|(_, pin)| pin).collect(), &self.pins)
    }
}

/// A new pin's own id.
pub(super) fn fresh() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!(
        "as{:x}{:x}",
        crate::clock::now_ms(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_shelf::ShelfApp;

    fn pins() -> Vec<PinnedApp> {
        serde_json::from_value(json!([
            { "id": "1", "kind": "app", "name": "Chrome", "path": "C:/secret/chrome.exe" },
            { "id": "2", "kind": "app", "name": "Steam", "path": "C:/steam.exe" },
            { "id": "3", "kind": "group", "name": "Work", "children": [
                { "id": "4", "kind": "app", "name": "Word", "path": "C:/word.exe" },
                { "id": "5", "kind": "app", "name": "Excel", "path": "C:/excel.exe" } ] },
            { "id": "6", "kind": "widget", "name": "", "widget": "notes", "style": { "text": "my secret note" } },
        ]))
        .unwrap()
    }
    fn board() -> Board {
        reaching(Reach::All)
    }
    fn reaching(reach: Reach) -> Board {
        let app = |name: &str, path: &str, used| ShelfApp {
            name: name.into(),
            path: path.into(),
            key: path.into(),
            tool: false,
            open: false,
            used,
            days: 0,
            minutes: 0,
            new: None,
        };
        let shelf = Shelf {
            known: 0,
            apps: vec![
                app("Zoom", "C:/secret/zoom.exe", None),
                app("Chrome", "C:/secret/chrome.exe", Some(1)),
                app("Spotify", "C:/spotify.exe", Some(0)),
            ],
            keys: HashMap::from([("C:/secret/chrome.exe".into(), "C:/secret/chrome.exe".into())]),
            folders: Vec::new(),
        };
        let known = super::super::tidy::Known {
            missing: HashSet::from(["5".into()]),
            ..Default::default()
        };
        Board::new(&pins(), &shelf, &[("2".into(), 40)], &known, reach)
    }
    /// "Chrome Work(Word Excel) notes"
    fn shape(pins: &[PinnedApp]) -> String {
        pins.iter()
            .map(|pin| {
                let name = match pin.kind.as_str() {
                    "separator" => "|",
                    "widget" => "notes",
                    _ => &pin.name,
                };
                if pin.kind == "group" {
                    format!("{name}({})", shape(&pin.children))
                } else {
                    name.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn after(answer: Value) -> String {
        shape(&board().build(&read(&answer.to_string()).unwrap()))
    }

    #[test]
    fn the_model_is_told_names_and_ranks_but_no_path_nor_note() {
        let board = board();
        let told = format!("{}{}", board.describe(), board.available());
        assert!(!told.contains("secret") && !told.contains(".exe"), "{told}");
        assert_eq!(
            board.describe()[0],
            json!({ "id": "p1", "kind": "app", "name": "Chrome", "rank": 2, "type": "web" })
        );
        assert_eq!(board.describe()[1]["unusedDays"], 40);
        assert_eq!(
            board.available()[0],
            json!({ "id": "a1", "name": "Spotify", "rank": 1 })
        );
        assert_eq!(
            board.available().as_array().unwrap().len(),
            2,
            "Chrome is there already"
        );
    }

    #[test]
    fn the_apps_nobody_uses_are_not_told_unless_they_are_named() {
        let told = |reach| {
            let board = reaching(reach);
            let names = board.available().to_string();
            (
                names.contains("Spotify"),
                names.contains("Zoom"),
                board.others(),
            )
        };
        assert_eq!(told(Reach::Near("Tidy my dock")), (true, false, 1));
        assert_eq!(told(Reach::Near("put ZOOM first")), (true, true, 0));
        assert_eq!(told(Reach::All), (true, true, 0));
    }

    #[test]
    fn a_new_arrangement_adds_groups_and_keeps_what_was_not_mentioned() {
        assert_eq!(
            after(json!({ "say": "ok", "dock": [
                { "id": "a1" }, { "id": "separator" }, { "id": "p3", "name": "Office", "items": ["p5", "p4"] },
                { "id": "new", "name": "Play", "items": ["p2", "a2", "p6"] } ] })),
            "Chrome Spotify | Office(Excel Word) Play(Steam Zoom notes)"
        );
        // Only one thing said: the rest does not move.
        assert_eq!(
            after(json!({ "say": "ok", "dock": [{ "id": "p3", "name": null, "items": ["p2"] }] })),
            "Chrome Work(Steam Word Excel) notes"
        );
        // Out of its group; the group goes when it is left empty.
        assert_eq!(
            after(json!({ "say": "ok", "dock": [{ "id": "p1" }, { "id": "p4" }, { "id": "p5" }] })),
            "Chrome Steam notes Word Excel"
        );
    }

    #[test]
    fn only_what_is_said_disappears_and_inventions_do_not_get_in() {
        assert_eq!(
            after(json!({ "say": "ok", "remove": ["p2", "p5"] })),
            "Chrome Work(Word) notes"
        );
        assert_eq!(
            after(json!({ "say": "ok", "dock": null, "remove": null })),
            "Chrome Steam Work(Word Excel) notes"
        );
        assert_eq!(
            after(json!({ "say": "ok", "dock": [
                { "id": "p99" }, { "id": "C:/evil.exe" }, { "id": "p1" }, { "id": "p1" },
                { "id": "new", "name": "Empty", "items": ["p99", "p3"] } ] })),
            "Chrome Steam Work(Word Excel) notes"
        );
        assert!(read("Sorry, no.").is_none());
        assert!(read("Sorry, {no}.").is_none());
        assert!(read("```json\n{\"say\":\"hi\"}\n```").is_some());
    }

    #[test]
    fn what_models_write_in_their_own_way_is_understood() {
        // Only ids, things as objects, a group that says nothing of being new.
        assert_eq!(
            after(
                json!({ "dock": ["p2", { "name": "Mix", "items": [{ "id": "p1" }, "p6"] }, { "kind": "separator" }] })
            ),
            "Steam Work(Word Excel) Mix(Chrome notes)"
        );
        let thought = "<think>{maybe} so {\"id\": \"p1\"}</think> Here: {\"do\": \"tidy\", \"say\": \"ok\"} Done!";
        let reply = read(thought).unwrap();
        assert_eq!(reply.deeds().collect::<Vec<_>>(), [Deed::Tidy]);
        let marked = read(r#"{"say": "**One**\n\n `two`"}"#).unwrap();
        assert_eq!(marked.say(), "One\ntwo");
        let both = json!({ "do": ["tidy", "fix", "dance"], "dock": ["p1"] }).to_string();
        let both: Vec<Deed> = read(&both).unwrap().deeds().collect();
        assert_eq!(both, [Deed::Fix], "its own order is not undone");
    }

    #[test]
    fn what_it_says_is_heard_while_it_is_written() {
        let whole = r#"{"say": "Año \"nuevo\"\u00e9", "do": ["tidy"]}"#;
        assert_eq!(saying(whole).as_deref(), Some("Año \"nuevo\"é"));
        let mut last = String::new();
        for (at, _) in whole.char_indices() {
            if let Some(said) = saying(&whole[..at]) {
                assert!(said.starts_with(&last), "{said} after {last}");
                last = said;
            }
        }
        assert_eq!(last, "Año \"nuevo\"é");
        assert_eq!(saying(r#"{"do": []"#), None);
    }

    #[test]
    fn widgets_can_be_added_and_what_is_wrong_is_told() {
        let board = board();
        assert!(board.widgets().to_string().contains("w:weather"));
        assert!(
            !board.widgets().to_string().contains("w:notes"),
            "it is there"
        );
        assert_eq!(board.describe()[2]["items"][1]["missing"], true);
        let now = board.build(&read(r#"{"dock": ["p1", "w:weather", "w:nothing"]}"#).unwrap());
        let kinds: Vec<_> = now.iter().map(|pin| pin.widget.as_deref()).collect();
        assert_eq!(kinds, [None, None, None, Some("notes"), Some("weather")]);
    }

    #[test]
    fn no_answer_however_wild_loses_or_doubles_anything() {
        let pins: Vec<PinnedApp> = serde_json::from_value(json!([
            { "id": "1", "kind": "app", "name": "One", "path": "C:/1.exe" },
            { "id": "2", "kind": "group", "name": "Two", "children": [
                { "id": "3", "kind": "app", "name": "Three", "path": "C:/3.exe" },
                { "id": "4", "kind": "widget", "name": "", "widget": "notes", "style": { "text": "mine" } }] },
            { "id": "5", "kind": "separator", "name": "" },
            { "id": "6", "kind": "folder", "name": "Six", "path": "C:/6" }
        ]))
        .unwrap();
        let known = super::super::tidy::Known::default();
        let board = Board::new(&pins, &Shelf::default(), &[], &known, Reach::All);
        let ids = [
            "p1",
            "p2",
            "p3",
            "p4",
            "p5",
            "p6",
            "p7",
            "new",
            "separator",
            "w:clock",
            "w:none",
            "a1",
            "",
            "p2",
        ];
        let mut seed = 11_u64;
        let mut roll = |most: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % most
        };
        for turn in 0..4_000 {
            let mut dock = Vec::new();
            for _ in 0..roll(12) {
                let id = ids[roll(ids.len())];
                let mut place = json!({ "id": id });
                if roll(2) == 0 {
                    let many = roll(5);
                    place["items"] = (0..many)
                        .map(|_| Value::from(ids[roll(ids.len())]))
                        .collect();
                }
                dock.push(place);
            }
            let gone = ids[roll(ids.len())];
            let text = json!({ "say": "x", "dock": dock, "remove": [gone] }).to_string();
            let built = board.build(&read(&text).unwrap());
            let mut there = HashSet::new();
            for pin in built
                .iter()
                .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
            {
                assert!(
                    there.insert(pin.id.clone()),
                    "{turn}: {} twice in {text}",
                    pin.id
                );
            }
            for (id, pin) in &board.pins {
                let may_go = id == gone || matches!(pin.kind.as_str(), "separator" | "group");
                // What is in a group that is taken off goes with it, if it is said nowhere.
                let with = board.inside.get(id).is_some_and(|group| group == gone);
                assert!(
                    may_go || with || there.contains(&pin.id),
                    "{turn}: {id} lost in {text}"
                );
            }
        }
        // Hundreds of lines, and of new things.
        let lines = vec![json!({ "id": "separator" }); 300];
        let all = board.build(&read(&json!({ "dock": lines }).to_string()).unwrap());
        assert!(all.iter().filter(|pin| pin.kind == "separator").count() <= 2);
    }

    #[test]
    fn settings_stay_within_what_settings_offers() {
        let reply = read(
            &json!({ "say": "", "settings": { "iconSize": 500, "theme": "dark", "edge": "middle",
                "spacing": 6, "magnification": null, "hotkey": "Ctrl+Q", "launcherHotkey": "x" } })
            .to_string(),
        )
        .unwrap();
        let now = json!({ "iconSize": 48, "theme": "light", "spacing": 6 });
        assert_eq!(
            Value::from(reply.settings(&now)),
            json!({ "iconSize": 80, "theme": "dark" })
        );
        let reply = read(
            &json!({ "settings": { "accent": "#FF8800", "surfaceColor": "red", "notchLive": { "film": "off", "song": "loud" },
                "notchLive.timer": true, "captureVisible": true, "clipboardPersist": true, "assistantGlobal": true } })
            .to_string(),
        )
        .unwrap();
        let now = json!({ "colorSource": "windows", "notchLive": { "timer": true } });
        assert_eq!(
            Value::from(reply.settings(&now)),
            json!({ "accent": "#ff8800", "colorSource": "custom", "notchLive.film": "off" }),
            "what is private is not its business"
        );
    }

    #[test]
    fn no_plan_can_end_the_dock() {
        let plan = r#"{"say":"Hola \u00e9 \"x\"","moves":[{"id":"a","to":"b"}],"settings":{"iconSize":40},"acts":[{"act":"task","text":"x"}]}"#;
        crate::util::batter::texts(&[plan], |text| {
            saying(text);
            read(text);
        });
    }
}
