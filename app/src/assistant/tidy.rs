//! What Booki does with a dock by itself, on this PC and at once: put it in
//! order, group it, mend it, add what is used and take off what is not. The
//! buttons of the Assistant do this, and so does a model when it is asked to.
use crate::config::PinnedApp;
use crate::programs::file_name;
use std::collections::{HashMap, HashSet};

/// With more apps than these in a row, the ones used less go into groups.
const MANY: usize = 8;
/// And these stay at hand.
const AT_HAND: usize = 5;
const NEW: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Deed {
    Tidy,
    Group,
    Fix,
    Used,
    Unused,
}
impl Deed {
    pub(super) fn of(name: &str) -> Option<Self> {
        Some(match name {
            "tidy" => Self::Tidy,
            "group" => Self::Group,
            "fix" => Self::Fix,
            "used" => Self::Used,
            "unused" => Self::Unused,
            _ => return None,
        })
    }
}

/// What is known of this PC and of how it is used.
#[derive(Default)]
pub(super) struct Known {
    /// What each path of the dock starts.
    pub keys: HashMap<String, String>,
    /// By what they start, the most used being 0.
    pub ranks: HashMap<String, usize>,
    /// Pins whose program or folder is not there any more.
    pub missing: HashSet<String>,
    /// Pins nobody opens.
    pub unused: HashSet<String>,
    /// Apps used a lot that are not on the dock: name and path.
    pub add: Vec<(String, String)>,
}
impl Known {
    fn key(&self, pin: &PinnedApp) -> String {
        let known = self.keys.get(&pin.path).cloned();
        known.unwrap_or_else(|| pin.path.replace('/', "\\").to_lowercase())
    }
    fn rank(&self, pin: &PinnedApp) -> usize {
        let key = self.key(pin);
        self.ranks.get(&key).copied().unwrap_or(usize::MAX)
    }
}

/// What an app is for, by the words of its name and of its file.
const KINDS: [(&str, &[&str]); 9] = [
    (
        "games",
        &[
            "steam",
            "epic games",
            "epicgameslauncher",
            "ea app",
            "ubisoft connect",
            "battle net",
            "riot client",
            "gog galaxy",
            "playnite",
            "minecraft",
            "roblox",
            "xbox",
            "heroic",
            "geforce now",
            "league of legends",
            "valorant",
            "itch",
        ],
    ),
    (
        "ai",
        &[
            "claude",
            "chatgpt",
            "codex",
            "opencode",
            "hermes",
            "copilot",
            "perplexity",
            "gemini",
            "lm studio",
            "ollama",
            "grok",
            "jan",
        ],
    ),
    (
        "code",
        &[
            "code",
            "visual studio",
            "devenv",
            "cursor",
            "windsurf",
            "zed",
            "intellij",
            "idea64",
            "pycharm",
            "webstorm",
            "rider",
            "goland",
            "clion",
            "phpstorm",
            "android studio",
            "sublime text",
            "notepad++",
            "github desktop",
            "githubdesktop",
            "gitkraken",
            "docker",
            "postman",
            "insomnia",
            "dbeaver",
            "tableplus",
            "terminal",
            "windowsterminal",
            "wezterm",
            "alacritty",
            "warp",
            "powershell",
            "godot",
            "fork",
        ],
    ),
    (
        "chat",
        &[
            "whatsapp",
            "telegram",
            "discord",
            "slack",
            "teams",
            "signal",
            "zoom",
            "skype",
            "messenger",
            "thunderbird",
            "outlook",
            "olk",
            "mail",
            "correo",
            "beeper",
            "element",
            "viber",
            "wechat",
        ],
    ),
    (
        "web",
        &[
            "chrome",
            "edge",
            "msedge",
            "firefox",
            "brave",
            "opera",
            "vivaldi",
            "zen",
            "arc",
            "librewolf",
            "floorp",
            "helium",
            "thorium",
            "chromium",
            "tor browser",
        ],
    ),
    (
        "make",
        &[
            "photoshop",
            "illustrator",
            "indesign",
            "lightroom",
            "premiere",
            "after effects",
            "afterfx",
            "figma",
            "canva",
            "blender",
            "gimp",
            "krita",
            "inkscape",
            "affinity",
            "davinci resolve",
            "resolve",
            "obs",
            "obs64",
            "obs studio",
            "capcut",
            "audacity",
            "ableton",
            "fl studio",
            "fl64",
            "reaper",
            "paint",
            "mspaint",
            "unity",
            "unreal",
            "sketchup",
            "autocad",
            "clipchamp",
        ],
    ),
    (
        "media",
        &[
            "spotify",
            "vlc",
            "apple music",
            "applemusic",
            "itunes",
            "cider",
            "tidal",
            "deezer",
            "foobar2000",
            "musicbee",
            "winamp",
            "mpv",
            "plex",
            "jellyfin",
            "stremio",
            "netflix",
            "prime video",
            "primevideo",
            "youtube",
            "youtube music",
            "kodi",
            "twitch",
        ],
    ),
    (
        "work",
        &[
            "word",
            "winword",
            "excel",
            "powerpoint",
            "powerpnt",
            "onenote",
            "notion",
            "obsidian",
            "evernote",
            "todoist",
            "acrobat",
            "sumatrapdf",
            "libreoffice",
            "soffice",
            "trello",
            "asana",
            "linear",
            "clickup",
            "anytype",
            "logseq",
            "onedrive",
            "calendar",
        ],
    ),
    (
        "tools",
        &[
            "notepad",
            "calculator",
            "calc",
            "taskmgr",
            "task manager",
            "regedit",
            "registry editor",
            "control",
            "character map",
            "charmap",
            "everything",
            "7zfm",
            "7 zip",
            "winrar",
            "powertoys",
            "sharex",
            "snippingtool",
            "hwinfo64",
            "cpu z",
            "msiafterburner",
            "bitwarden",
            "1password",
            "keepass",
            "keepassxc",
            "nordvpn",
            "protonvpn",
            "mstsc",
            "remote desktop connection",
            "cleanmgr",
            "eventvwr",
        ],
    ),
];
/// Where the shops keep their games.
const GAMES: [&str; 6] = [
    "\\steamapps\\",
    "steam://rungameid",
    "\\epic games\\",
    "\\gog galaxy\\games\\",
    "\\riot games\\",
    "\\xboxgames\\",
];

