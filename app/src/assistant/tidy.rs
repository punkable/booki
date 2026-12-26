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
const ALWAYS: usize = 3;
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
#[derive(Default, Clone)]
pub(super) struct Known {
    /// What each path of the dock starts.
    pub keys: HashMap<String, String>,
    /// By what they start, the most used being 0.
    pub ranks: HashMap<String, usize>,
    /// Pins whose program or folder is not there any more.
    pub missing: HashSet<String>,
    /// Pins nobody opens.
    pub unused: HashSet<String>,
    /// What a model said that some of them are, by what they start.
    pub kinds: HashMap<String, String>,
    /// Apps used a lot that are not on the dock: name and path.
    pub add: Vec<(String, String)>,
}
impl Known {
    pub(super) fn key(&self, pin: &PinnedApp) -> String {
        let known = self.keys.get(&pin.path).cloned();
        known.unwrap_or_else(|| pin.path.replace('/', "\\").to_lowercase())
    }
    /// What an app is for: as it was learned, or by its name.
    pub(super) fn kind(&self, pin: &PinnedApp) -> Option<&'static str> {
        let learned = self.kinds.get(&self.key(pin)).filter(|_| pin.kind == "app");
        let learned = learned.and_then(|kind| kind_named(kind));
        learned.or_else(|| told_by_name(pin))
    }
    fn rank(&self, pin: &PinnedApp) -> usize {
        let key = self.key(pin);
        self.ranks.get(&key).copied().unwrap_or(usize::MAX)
    }
}

