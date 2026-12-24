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
}

fn id_of(value: &Value) -> Option<String> {
    let id = value.as_str().or_else(|| value["id"].as_str())?;
    Some(id.trim().to_string())
}
fn ids(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(id_of).collect()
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
    const FIELDS: [&str; 5] = ["say", "do", "dock", "remove", "settings"];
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
    })
}

fn number(value: &Value, least: i64, most: i64) -> Option<Value> {
    let value = value.as_f64().filter(|n| n.is_finite())?.round() as i64;
    Some(value.clamp(least, most).into())
}
fn one_of(value: &Value, known: &[&str]) -> Option<Value> {
    known.contains(&value.as_str()?).then(|| value.clone())
}
/// The settings it may propose, and only with values Settings itself offers.
fn setting(key: &str, value: &Value) -> Option<Value> {
    match key {
        "notchPosition" => one_of(value, &["start", "center", "end"]),
        "theme" => one_of(value, &["system", "light", "dark"]),
        "edge" => one_of(value, &["bottom", "top", "left", "right"]),
        "autoHideMode" => one_of(value, &["off", "smart", "edge"]),
        "iconSize" => number(value, 28, 80),
        "spacing" => number(value, 0, 20),
        "cornerRadius" => number(value, 0, 24),
        "magnification" | "showLabels" | "showIndicators" | "hideInFullscreen" => {
            value.as_bool().map(|_| value.clone())
        }
        _ => None,
    }
}
const SETTINGS: [&str; 11] = [
    "theme",
    "edge",
    "autoHideMode",
    "iconSize",
    "spacing",
    "cornerRadius",
    "magnification",
    "showLabels",
    "showIndicators",
    "hideInFullscreen",
    "notchPosition",
];
/// Every widget there is: the ones that are not on the dock can be added.
const WIDGETS: [&str; 18] = [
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
];

pub(super) fn settings_now(config: &Value) -> Value {
    SETTINGS
        .iter()
        .map(|key| (key.to_string(), config[*key].clone()))
        .collect::<Map<_, _>>()
        .into()
}

impl Reply {
    pub(super) fn say(&self) -> String {
        self.say.trim().chars().take(600).collect()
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
        self.settings
            .iter()
            .filter_map(|(key, value)| Some((key.clone(), setting(key, value)?)))
            .filter(|(key, value)| config.get(key) != Some(value))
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
}

fn can_be_grouped(pin: &PinnedApp) -> bool {
    matches!(pin.kind.as_str(), "app" | "widget" | "folder" | "action")
}

impl Board {
    pub(super) fn new(
        pins: &[PinnedApp],
        shelf: &Shelf,
        unused: &[(String, u32)],
        (missing, twice): (&HashSet<String>, &HashSet<String>),
        reach: Reach,
    ) -> Self {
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

    /// "w:weather"… for the widgets that are not on the dock.
    pub(super) fn widgets(&self) -> Value {
        let there = |kind: &str| {
            let mut all = self.pins.iter();
            all.any(|(_, pin)| pin.widget.as_deref() == Some(kind))
        };
        let new = WIDGETS.iter().filter(|kind| !there(kind));
        new.map(|kind| Value::from(format!("w:{kind}"))).collect()
    }

    /// The real pin an id stands for, once.
    fn take(&self, id: &str, taken: &mut HashSet<String>) -> Option<PinnedApp> {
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
        bar.into_iter().map(|(_, pin)| pin).collect()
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
        };
        let shelf = Shelf {
            apps: vec![
                app("Zoom", "C:/secret/zoom.exe", None),
                app("Chrome", "C:/secret/chrome.exe", Some(1)),
                app("Spotify", "C:/spotify.exe", Some(0)),
            ],
            keys: HashMap::from([("C:/secret/chrome.exe".into(), "C:/secret/chrome.exe".into())]),
        };
        let marks = (&HashSet::from(["5".into()]), &HashSet::new());
        Board::new(&pins(), &shelf, &[("2".into(), 40)], marks, reach)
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
            json!({ "id": "p1", "kind": "app", "name": "Chrome", "rank": 2 })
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
            "Steam Work(Word Excel) Mix(Chrome notes) |"
        );
        let thought = "<think>{maybe} so {\"id\": \"p1\"}</think> Here: {\"do\": \"tidy\", \"say\": \"ok\"} Done!";
        let reply = read(thought).unwrap();
        assert_eq!(reply.deeds().collect::<Vec<_>>(), [Deed::Tidy]);
        let both = json!({ "do": ["tidy", "fix", "dance"], "dock": ["p1"] }).to_string();
        let both: Vec<Deed> = read(&both).unwrap().deeds().collect();
        assert_eq!(both, [Deed::Fix], "its own order is not undone");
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
    }
}