/// Its words, with one space at each side of every one.
fn spaced(text: &str) -> String {
    let words = text.to_lowercase();
    let words = words.split(|c: char| !c.is_alphanumeric() && c != '+');
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    format!(" {} ", words.join(" "))
}

/// None when it cannot be told.
pub(super) fn kind_of(pin: &PinnedApp) -> Option<&'static str> {
    if pin.kind != "app" {
        return None;
    }
    let path = pin.path.replace('/', "\\").to_lowercase();
    if GAMES.iter().any(|place| path.contains(place)) {
        return Some("games");
    }
    let (name, file) = (spaced(&pin.name), spaced(file_name(&pin.path)));
    let says = |word: &&str| -> bool {
        let word = format!(" {word} ");
        name.contains(&word) || file.contains(&word)
    };
    let kind = KINDS.iter().find(|(_, words)| words.iter().any(says));
    kind.map(|(kind, _)| *kind)
}

/// What a group is about, when most of it is the same.
fn about(group: &PinnedApp) -> Option<&'static str> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for kind in group.children.iter().filter_map(kind_of) {
        *count.entry(kind).or_default() += 1;
    }
    let (kind, many) = count.into_iter().max_by_key(|(_, many)| *many)?;
    let apps = group.children.iter().filter(|pin| pin.kind == "app");
    let known = KINDS.iter().find(|(name, _)| *name == kind)?.0;
    (many * 2 > apps.count()).then_some(known)
}

/// No line at an end nor beside another one.
fn mend_lines(pins: &mut Vec<PinnedApp>) {
    let mut line = true;
    pins.retain(|pin| {
        let had = std::mem::replace(&mut line, pin.kind == "separator");
        !(had && line)
    });
    if pins.last().is_some_and(|pin| pin.kind == "separator") {
        pins.pop();
    }
}

/// The ones that open the same as another one. What is on the bar stays
/// before what is in a group.
pub(super) fn twice(pins: &[PinnedApp], known: &Known) -> HashSet<String> {
    let mut seen = HashSet::new();
    let bar = pins.iter().filter(|pin| pin.kind != "group");
    let inside = pins.iter().flat_map(|pin| &pin.children);
    bar.chain(inside)
        .filter(|pin| matches!(pin.kind.as_str(), "app" | "folder") && !pin.path.is_empty())
        .filter(|pin| !seen.insert((known.key(pin), pin.args.clone())))
        .map(|pin| pin.id.clone())
        .collect()
}