/// What an app is for, by the words of its name and of its file. The first
/// that fits counts.
const KINDS: [(&str, &str); 9] = [
    (
        "games",
        "steam|epic games|epicgameslauncher|ea app|ea desktop|ubisoft connect|\
         battle net|riot client|gog galaxy|playnite|minecraft|roblox|xbox|heroic|\
         geforce now|league of legends|valorant|itch|fortnite|rockstar games launcher|\
         genshin impact|prism launcher|curseforge|modrinth|moonlight|parsec|retroarch|\
         dolphin emulator|ryujinx|pcsx2|osu|hydra launcher|lively gaming",
    ),
    (
        "ai",
        "claude|chatgpt|codex|opencode|hermes|copilot|perplexity|gemini|lm studio|\
         ollama|grok|jan|mistral|le chat|deepseek|msty|cherry studio|chatbox|comfyui|\
         open webui|antigravity|manus|poe",
    ),
    (
        "code",
        "code|visual studio|devenv|cursor|windsurf|zed|intellij|idea64|pycharm|\
         webstorm|rider|goland|clion|phpstorm|datagrip|rustrover|android studio|\
         sublime text|notepad++|github desktop|githubdesktop|gitkraken|sourcetree|\
         docker|podman|postman|insomnia|bruno|dbeaver|tableplus|terminal|\
         windowsterminal|wezterm|alacritty|warp|tabby|powershell|godot|fork|filezilla|\
         winscp|putty|termius|wsl|ubuntu|arduino|neovim|vim|mobaxterm|kiro|trae",
    ),
    (
        "chat",
        "whatsapp|telegram|discord|slack|teams|signal|zoom|skype|messenger|thunderbird|\
         outlook|olk|mail|correo|beeper|element|viber|wechat|line|spark|mailbird|\
         google meet|webex|guilded|vesktop|ferdium|rambox|superhuman|proton mail|franz",
    ),
    (
        "web",
        "chrome|edge|msedge|firefox|brave|opera|vivaldi|zen|arc|librewolf|floorp|\
         helium|thorium|chromium|tor browser|duckduckgo|waterfox|comet|dia|navegador",
    ),
    (
        "make",
        "photoshop|illustrator|indesign|lightroom|premiere|premiere pro|after effects|\
         afterfx|media encoder|audition|adobe express|figma|canva|blender|gimp|krita|\
         inkscape|affinity|affinity designer|affinity photo|davinci resolve|resolve|\
         obs|obs64|obs studio|streamlabs|capcut|audacity|ableton|ableton live|\
         fl studio|fl64|reaper|cubase|bitwig|paint|mspaint|unity|unity hub|unreal|\
         unreal engine|sketchup|autocad|fusion|freecad|solidworks|cinema 4d|maya|\
         zbrush|houdini|substance|clipchamp|handbrake|shotcut|kdenlive|pixelmator|\
         procreate|aseprite|bambu studio|prusaslicer|cura|screen studio|camtasia|\
         photos|fotos",
    ),
    (
        "media",
        "spotify|vlc|apple music|applemusic|itunes|cider|tidal|deezer|qobuz|foobar2000|\
         musicbee|winamp|aimp|mpv|mpc hc|potplayer|plex|plexamp|jellyfin|emby|stremio|\
         netflix|prime video|primevideo|disney|hbo max|max|crunchyroll|youtube|\
         youtube music|kodi|twitch|soundcloud|amazon music|audible|pocket casts|\
         media player|reproductor multimedia|movies tv|peliculas y tv|mubi|nuclear|\
         feishin|strawberry|iina",
    ),
    (
        "work",
        "word|winword|excel|powerpoint|powerpnt|onenote|access|publisher|visio|project|\
         notion|notion calendar|obsidian|evernote|todoist|ticktick|acrobat|\
         adobe acrobat|foxit|sumatrapdf|pdf24|libreoffice|soffice|onlyoffice|\
         wps office|trello|asana|linear|clickup|monday|jira|anytype|logseq|craft|\
         joplin|standard notes|onedrive|dropbox|google drive|calendar|calendario|\
         microsoft to do|sticky notes|notas rapidas|grammarly|deepl|zotero|calibre|\
         kindle",
    ),
    (
        "tools",
        "notepad|bloc de notas|calculator|calculadora|calc|taskmgr|task manager|\
         administrador de tareas|regedit|registry editor|control|control panel|\
         panel de control|settings|configuracion|character map|charmap|everything|7zfm|\
         7 zip|winrar|nanazip|peazip|bandizip|powertoys|sharex|snippingtool|recortes|\
         lightshot|greenshot|hwinfo64|hwinfo|cpu z|gpu z|hwmonitor|crystaldiskinfo|\
         crystaldiskmark|msiafterburner|msi afterburner|fan control|openrgb|signalrgb|\
         bitwarden|1password|keepass|keepassxc|lastpass|proton pass|dashlane|nordvpn|\
         protonvpn|proton vpn|expressvpn|surfshark|mullvad|tailscale|wireguard|\
         cloudflare warp|mstsc|remote desktop connection|anydesk|teamviewer|rustdesk|\
         cleanmgr|eventvwr|nvidia|nvidia app|nvidia broadcast|nvidia control panel|\
         geforce experience|amd software|radeon software|intel graphics|armoury crate|\
         dragon center|msi center|icue|razer synapse|logi options|logi options plus|\
         logitech g hub|lghub|steelseries gg|elgato|stream deck|wave link|voicemeeter|\
         equalizer apo|peace|sonar|realtek|blip|localsend|quick share|phone link|\
         enlace movil|intel unison|syncthing|qbittorrent|utorrent|transmission|\
         jdownloader|free download manager|internet download manager|ccleaner|\
         revo uninstaller|wiztree|treesize|windirstat|rufus|balenaetcher|ventoy|\
         virtualbox|vmware|wallpaper engine|lively wallpaper|rainmeter|windhawk|\
         translucenttb|flow launcher|raycast|autohotkey|ditto|hex|handy|wispr flow|\
         superwhisper|voicemod|malwarebytes|winget|unigetui|microsoft store",
    ),
];
/// What goes together when there is too little of each, and what both are.
const KIN: [(&str, &str, &str); 3] = [
    ("media", "games", "fun"),
    ("ai", "code", "code"),
    ("chat", "work", "work"),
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

/// What most of a group is for, by the names of what it holds.
pub(super) fn mostly(group: &PinnedApp) -> Option<&'static str> {
    let kinds = group.children.iter().filter_map(told_by_name);
    let mut many: HashMap<&'static str, usize> = HashMap::new();
    kinds.for_each(|kind| *many.entry(kind).or_default() += 1);
    let most = many
        .into_iter()
        .max_by_key(|(kind, count)| (*count, *kind))?;
    Some(most.0)
}

