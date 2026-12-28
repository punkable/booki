//! Booki in a file, to have it on another PC: no account, no cloud, and nobody
//! in between. Every PC has other programs in other places, so what is carried
//! is not where they are but which they are: there, each one is looked for
//! among those of that PC, and those that are not there are said by their name.
//! With a password the file is shut with it (Argon2id and AES-256-GCM), and
//! without it nobody opens it, not even Booki.
use crate::assistant::memory::Memory;
use crate::config::{Config, PinnedApp};
use crate::programs::{file_name, package_id};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

const KIND: &str = "booki-carry";
/// The second has whole copies too.
const VERSION: u32 = 2;
/// How much work a password is: 64 MB, three times over. A file asks for its
/// own, within what a PC can do.
const WORK: (u32, u32) = (64 * 1024, 3);
const MOST_WORK: (u32, u32) = (512 * 1024, 12);

/// How it looks and behaves. By name, so nothing of this PC goes along that
/// was not thought of: no path, no screen, no folder, no consent and no key.
const LOOK: [&str; 48] = [
    "accent",
    "animations",
    "appTiles",
    "autoHide",
    "autoHideDelay",
    "autoHideMode",
    "colorSource",
    "compact",
    "cornerRadius",
    "edge",
    "edgeGap",
    "focusIfRunning",
    "groupLook",
    "groupOpens",
    "hideInFullscreen",
    "hotkey",
    "hotkeyModifier",
    "iconSize",
    "language",
    "launcherHotkey",
    "looks",
    "magnification",
    "magnifyStyle",
    "materialStrength",
    "notchAgents",
    "notchLive",
    "gestures",
    "notchMode",
    "notchMusic",
    "notchPosition",
    "notchTrigger",
    "notchVisibility",
    "notices",
    "overflowMode",
    "positionHotkeys",
    "reduceTransparency",
    "revealDelay",
    "showIndicators",
    "showLabels",
    "spacing",
    "springs",
    "suggestNext",
    "surfaceColor",
    "surfaceStyle",
    "surfaceTint",
    "taskbarFollow",
    "theme",
    "zoom",
];
/// What somebody wrote in a widget.
const WRITTEN: [&str; 3] = ["note", "notes", "tasks"];

/// What goes, or what is taken of what came.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Parts {
    pub look: bool,
    pub dock: bool,
    pub notes: bool,
    pub memory: bool,
}

/// Something of the dock, wherever it is.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
struct Thing {
    kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
    /// A Store app by its id, a program by its file, a page by its address and
    /// a folder everybody has by its name.
    #[serde(skip_serializing_if = "String::is_empty")]
    store: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    file: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    web: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    folder: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    widget: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    action: Option<String>,
    /// Only one of the library: a picture is a file of the other PC.
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    style: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    has: Vec<Thing>,
}

/// An app of this PC, to tell which one of those that came it is.
pub(crate) struct Here {
    pub name: String,
    pub path: String,
    /// The file it starts, without where it is.
    pub file: String,
}

/// What a file has, as it would be here.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Came {
    pub look: Option<Map<String, Value>>,
    pub dock: Option<Vec<PinnedApp>>,
    /// Something was written in its widgets.
    pub notes: bool,
    pub memory: Option<Memory>,
    /// How many programs it has, and those that are not here with their group.
    pub apps: usize,
    pub missing: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Why {
    NotOurs,
    /// Made by a later version.
    Newer,
    Password,
    Wrong,
}