/// Take these away. A group that is left with nothing goes too.
fn without(pins: &mut Vec<PinnedApp>, gone: &HashSet<String>) {
    pins.retain_mut(|pin| {
        let had = !pin.children.is_empty();
        pin.children.retain(|child| !gone.contains(&child.id));
        !(gone.contains(&pin.id) || (had && pin.children.is_empty()))
    });
}

/// Put the apps that are loose with others of their kind.
fn group(pins: &mut Vec<PinnedApp>, stay: &HashSet<String>, name: &dyn Fn(&str) -> String) {
    let loose = |pin: &PinnedApp| kind_of(pin).filter(|_| !stay.contains(&pin.id));
    for (kind, _) in KINDS {
        let some: Vec<usize> = (0..pins.len())
            .filter(|at| loose(&pins[*at]) == Some(kind))
            .collect();
        let home = pins
            .iter()
            .position(|pin| pin.kind == "group" && about(pin) == Some(kind));
        let Some(&first) = some.first().filter(|_| home.is_some() || some.len() > 1) else {
            continue;
        };
        let ids: HashSet<String> = some.iter().map(|at| pins[*at].id.clone()).collect();
        let (mut apps, mut rest) = (Vec::new(), Vec::new());
        for pin in pins.drain(..) {
            if ids.contains(&pin.id) {
                apps.push(pin);
            } else {
                rest.push(pin);
            }
        }
        *pins = rest;
        let home = pins
            .iter_mut()
            .find(|pin| pin.kind == "group" && about(pin) == Some(kind));
        if let Some(home) = home {
            home.children.extend(apps);
        } else {
            let new = PinnedApp {
                id: super::plan::fresh(),
                kind: "group".into(),
                name: name(kind),
                children: apps,
                ..Default::default()
            };
            pins.insert(first.min(pins.len()), new);
        }
    }
}

fn tidy(pins: &mut Vec<PinnedApp>, known: &Known, name: &dyn Fn(&str) -> String) {
    let gone = twice(pins, known);
    without(pins, &gone);
    // The line there was is the line there will be: a dock in order stays.
    let line = pins.iter().find(|pin| pin.kind == "separator").cloned();
    pins.retain(|pin| pin.kind != "separator");
    let mut apps: Vec<PinnedApp> = Vec::new();
    let (mut groups, mut folders, mut rest, mut last) = (vec![], vec![], vec![], vec![]);
    for pin in pins.drain(..) {
        match pin.kind.as_str() {
            "app" => apps.push(pin),
            "group" => groups.push(pin),
            "folder" => folders.push(pin),
            "trash" => last.push(pin),
            _ => rest.push(pin),
        }
    }
    let place = |pin: &PinnedApp| {
        let kind = kind_of(pin);
        KINDS.iter().position(|(name, _)| kind == Some(*name))
    };
    if apps.iter().any(|pin| known.rank(pin) < usize::MAX) {
        apps.sort_by_key(|pin| known.rank(pin));
    } else {
        // Nobody knows what is used: those alike go together.
        apps.sort_by_key(|pin| place(pin).unwrap_or(KINDS.len()));
    }
    let stay: HashSet<String> = if apps.len() > MANY {
        let first = apps.iter().take(AT_HAND);
        first.map(|pin| pin.id.clone()).collect()
    } else {
        apps.iter().map(|pin| pin.id.clone()).collect()
    };
    apps.extend(groups);
    group(&mut apps, &stay, name);
    // The apps, and after them the groups.
    apps.sort_by_key(|pin| pin.kind == "group");
    apps.extend(folders);
    if !apps.is_empty() && !rest.is_empty() {
        apps.push(line.unwrap_or_else(|| PinnedApp {
            id: super::plan::fresh(),
            kind: "separator".into(),
            ..Default::default()
        }));
    }
    apps.extend(rest);
    apps.extend(last);
    *pins = apps;
}