/// One of the kinds there are, by its name.
pub(super) fn kind_named(name: &str) -> Option<&'static str> {
    let kind = KINDS.iter().find(|(kind, _)| *kind == name)?;
    Some(kind.0)
}

/// None when it cannot be told.
fn told_by_name(pin: &PinnedApp) -> Option<&'static str> {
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
    let kind = KINDS
        .iter()
        .find(|(_, words)| words.split('|').any(|word| says(&word)));
    kind.map(|(kind, _)| *kind)
}

/// What a group is about, when most of it is the same.
fn about(group: &PinnedApp, known: &Known) -> Option<&'static str> {
    let mut count: HashMap<&'static str, usize> = HashMap::new();
    for kind in group.children.iter().filter_map(|pin| known.kind(pin)) {
        *count.entry(kind).or_default() += 1;
    }
    let apps = group
        .children
        .iter()
        .filter(|pin| pin.kind == "app")
        .count();
    let most = count.iter().max_by_key(|(_, many)| **many)?;
    if most.1 * 2 > apps {
        return Some(most.0);
    }
    // Films and games are a thing of their own.
    let both = |a: &str, b: &str| {
        let of = |kind: &str| count.get(kind).copied().unwrap_or(0);
        of(a) > 0 && of(b) > 0 && (of(a) + of(b)) * 2 > apps
    };
    KIN.iter()
        .find(|(a, b, _)| both(a, b))
        .map(|(_, _, whole)| *whole)
}

/// The group of the dock an app would go in: where the person has had it, or
/// with those of its kind; never where it was taken out of.
pub(super) fn home(
    app: &PinnedApp,
    pins: &[PinnedApp],
    known: &Known,
    memory: &super::memory::Memory,
) -> Option<String> {
    let start = known.key(app);
    let groups = || pins.iter().filter(|pin| pin.kind == "group");
    let named = || memory.homes.get(&super::memory::by_name(&app.name));
    let own = memory.homes.get(&start).or_else(named);
    if let Some(home) = own.and_then(|own| groups().find(|pin| pin.name == own.group)) {
        return Some(home.id.clone());
    }
    let apart = memory.apart.get(&start);
    let left = |pin: &PinnedApp| {
        apart.is_some_and(|all| all.iter().any(|placed| placed.group == pin.name))
    };
    let kind = known.kind(app)?;
    let whole = KIN
        .iter()
        .find(|(a, b, _)| [*a, *b].contains(&kind))
        .map(|(_, _, whole)| *whole);
    let of = |kind: &str| groups().find(|pin| !left(pin) && about(pin, known) == Some(kind));
    let home = of(kind).or_else(|| of(whole?))?;
    Some(home.id.clone())
}