fn plain(name: &str) -> String {
    let letters = name.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// Portable docks include only the public origin. Paths can themselves be invitations.
fn portable_site(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    crate::favicon::public_host(&host).then(|| format!("{scheme}://{host}/"))
}

fn thing(
    pin: &PinnedApp,
    notes: bool,
    protected: bool,
    target: &dyn Fn(&str) -> String,
    known: &dyn Fn(&str) -> Option<&'static str>,
) -> Option<Thing> {
    let mut one = Thing {
        kind: pin.kind.clone(),
        name: pin.name.clone(),
        action: pin.action.clone(),
        widget: pin.widget.clone().unwrap_or_default(),
        icon: pin.icon.clone().filter(|icon| icon.starts_with("lib:")),
        style: pin.style.clone(),
        has: pin
            .children
            .iter()
            .filter_map(|child| thing(child, notes, protected, target, known))
            .collect(),
        ..Default::default()
    };
    if !notes {
        if let Some(style) = one.style.as_mut().and_then(Value::as_object_mut) {
            style.retain(|key, _| !WRITTEN.contains(&key.as_str()));
        }
    }
    match pin.kind.as_str() {
        "app" if pin.path.to_lowercase().starts_with("http") => {
            if protected {
                one.web = pin.path.clone();
            } else {
                one.web = portable_site(&pin.path)?;
                one.name = one
                    .web
                    .split("://")
                    .nth(1)?
                    .trim_end_matches('/')
                    .to_string();
            }
        }
        "app" => match package_id(&pin.path) {
            Some(id) => one.store = id.to_string(),
            None => one.file = file_name(&target(&pin.path)).to_lowercase(),
        },
        "folder" => one.folder = known(&pin.path).unwrap_or_default().to_string(),
        _ => {}
    }
    Some(one)
}

/// All that goes, said without this PC.
pub(crate) fn pack(
    cfg: &Config,
    memory: &Memory,
    parts: Parts,
    protected: bool,
    target: &dyn Fn(&str) -> String,
    known: &dyn Fn(&str) -> Option<&'static str>,
) -> Value {
    let mut body = Map::new();
    if parts.look {
        let all = serde_json::to_value(cfg).unwrap_or_default();
        let look = LOOK.iter().map(|key| (key.to_string(), all[*key].clone()));
        body.insert("look".into(), Value::Object(look.collect()));
    }
    if parts.dock {
        let dock = cfg.pinned.iter();
        let dock: Vec<Thing> = dock
            .filter_map(|pin| thing(pin, parts.notes, protected, target, known))
            .collect();
        body.insert("dock".into(), json!(dock));
    }
    if parts.memory {
        body.insert("memory".into(), json!(memory.to_carry()));
    }
    Value::Object(body)
}

fn find<'a>(one: &Thing, here: &'a [Here]) -> Option<&'a Here> {
    let package = |id: &str| id.split('!').next().unwrap_or(id).to_lowercase();
    if !one.store.is_empty() {
        let wanted = package(&one.store);
        let same = |app: &&Here| package_id(&app.path).is_some_and(|id| package(id) == wanted);
        if let Some(app) = here.iter().find(same) {
            return Some(app);
        }
    }
    let name = plain(&one.name);
    let named = |app: &&Here| !name.is_empty() && plain(&app.name) == name;
    // Many programs share a file ("launcher.exe"): then the name decides.
    let filed = |app: &&Here| !one.file.is_empty() && app.file.eq_ignore_ascii_case(&one.file);
    let both = here.iter().find(|app| filed(app) && named(app));
    let mut alike = here.iter().filter(filed);
    let only = alike.next().filter(|_| alike.next().is_none());
    both.or(only).or_else(|| here.iter().find(named))
}

struct Meets<'a> {
    here: &'a [Here],
    folder: &'a dyn Fn(&str) -> Option<String>,
    apps: usize,
    missing: Vec<(String, String)>,
    notes: bool,
}
impl Meets<'_> {
    fn pin(&mut self, one: Thing, group: &str) -> Option<PinnedApp> {
        let mut pin = PinnedApp {
            id: crate::bar::fresh_id(),
            kind: one.kind.clone(),
            name: one.name.clone(),
            action: one.action.clone(),
            widget: Some(one.widget.clone()).filter(|widget| !widget.is_empty()),
            icon: one.icon.clone().filter(|icon| icon.starts_with("lib:")),
            style: one.style.clone().filter(Value::is_object),
            ..Default::default()
        };
        let wrote = |key: &&str| match &one.style {
            Some(style) => match &style[*key] {
                Value::String(text) => !text.trim().is_empty(),
                Value::Array(all) => !all.is_empty(),
                _ => false,
            },
            None => false,
        };
        self.notes |= WRITTEN.iter().any(wrote);
        match one.kind.as_str() {
            "app" => {
                self.apps += 1;
                // An address is one, and not something else that opens.
                if !one.web.is_empty() {
                    pin.path = crate::bar::web_address(&one.web)?;
                } else if let Some(app) = find(&one, self.here) {
                    pin.path.clone_from(&app.path);
                } else {
                    self.missing.push((one.name, group.to_string()));
                    return None;
                }
            }
            "folder" => match (self.folder)(&one.folder) {
                Some(path) => pin.path = path,
                None => {
                    self.missing.push((one.name, group.to_string()));
                    return None;
                }
            },
            "group" => {
                let had = one.has.len();
                let all = one.has.into_iter().filter(|child| child.kind != "group");
                pin.children = all.filter_map(|child| self.pin(child, &one.name)).collect();
                // With none of what it had it would be an empty box.
                if had > 0 && pin.children.is_empty() {
                    return None;
                }
            }
            "widget" if !one.widget.is_empty() => {}
            "separator" | "trash" | "action" => {}
            _ => return None,
        }
        Some(pin)
    }
}