fn fix(pins: &mut Vec<PinnedApp>, known: &Known) {
    let mut gone = twice(pins, known);
    gone.extend(known.missing.iter().cloned());
    without(pins, &gone);
    // A group of one is that one, with a click more.
    for pin in pins.iter_mut() {
        if pin.kind == "group" && pin.children.len() == 1 {
            *pin = pin.children.remove(0);
        }
    }
    mend_lines(pins);
}

/// The dock as it would be after this.
pub(super) fn after(
    deed: Deed,
    pins: &[PinnedApp],
    known: &Known,
    name: &dyn Fn(&str) -> String,
) -> Vec<PinnedApp> {
    let mut pins = pins.to_vec();
    match deed {
        Deed::Tidy => tidy(&mut pins, known, name),
        Deed::Group => {
            group(&mut pins, &HashSet::new(), name);
            mend_lines(&mut pins);
        }
        Deed::Fix => fix(&mut pins, known),
        Deed::Used => {
            let all = pins
                .iter()
                .flat_map(|pin| std::iter::once(pin).chain(&pin.children));
            let there: HashSet<String> = all.map(|pin| known.key(pin)).collect();
            let new = known.add.iter().map(|(name, path)| PinnedApp {
                id: super::plan::fresh(),
                kind: "app".into(),
                name: name.clone(),
                path: path.clone(),
                ..Default::default()
            });
            let new: Vec<PinnedApp> = new
                .filter(|pin| !there.contains(&known.key(pin)))
                .take(NEW)
                .collect();
            let at = pins.iter().rposition(|pin| pin.kind == "app");
            let at = at.map_or(0, |at| at + 1);
            pins.splice(at..at, new);
        }
        Deed::Unused => {
            without(&mut pins, &known.unused);
            mend_lines(&mut pins);
        }
    }
    pins
}