/// Give a title to the groups that have none, or one Booki gave when they
/// held something else. A name somebody wrote stays.
fn title(pins: &mut [PinnedApp], known: &Known, name: &dyn Fn(&str) -> String) {
    let ours: HashSet<String> = KINDS
        .iter()
        .map(|(kind, _)| name(kind))
        .chain([name("fun")])
        .collect();
    let mut taken: HashSet<String> = pins.iter().map(|pin| pin.name.clone()).collect();
    for pin in pins.iter_mut().filter(|pin| pin.kind == "group") {
        let nameless = crate::bar::tiles::unnamed(&pin.name);
        if !nameless && !ours.contains(&pin.name) {
            continue;
        }
        let Some(says) = about(pin, known).map(name) else {
            continue;
        };
        if says != pin.name && !taken.contains(&says) {
            taken.insert(says.clone());
            pin.name = says;
        }
    }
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

/// Take these out of the bar and put them in a group: one there is, or a new
/// one where the first of them was.
fn gather(
    pins: &mut Vec<PinnedApp>,
    ids: &HashSet<String>,
    home: Option<String>,
    name: impl FnOnce() -> String,
) {
    let first = pins.iter().position(|pin| ids.contains(&pin.id));
    let (apps, mut rest): (Vec<_>, Vec<_>) = pins.drain(..).partition(|pin| ids.contains(&pin.id));
    match rest.iter_mut().find(|pin| Some(&pin.id) == home.as_ref()) {
        Some(home) => home.children.extend(apps),
        None => {
            let new = PinnedApp {
                id: super::plan::fresh(),
                kind: "group".into(),
                name: name(),
                children: apps,
                ..Default::default()
            };
            rest.insert(first.unwrap_or(0).min(rest.len()), new);
        }
    }
    *pins = rest;
}

/// Put the apps that are loose with others of their kind, and those that are
/// left alone with their kin.
fn group(
    pins: &mut Vec<PinnedApp>,
    stay: &HashSet<String>,
    known: &Known,
    name: &dyn Fn(&str) -> String,
) {
    let loose = |pins: &[PinnedApp], kind: &str| -> HashSet<String> {
        let some = pins.iter().filter(|pin| !stay.contains(&pin.id));
        some.filter(|pin| known.kind(pin) == Some(kind))
            .map(|pin| pin.id.clone())
            .collect()
    };
    let home = |pins: &[PinnedApp], kind: &str| -> Option<String> {
        let mut groups = pins.iter().filter(|pin| pin.kind == "group");
        groups
            .find(|pin| about(pin, known) == Some(kind))
            .map(|pin| pin.id.clone())
    };
    for (kind, _) in KINDS {
        let (ids, there) = (loose(pins, kind), home(pins, kind));
        if ids.len() > 1 || (there.is_some() && !ids.is_empty()) {
            gather(pins, &ids, there, || name(kind));
        }
    }
    for (a, b, whole) in KIN {
        let mut ids = loose(pins, a);
        ids.extend(loose(pins, b));
        if ids.is_empty() {
            continue;
        }
        let there = home(pins, whole)
            .or_else(|| home(pins, a))
            .or_else(|| home(pins, b));
        if ids.len() > 1 || there.is_some() {
            gather(pins, &ids, there, || name(whole));
        }
    }
    title(pins, known, name);
}

fn tidy(pins: &mut Vec<PinnedApp>, known: &Known, name: &dyn Fn(&str) -> String) {
    let gone = twice(pins, known);
    without(pins, &gone);
    // The lines there were are the lines there will be: a dock that is in
    // order stays as it is.
    let mut lines = pins.iter().filter(|pin| pin.kind == "separator").cloned();
    let mut lines: Vec<PinnedApp> = lines.by_ref().take(2).collect();
    lines.reverse();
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
        let kind = known.kind(pin);
        KINDS.iter().position(|(name, _)| kind == Some(*name))
    };
    if apps.iter().any(|pin| known.rank(pin) < usize::MAX) {
        apps.sort_by_key(|pin| known.rank(pin));
    } else {
        // Nobody knows what is used: those alike go together.
        apps.sort_by_key(|pin| place(pin).unwrap_or(KINDS.len()));
    }
    let stay: HashSet<String> = if apps.len() > MANY {
        // The first ones are always at hand; the next, unless something of
        // theirs would be left alone without them.
        let mate = |at: usize| {
            let kind = known.kind(&apps[at]);
            let beyond = apps.iter().skip(AT_HAND);
            kind.is_some() && beyond.filter(|pin| known.kind(pin) == kind).count() == 1
        };
        let first = (0..AT_HAND).filter(|at| *at < ALWAYS || !mate(*at));
        first.map(|at| apps[at].id.clone()).collect()
    } else {
        apps.iter().map(|pin| pin.id.clone()).collect()
    };
    apps.extend(groups);
    group(&mut apps, &stay, known, name);
    // The apps, a line, the groups and folders, a line, and the widgets.
    let (mut held, loose): (Vec<_>, Vec<_>) = apps.into_iter().partition(|pin| pin.kind == "group");
    held.extend(folders);
    let mut line = || {
        lines.pop().unwrap_or_else(|| PinnedApp {
            id: super::plan::fresh(),
            kind: "separator".into(),
            ..Default::default()
        })
    };
    let mut all: Vec<PinnedApp> = Vec::new();
    for part in [loose, held, rest] {
        if !all.is_empty() && !part.is_empty() {
            all.push(line());
        }
        all.extend(part);
    }
    all.extend(last);
    *pins = all;
}