/// What came, as it would be on this PC.
pub(crate) fn unpack(body: &Value, here: &[Here], folder: &dyn Fn(&str) -> Option<String>) -> Came {
    let mut meets = Meets {
        here,
        folder,
        apps: 0,
        missing: Vec::new(),
        notes: false,
    };
    let things: Option<Vec<Thing>> = serde_json::from_value(body["dock"].clone()).ok();
    let dock = things.map(|all| {
        let pins = all.into_iter().take(500);
        let mut pins: Vec<PinnedApp> = pins.filter_map(|one| meets.pin(one, "")).collect();
        // Where something is not here there may be two lines together.
        let mut line = true;
        pins.retain(|pin| {
            let had = std::mem::replace(&mut line, pin.kind == "separator");
            !(had && line)
        });
        if pins.last().is_some_and(|pin| pin.kind == "separator") {
            pins.pop();
        }
        pins
    });
    let look = body["look"].as_object().map(|all| {
        let known = all
            .iter()
            .filter(|(key, value)| LOOK.contains(&key.as_str()) && !value.is_null());
        known
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    });
    Came {
        look,
        dock,
        notes: meets.notes,
        memory: serde_json::from_value(body["memory"].clone()).ok(),
        apps: meets.apps,
        missing: meets.missing,
    }
}

/// These settings with what was taken of what came. The rest stays as it is.
pub(crate) fn wear(live: &Config, came: &Came, parts: Parts) -> Result<Config, String> {
    let mut all = serde_json::to_value(live).map_err(|e| e.to_string())?;
    if let Some(look) = came.look.as_ref().filter(|_| parts.look) {
        for (key, value) in look {
            all[key] = value.clone();
        }
    }
    let mut next: Config = serde_json::from_value(all).map_err(|e| e.to_string())?;
    // As it was called in a file of before 2.4.
    if next.magnify_style == "off" {
        next.magnification = false;
        next.magnify_style = "smooth".into();
    }
    if let Some(dock) = came.dock.as_ref().filter(|_| parts.dock) {
        next.pinned = dock.clone();
        if !parts.notes {
            for pin in &mut next.pinned {
                pin.children.iter_mut().for_each(unwrite);
                unwrite(pin);
            }
        }
    }
    Ok(next)
}
fn unwrite(pin: &mut PinnedApp) {
    if let Some(style) = pin.style.as_mut().and_then(Value::as_object_mut) {
        style.retain(|key, _| !WRITTEN.contains(&key.as_str()));
    }
}

fn key_of(password: &str, salt: &[u8], (memory, times): (u32, u32)) -> Option<Key<Aes256Gcm>> {
    let how = argon2::Params::new(memory, times, 1, Some(32)).ok()?;
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, how);
    let mut key = zeroize::Zeroizing::new([0_u8; 32]);
    argon
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .ok()?;
    Some(*Key::<Aes256Gcm>::from_slice(key.as_ref()))
}

/// A password already worked into its key, for what is written again and
/// again: the password itself is kept nowhere.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Lock {
    salt: Vec<u8>,
    key: [u8; 32],
}
impl Lock {
    pub(crate) fn new(password: &str, salt: [u8; 16]) -> Option<Self> {
        let key = key_of(password, &salt, WORK).filter(|_| !password.is_empty())?;
        let salt = salt.to_vec();
        Some(Self {
            salt,
            key: key.into(),
        })
    }
    /// Whether a file was shut with this very one.
    pub(crate) fn shut(&self, file: &[u8]) -> bool {
        let file: Value = serde_json::from_slice(file).unwrap_or_default();
        let salt = file["lock"]["salt"].as_str();
        salt.is_some_and(|salt| salt == STANDARD.encode(&self.salt))
    }
}