/// Whether something would leave the dock for good: that is asked before. What
/// was there twice is still there once.
pub(super) fn takes_away(before: &[PinnedApp], now: &[PinnedApp]) -> bool {
    fn all(pins: &[PinnedApp]) -> impl Iterator<Item = &PinnedApp> {
        pins.iter()
            .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
    }
    let ids: HashSet<&str> = all(now).map(|pin| pin.id.as_str()).collect();
    let gone = all(before).filter(|pin| !ids.contains(pin.id.as_str()));
    let mut gone = gone.filter(|pin| !matches!(pin.kind.as_str(), "separator" | "group"));
    let place = |pin: &PinnedApp| pin.path.replace('/', "\\").to_lowercase();
    gone.any(|pin| pin.path.is_empty() || !all(now).any(|one| place(one) == place(pin)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn app(id: &str, path: &str) -> PinnedApp {
        serde_json::from_value(json!({ "id": id, "name": id, "path": path })).unwrap()
    }
    fn of(kind: &str, id: &str, children: Vec<PinnedApp>) -> PinnedApp {
        PinnedApp {
            id: id.into(),
            kind: kind.into(),
            name: id.into(),
            children,
            ..Default::default()
        }
    }
    fn shape(pins: &[PinnedApp]) -> String {
        let one = |pin: &PinnedApp| match pin.kind.as_str() {
            "separator" => "|".to_string(),
            "group" => format!("{}({})", pin.name, shape(&pin.children)),
            _ => pin.name.clone(),
        };
        pins.iter().map(one).collect::<Vec<_>>().join(" ")
    }
    fn done(deed: Deed, pins: &[PinnedApp], known: &Known) -> String {
        shape(&after(deed, pins, known, &str::to_string))
    }
    fn used(names: &[&str]) -> Known {
        let ranks = names.iter().enumerate();
        Known {
            ranks: ranks.map(|(at, path)| (path.to_lowercase(), at)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn an_app_is_told_by_the_words_of_its_name_or_file() {
        for (name, path, kind) in [
            ("Google Chrome", "C:\\x\\chrome.exe", Some("web")),
            ("Visual Studio Code", "C:\\x\\Code.exe", Some("code")),
            ("Mi correo", "C:\\x\\olk.exe", Some("chat")),
            (
                "Hades",
                "D:\\SteamLibrary\\steamapps\\common\\Hades\\Hades.exe",
                Some("games"),
            ),
            (
                "Spotify",
                "shell:AppsFolder\\SpotifyAB.SpotifyMusic_zpd!Spotify",
                Some("media"),
            ),
            ("Arcade", "C:\\x\\arcade.exe", None),
        ] {
            let mut pin = app("1", path);
            pin.name = name.into();
            assert_eq!(kind_of(&pin), kind, "{name}");
        }
    }

    #[test]
    fn tidying_puts_the_most_used_first_and_the_widgets_apart() {
        let pins = [
            of("widget", "clock", vec![]),
            app("Word", "word.exe"),
            of("separator", "s", vec![]),
            of("trash", "bin", vec![]),
            app("Chrome", "chrome.exe"),
            of("folder", "Docs", vec![]),
            app("Again", "CHROME.exe"),
        ];
        let known = used(&["chrome.exe", "word.exe"]);
        assert_eq!(
            done(Deed::Tidy, &pins, &known),
            "Chrome Word Docs | clock bin"
        );
        let once = after(Deed::Tidy, &pins, &known, &str::to_string);
        assert_eq!(
            done(Deed::Tidy, &once, &known),
            shape(&once),
            "and it stays"
        );
        let ids = |pins: &[PinnedApp]| pins.iter().map(|pin| pin.id.clone()).collect::<Vec<_>>();
        let again = after(Deed::Tidy, &once, &known, &str::to_string);
        assert_eq!(ids(&again), ids(&once), "not a thing is another one");
        assert!(!takes_away(&pins, &once), "it was there twice");
        assert_eq!(done(Deed::Tidy, &[], &known), "");
    }

    #[test]
    fn a_long_dock_keeps_the_most_used_at_hand_and_groups_the_rest() {
        let names = [
            "Chrome", "Word", "Discord", "Spotify", "Code", "Excel", "Slack", "Notion", "Foo",
            "Telegram",
        ];
        let pins: Vec<PinnedApp> = names.iter().map(|name| app(name, name)).collect();
        assert_eq!(
            done(Deed::Tidy, &pins, &used(&names)),
            "Chrome Word Discord Spotify Code Foo work(Excel Notion) chat(Slack Telegram)"
        );
    }

    #[test]
    fn grouping_uses_the_groups_there_are_and_leaves_the_odd_ones() {
        let pins = [
            app("Chrome", "chrome.exe"),
            app("Slack", "slack.exe"),
            app("Foo", "foo.exe"),
            of("group", "Friends", vec![app("Discord", "discord.exe")]),
            app("Word", "word.exe"),
            app("Excel", "excel.exe"),
        ];
        assert_eq!(
            done(Deed::Group, &pins, &Known::default()),
            "Chrome Foo Friends(Discord Slack) work(Word Excel)"
        );
    }

    #[test]
    fn mending_takes_off_what_is_gone_or_twice_and_the_lines_left_over() {
        let pins = [
            of("separator", "s1", vec![]),
            app("Chrome", "chrome.exe"),
            app("Gone", "gone.exe"),
            of("separator", "s2", vec![]),
            of("separator", "s3", vec![]),
            of(
                "group",
                "One",
                vec![app("Word", "word.exe"), app("Copy", "chrome.exe")],
            ),
            of("group", "None", vec![app("Lost", "lost.exe")]),
            of("separator", "s4", vec![]),
        ];
        let known = Known {
            missing: ["Gone".to_string(), "Lost".to_string()].into(),
            ..Default::default()
        };
        assert_eq!(done(Deed::Fix, &pins, &known), "Chrome | Word");
        assert!(takes_away(
            &pins,
            &after(Deed::Fix, &pins, &known, &str::to_string)
        ));
        let well = [app("Chrome", "chrome.exe")];
        assert_eq!(done(Deed::Fix, &well, &known), "Chrome");
    }

    #[test]
    fn what_is_used_comes_and_what_is_not_goes() {
        let pins = [
            app("Chrome", "chrome.exe"),
            app("Old", "old.exe"),
            of("widget", "clock", vec![]),
        ];
        let known = Known {
            unused: ["Old".to_string()].into(),
            add: vec![
                ("Chrome".into(), "chrome.exe".into()),
                ("Figma".into(), "figma.exe".into()),
            ],
            ..Default::default()
        };
        assert_eq!(done(Deed::Used, &pins, &known), "Chrome Old Figma clock");
        assert_eq!(done(Deed::Unused, &pins, &known), "Chrome clock");
    }
}