fn fix(pins: &mut Vec<PinnedApp>, known: &Known, name: &dyn Fn(&str) -> String) {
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
    title(pins, known, name);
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
            group(&mut pins, &HashSet::new(), known, name);
            mend_lines(&mut pins);
        }
        Deed::Fix => fix(&mut pins, known, name),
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
            ("Stremio", "C:\\x\\stremio-shell-ng.exe", Some("media")),
            (
                "NVIDIA Broadcast",
                "C:\\x\\NVIDIA Broadcast.exe",
                Some("tools"),
            ),
            ("Blip", "C:\\x\\Blip.exe", Some("tools")),
            ("Arcade", "C:\\x\\arcade.exe", None),
        ] {
            let mut pin = app("1", path);
            pin.name = name.into();
            assert_eq!(Known::default().kind(&pin), kind, "{name}");
        }
    }

    #[test]
    fn no_deed_loses_or_doubles_anything_whatever_the_dock() {
        const NAMES: [&str; 14] = [
            "Chrome", "Spotify", "Stremio", "Hades", "Word", "Excel", "Slack", "Discord", "Cider",
            "Paint", "What", "Blip", "OBS", "Steam",
        ];
        let mut seed = 3_u64;
        let mut roll = |most: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % most
        };
        let ids = |pins: &[PinnedApp]| {
            let each = pins
                .iter()
                .flat_map(|pin| std::iter::once(pin).chain(&pin.children));
            let mut all: Vec<String> = each
                .filter(|pin| !matches!(pin.kind.as_str(), "separator" | "group"))
                .map(|pin| pin.id.clone())
                .collect();
            all.sort();
            all
        };
        for turn in 0..250 {
            let mut next = 0;
            let mut one = |roll: &mut dyn FnMut(usize) -> usize| {
                next += 1;
                let id = format!("i{next}");
                match roll(8) {
                    0 => of("separator", &id, vec![]),
                    1 => of("widget", &id, vec![]),
                    2 => of("folder", &id, vec![]),
                    _ => {
                        let name = NAMES[roll(NAMES.len())];
                        let mut pin = app(&id, &format!("C:/{name}{}.exe", roll(3)));
                        pin.name = name.into();
                        pin
                    }
                }
            };
            let mut bar = Vec::new();
            for nth in 0..roll(26) {
                if roll(7) == 0 {
                    let inside = (0..roll(6)).map(|_| one(&mut roll));
                    let inside: Vec<_> = inside.filter(|pin| pin.kind != "separator").collect();
                    bar.push(of("group", &format!("g{nth}"), inside));
                } else {
                    bar.push(one(&mut roll));
                }
            }
            let mut known = used(&["C:/Chrome0.exe", "C:/Slack1.exe", "C:/Hades2.exe"]);
            if roll(2) == 0 {
                known.missing = ids(&bar).into_iter().step_by(5).collect();
            }
            let was = ids(&bar);
            for deed in [Deed::Tidy, Deed::Group, Deed::Fix, Deed::Unused, Deed::Used] {
                let done = after(deed, &bar, &known, &str::to_string);
                let is = ids(&done);
                let mut once = is.clone();
                once.dedup();
                assert_eq!(once, is, "{turn} {deed:?}: something is twice");
                match deed {
                    Deed::Tidy | Deed::Group | Deed::Used => {
                        // One that is there twice stays once.
                        let same = twice(&bar, &known);
                        let mut stays = was.iter().filter(|id| !same.contains(*id));
                        let all = stays.all(|id| is.contains(id));
                        assert!(
                            all,
                            "{turn} {deed:?} lost something: {} -> {}",
                            shape(&bar),
                            shape(&done)
                        );
                    }
                    _ => assert!(is.iter().all(|id| was.contains(id)), "{turn} {deed:?}"),
                }
                let empty = |pin: &PinnedApp| pin.kind == "group" && pin.children.is_empty();
                assert!(
                    done.iter().filter(|pin| empty(pin)).count()
                        <= bar.iter().filter(|pin| empty(pin)).count()
                );
            }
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
            "Chrome Word | Docs | clock bin"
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
            "Chrome Word Discord Spotify Code Foo | work(Excel Notion) chat(Slack Telegram)"
        );
        // One alone beyond the first takes its mate with it.
        let names = [
            "Chrome", "Word", "Code", "Cider", "Foo", "Excel", "Notion", "Stremio", "Bar",
        ];
        let pins: Vec<PinnedApp> = names.iter().map(|name| app(name, name)).collect();
        assert_eq!(
            done(Deed::Tidy, &pins, &used(&names)),
            "Chrome Word Code Foo Bar | media(Cider Stremio) work(Excel Notion)"
        );
    }

    #[test]
    fn a_new_app_goes_where_the_person_would_put_it() {
        use crate::assistant::memory::{Memory, Placed};
        let app = |name: &str| PinnedApp {
            id: name.into(),
            kind: "app".into(),
            name: name.into(),
            path: format!("C:/{name}.exe"),
            ..Default::default()
        };
        let group = |name: &str, all: &[&str]| PinnedApp {
            id: name.into(),
            kind: "group".into(),
            name: name.into(),
            children: all.iter().map(|name| app(name)).collect(),
            ..Default::default()
        };
        let pins = [
            group("Mine", &["Claude", "ChatGPT"]),
            group("Ocio", &["Steam", "Spotify"]),
            group("Web", &["Firefox"]),
        ];
        let known = Known::default();
        let mut memory = Memory::default();
        let goes = |name: &str, memory: &Memory| home(&app(name), &pins, &known, memory);
        assert_eq!(goes("Codex", &memory).as_deref(), Some("Mine"));
        assert_eq!(
            goes("VLC", &memory).as_deref(),
            Some("Ocio"),
            "kin of its own"
        );
        assert_eq!(goes("Word", &memory), None, "nobody like it");
        let placed = |app: &str, group: &str| Placed {
            app: app.into(),
            group: group.into(),
        };
        let key = |name: &str| known.key(&app(name));
        memory
            .apart
            .insert(key("Codex"), vec![placed("Codex", "Mine")]);
        assert_eq!(goes("Codex", &memory), None, "it was taken out of there");
        memory.homes.insert(key("Word"), placed("Word", "Web"));
        assert_eq!(
            goes("Word", &memory).as_deref(),
            Some("Web"),
            "it was there"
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
    fn those_left_alone_go_with_their_kin_and_groups_get_a_title() {
        let pins = [
            app("Stremio", "stremio.exe"),
            app("Steam", "steam.exe"),
            app("Zzz", "zzz.exe"),
        ];
        let known = Known::default();
        assert_eq!(done(Deed::Group, &pins, &known), "fun(Stremio Steam) Zzz");
        // What a model said of it counts.
        let known = Known {
            kinds: [("zzz.exe".to_string(), "games".to_string())].into(),
            ..Default::default()
        };
        assert_eq!(done(Deed::Group, &pins, &known), "games(Steam Zzz Stremio)");
        let two = |id| vec![app(id, "word.exe"), app("Excel", "excel.exe")];
        let mut groups = [
            of("group", "media", two("a")),
            of("group", "Mine", two("b")),
            of("group", "", two("c")),
        ];
        title(&mut groups, &Known::default(), &str::to_string);
        let names: Vec<&str> = groups.iter().map(|pin| pin.name.as_str()).collect();
        assert_eq!(names, ["work", "Mine", ""], "not two with the same one");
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