fn shut(file: &mut Value, body: &Value, lock: &Lock, once: &[u8]) -> Result<(), String> {
    let open = serde_json::to_vec(body).map_err(|e| e.to_string())?;
    let shut = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&lock.key))
        .encrypt(
            Nonce::from_slice(once),
            Payload {
                msg: &open,
                aad: KIND.as_bytes(),
            },
        )
        .map_err(|_| "it could not be encrypted")?;
    file["lock"] = json!({
        "how": "argon2id aes-256-gcm",
        "salt": STANDARD.encode(&lock.salt),
        "once": STANDARD.encode(once),
        "memory": WORK.0,
        "times": WORK.1,
    });
    file["shut"] = STANDARD.encode(shut).into();
    Ok(())
}
fn blank(version: u32) -> Value {
    json!({ "kind": KIND, "version": version, "made": env!("CARGO_PKG_VERSION") })
}

/// The file: read by anybody without a password, and by nobody without it.
/// `chance` is new each time.
pub(crate) fn write(body: &Value, password: &str, chance: [u8; 28]) -> Result<Vec<u8>, String> {
    let mut file = blank(1);
    if password.is_empty() {
        file["body"] = body.clone();
        return serde_json::to_vec_pretty(&file).map_err(|e| e.to_string());
    }
    let (salt, once) = chance.split_at(16);
    let salt = salt.try_into().map_err(|_| "no chance")?;
    let lock = Lock::new(password, salt).ok_or("the password could not be used")?;
    shut(&mut file, body, &lock, once)?;
    serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())
}

/// The automatic copy: every setting, always shut. `once` is new each time.
pub(crate) fn copy(cfg: &Config, lock: &Lock, once: [u8; 12]) -> Result<Vec<u8>, String> {
    let mut file = blank(2);
    shut(&mut file, &json!({ "copy": cfg }), lock, &once)?;
    serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())
}

pub(crate) fn read(file: &[u8], password: &str) -> Result<Value, Why> {
    open(file, |salt, work| {
        if password.is_empty() {
            return Err(Why::Password);
        }
        key_of(password, salt, work).ok_or(Why::NotOurs)
    })
}
/// One of these copies, opened with what this PC keeps.
pub(crate) fn read_kept(file: &[u8], lock: &Lock) -> Result<Value, Why> {
    open(file, |salt, _| {
        let ours = salt == lock.salt.as_slice();
        let key = || *Key::<Aes256Gcm>::from_slice(&lock.key);
        ours.then(key).ok_or(Why::Password)
    })
}

fn open(
    file: &[u8],
    key: impl Fn(&[u8], (u32, u32)) -> Result<Key<Aes256Gcm>, Why>,
) -> Result<Value, Why> {
    let file: Value = serde_json::from_slice(file).map_err(|_| Why::NotOurs)?;
    if file["kind"] != KIND {
        return Err(Why::NotOurs);
    }
    if file["version"]
        .as_u64()
        .is_none_or(|it| it > VERSION.into())
    {
        return Err(Why::Newer);
    }
    let lock = &file["lock"];
    if lock.is_null() {
        let body = file["body"].as_object().cloned();
        return body.map(Value::Object).ok_or(Why::NotOurs);
    }
    let bytes = |value: &Value| STANDARD.decode(value.as_str().unwrap_or_default()).ok();
    let number = |key: &str| lock[key].as_u64().and_then(|n| u32::try_from(n).ok());
    let work = (number("memory"), number("times"));
    let (Some(memory), Some(times)) = work else {
        return Err(Why::NotOurs);
    };
    let (Some(salt), Some(once), Some(shut)) = (
        bytes(&lock["salt"]),
        bytes(&lock["once"]),
        bytes(&file["shut"]),
    ) else {
        return Err(Why::NotOurs);
    };
    // Nobody makes a PC work for hours with a file.
    if memory > MOST_WORK.0 || times > MOST_WORK.1 || once.len() != 12 || salt.len() < 8 {
        return Err(Why::NotOurs);
    }
    let open = Aes256Gcm::new(&key(&salt, (memory, times))?)
        .decrypt(
            Nonce::from_slice(&once),
            Payload {
                msg: &shut,
                aad: KIND.as_bytes(),
            },
        )
        .map_err(|_| Why::Wrong)?;
    serde_json::from_slice(&open).map_err(|_| Why::NotOurs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Parts = Parts {
        look: true,
        dock: true,
        notes: true,
        memory: true,
    };

    fn mine() -> Config {
        let app = |name: &str, path: &str| json!({ "id": name, "kind": "app", "name": name, "path": path });
        let mut cfg = serde_json::to_value(Config::default()).unwrap();
        cfg["theme"] = "dark".into();
        cfg["iconSize"] = 52.into();
        cfg["backupFolder"] = "C:/Homes/someone/OneDrive".into();
        cfg["pinned"] = json!([
            { "id": "g", "kind": "group", "name": "Mine", "path": "", "children": [
                app("Chat", "shell:AppsFolder\\Maker.Chat_abc!App"),
                app("Editor", "C:/Homes/someone/AppData/Local/Editor/editor.exe"),
                app("Rare", "D:/Old/rare.exe"),
            ]},
            { "id": "s", "kind": "separator", "name": "", "path": "" },
            app("Lost", "D:/Old/lost.exe"),
            { "id": "s2", "kind": "separator", "name": "", "path": "" },
            app("News", "https://news.example.com/"),
            { "id": "d", "kind": "folder", "name": "Papers", "path": "C:/Homes/someone/Documents" },
            { "id": "n", "kind": "widget", "name": "", "path": "", "widget": "notes",
              "style": { "color": "#ffffff", "notes": [{ "text": "a secret of mine" }] } },
        ]);
        serde_json::from_value(cfg).unwrap()
    }
    fn packed(parts: Parts) -> Value {
        let known = |path: &str| path.ends_with("Documents").then_some("documents");
        pack(
            &mine(),
            &Memory::default(),
            parts,
            false,
            &|path| path.to_string(),
            &known,
        )
    }
    fn there() -> Vec<Here> {
        let one = |name: &str, path: &str| Here {
            name: name.into(),
            path: path.into(),
            file: file_name(path).into(),
        };
        vec![
            one("Chat", "shell:AppsFolder\\Maker.Chat_abc!App"),
            one("Editor", "C:/Program Files/Editor/Editor.exe"),
        ]
    }

    #[test]
    fn nothing_of_this_pc_goes_along() {
        assert_eq!(
            portable_site("https://site.org/invite/demo?q=demo#demo").as_deref(),
            Some("https://site.org/")
        );
        assert_eq!(portable_site("https://office.lan/private"), None);
        let text = packed(ALL).to_string();
        for never in [
            "someone",
            "C:/",
            "D:/",
            "OneDrive",
            "backupFolder",
            "pluginTerms",
            "monitor",
        ] {
            assert!(!text.contains(never), "{never}: {text}");
        }
        assert!(text.contains("a secret of mine"));
        let less = Parts {
            notes: false,
            ..ALL
        };
        assert!(
            !packed(less).to_string().contains("secret"),
            "unless it is asked for"
        );
    }

    #[test]
    fn another_pc_has_what_it_has_and_says_what_it_has_not() {
        let folder = |name: &str| (name == "documents").then(|| "E:/Docs".to_string());
        let came = unpack(&packed(ALL), &there(), &folder);
        let dock = came.dock.clone().unwrap();
        let says: Vec<(&str, &str)> = dock.iter().map(|pin| (&*pin.kind, &*pin.path)).collect();
        assert_eq!(
            says,
            [
                ("group", ""),
                ("separator", ""),
                ("app", "https://news.example.com/"),
                ("folder", "E:/Docs"),
                ("widget", ""),
            ],
            "and one line where there were two"
        );
        let held: Vec<&str> = dock[0].children.iter().map(|pin| &*pin.path).collect();
        assert_eq!(
            held,
            [
                "shell:AppsFolder\\Maker.Chat_abc!App",
                "C:/Program Files/Editor/Editor.exe"
            ]
        );
        assert_eq!(came.apps, 5);
        let missing = [("Rare", "Mine"), ("Lost", "")];
        assert_eq!(
            came.missing,
            missing.map(|(a, b)| (a.to_string(), b.to_string()))
        );
        assert!(came.notes);
        let live = Config::default();
        let next = wear(&live, &came, ALL).unwrap();
        assert_eq!((next.theme.as_str(), next.icon_size), ("dark", 52));
        assert_eq!(next.pinned.len(), 5);
        let only = Parts {
            dock: false,
            notes: false,
            ..ALL
        };
        assert!(wear(&live, &came, only).unwrap().pinned.is_empty());
        let less = wear(
            &live,
            &came,
            Parts {
                notes: false,
                ..ALL
            },
        )
        .unwrap();
        assert!(!serde_json::to_string(&less).unwrap().contains("secret"));
    }

    #[test]
    fn a_program_is_told_by_its_file_and_by_its_name_when_many_share_it() {
        let one = |name: &str, path: &str| Here {
            name: name.into(),
            path: path.into(),
            file: file_name(path).into(),
        };
        let here = [
            one("First game", "C:/a/launcher.exe"),
            one("Second game", "C:/b/launcher.exe"),
            one("Browser", "C:/c/chrome.exe"),
        ];
        let find = |name: &str, file: &str| {
            let thing = Thing {
                name: name.into(),
                file: file.into(),
                ..Default::default()
            };
            super::find(&thing, &here).map(|app| app.path.clone())
        };
        assert_eq!(
            find("Second game", "launcher.exe").as_deref(),
            Some("C:/b/launcher.exe")
        );
        assert_eq!(find("Third game", "launcher.exe"), None);
        assert_eq!(
            find("My browser", "chrome.exe").as_deref(),
            Some("C:/c/chrome.exe")
        );
        assert_eq!(
            find("Browser", "other.exe").as_deref(),
            Some("C:/c/chrome.exe")
        );
    }

    #[test]
    fn with_a_password_only_who_has_it_opens_it() {
        let body = packed(ALL);
        let open = write(&body, "", [7; 28]).unwrap();
        assert_eq!(read(&open, "").unwrap(), body);
        let shut = write(&body, "correct horse", [7; 28]).unwrap();
        let text = String::from_utf8_lossy(&shut).to_string();
        assert!(!text.contains("secret") && !text.contains("Chat"));
        assert_eq!(read(&shut, ""), Err(Why::Password));
        assert_eq!(read(&shut, "wrong horse"), Err(Why::Wrong));
        assert_eq!(read(&shut, "correct horse").unwrap(), body);
        // One letter of it changed is not taken for good.
        let mut touched: Value = serde_json::from_slice(&shut).unwrap();
        let said = touched["shut"].as_str().unwrap().to_string();
        let other = if said.starts_with('A') { "B" } else { "A" };
        touched["shut"] = format!("{other}{}", &said[1..]).into();
        let touched = serde_json::to_vec(&touched).unwrap();
        assert_eq!(read(&touched, "correct horse"), Err(Why::Wrong));
        for (file, why) in [
            (br#"{"pinned":[]}"#.as_slice(), Why::NotOurs),
            (br#"{"kind":"booki-carry","version":9}"#, Why::Newer),
            (br#"{"kind":"booki-carry","version":1,"lock":{"memory":99999999,"times":3,"salt":"AAAAAAAAAAAAAAAA","once":"AAAAAAAAAAAAAAAA"},"shut":"AA"}"#, Why::NotOurs),
        ] {
            assert_eq!(read(file, "x"), Err(why));
        }
    }

    #[test]
    fn the_automatic_copy_is_always_shut_and_opens_here_and_elsewhere() {
        let cfg = mine();
        let lock = Lock::new("correct horse", [3; 16]).unwrap();
        assert!(Lock::new("", [3; 16]).is_none());
        let file = copy(&cfg, &lock, [5; 12]).unwrap();
        let text = String::from_utf8_lossy(&file);
        assert!(!text.contains("secret") && !text.contains("Chat"));
        let whole = json!({ "copy": cfg });
        assert_eq!(read_kept(&file, &lock).unwrap(), whole);
        assert_eq!(read(&file, "correct horse").unwrap(), whole);
        assert_eq!(read(&file, "wrong horse"), Err(Why::Wrong));
        assert!(lock.shut(&file));
        let other = Lock::new("correct horse", [4; 16]).unwrap();
        assert!(!other.shut(&file), "of another PC");
        assert_eq!(read_kept(&file, &other), Err(Why::Password));
    }

    #[test]
    fn no_file_can_end_the_dock() {
        let file = write(&serde_json::json!({ "a": 1 }), "", [7; 28]).unwrap();
        crate::util::batter::bytes(&[&file], |all| drop(read(all, "")));
    }
}
