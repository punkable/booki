//! Everything on the bar, in order, and what each thing looks like now.
use super::cards::{self, card, cells, Card, Readings, Sight, Style};
use super::layout::Length;
use super::skin::text_on;
use super::words::{Now, Words};
use crate::colour::{parse, Rgb};
use crate::config::{Config, PinnedApp};
use crate::partners::Dictation;
use std::collections::BTreeMap;

/// Where a picture comes from.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Picture {
    /// The icon Windows gives to a program, a shortcut or a folder.
    Of(String),
    /// A picture file shows itself.
    File(String),
    /// Chosen by the person, as a data address.
    Data(String),
    /// What a picture or a film looks like inside; bigger, for a gallery.
    Thumb(String, bool),
    /// One of Booki's own drawings: its name, and how it is worn.
    Drawn(String, String),
}

/// What stands in for a picture that cannot be had.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Stand {
    pub colour: Rgb,
    pub ink: Rgb,
    pub glyph: Option<&'static str>,
    pub letter: String,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Mini {
    Picture(Picture, Stand),
    /// A widget or an action: its glyph, on a little of its colour.
    Glyph(&'static str, Option<Rgb>),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Face {
    Icon(Picture, Stand),
    /// What it holds, up to four; or a glyph, or a picture, over its colour.
    Group {
        colour: Option<Rgb>,
        glyph: Option<String>,
        cover: Option<Picture>,
        minis: Vec<Mini>,
    },
    /// Settings, or dictation while it listens.
    Action {
        glyph: &'static str,
        lit: bool,
        plate: bool,
        cover: Option<Picture>,
    },
    Trash {
        full: bool,
    },
    Card(Box<Card>),
    /// An app as a card: what it plays, its windows or the day.
    Wide {
        picture: Picture,
        stand: Stand,
        title: String,
        line: String,
        playing: Option<bool>,
        /// What its buttons do, by their glyph.
        actions: Vec<&'static str>,
    },
    Line,
    /// The app that usually comes next: a guess, not a pin.
    Guess(Picture, Stand),
    /// Nothing is pinned yet.
    Welcome,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Tile {
    pub id: String,
    pub length: Length,
    pub face: Face,
    /// What it is called, and a second line about it.
    pub name: String,
    pub detail: String,
    /// Up to three windows open.
    pub running: u8,
    pub waiting: bool,
    pub count: u32,
}

impl Tile {
    /// Widgets and lines do not grow under the pointer.
    pub(crate) fn grows(&self) -> bool {
        !matches!(self.face, Face::Card(_) | Face::Wide { .. } | Face::Line)
    }
}

pub(crate) use crate::foresight::Suggestion as Guess;
pub(crate) use crate::running::Open;
pub(crate) use crate::win::WindowInfo as Window;

impl Open {
    /// The windows of a pin, the front one first; a group has its apps'.
    pub(crate) fn of(&self, pin: &PinnedApp) -> Vec<&Window> {
        let own = |id: &str| self.pins.get(id).into_iter().flatten();
        let mine: Vec<isize> = if pin.kind == "group" {
            pin.children
                .iter()
                .flat_map(|child| own(&child.id))
                .copied()
                .collect()
        } else {
            own(&pin.id).copied().collect()
        };
        self.windows
            .iter()
            .filter(|window| mine.contains(&window.hwnd))
            .collect()
    }
}

/// Everything around the pins that is on the bar too.
#[derive(Default, Clone)]
pub(crate) struct Around {
    pub readings: Readings,
    pub open: Open,
    /// Windows that ask to be looked at.
    pub attention: Vec<isize>,
    /// Notifications waiting for each pin.
    pub unread: BTreeMap<String, usize>,
    pub trash: u32,
    pub guess: Option<Guess>,
    /// What Hex is at.
    pub dictation: Dictation,
    pub turn: usize,
}

/// The families of the group palette that carry white text.
const FAMILIES: [(&str, &str); 9] = [
    ("#0078d4", "#005a9e"),
    ("#6b69d6", "#4f4ba8"),
    ("#8764b8", "#5c3f8a"),
    ("#e3008c", "#9b0062"),
    ("#e74856", "#a4262c"),
    ("#f7630c", "#b04b09"),
    ("#13a10e", "#0b6a0b"),
    ("#00b7c3", "#038387"),
    ("#c8a27c", "#8a6a4a"),
];

/// A stable colour from its name, so a row of them are different things.
pub(crate) fn stand(name: &str, path: &str, kind: &str) -> Stand {
    let name = name.trim();
    let key = match name.to_lowercase() {
        lower if !lower.is_empty() => lower,
        _ if !path.is_empty() => path.to_string(),
        _ => "?".into(),
    };
    let hash = key.chars().fold(0_i32, |hash, c| {
        hash.wrapping_mul(31).wrapping_add(c as i32)
    });
    let (colour, deep) = FAMILIES[hash.unsigned_abs() as usize % FAMILIES.len()];
    let lower = path.to_lowercase();
    let glyph = if kind == "folder" {
        Some("folder")
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        Some("globe")
    } else {
        None
    };
    Stand {
        colour: parse(colour).unwrap_or_default(),
        ink: text_on(parse(deep).unwrap_or_default()),
        glyph,
        letter: name
            .chars()
            .next()
            .map_or_else(|| "?".into(), |first| first.to_uppercase().collect()),
    }
}

fn is_picture(path: &str) -> bool {
    let path = path.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".ico"]
        .iter()
        .any(|end| path.ends_with(end))
}

/// The picture a pin was given, if any.
fn chosen(pin: &PinnedApp) -> Option<Picture> {
    let icon = pin.icon.as_deref().filter(|icon| !icon.is_empty())?;
    if let Some(drawn) = icon.strip_prefix("lib:") {
        let mut parts = drawn.split(':');
        let name = parts
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or("app");
        let worn = parts.next().unwrap_or("badge");
        return Some(Picture::Drawn(name.into(), worn.into()));
    }
    Some(if icon.starts_with("data:") {
        Picture::Data(icon.into())
    } else {
        Picture::File(icon.into())
    })
}

pub(crate) fn picture(pin: &PinnedApp) -> Picture {
    chosen(pin).unwrap_or_else(|| {
        if is_picture(&pin.path) {
            Picture::File(pin.path.clone())
        } else {
            Picture::Of(pin.path.clone())
        }
    })
}

fn action_glyph(pin: &PinnedApp) -> &'static str {
    if pin.action.as_deref() == Some("dictate") {
        "mic"
    } else {
        "settings"
    }
}

/// "Group" is what Booki writes when nobody named it: it says what it holds.
pub(crate) fn unnamed(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    ["", "grupo", "group", "groupe", "gruppe"].contains(&name.as_str())
}

pub(crate) fn name_of(pin: &PinnedApp, words: &Words) -> String {
    match pin.kind.as_str() {
        "separator" => words.get("m.separator").into(),
        "trash" => words.get("trash.name").into(),
        "widget" => words.widget(cards::widget_of(pin)).into(),
        "group" if unnamed(&pin.name) => {
            let names: Vec<String> = pin
                .children
                .iter()
                .map(|child| name_of(child, words))
                .filter(|name| !name.is_empty())
                .collect();
            match names.len() {
                0 => words.get("group.new").into(),
                1 | 2 => names.join(", "),
                n => format!("{}, {} +{}", names[0], names[1], n - 2),
            }
        }
        "action" if pin.name.is_empty() || pin.name == "Booki" => words
            .get(if action_glyph(pin) == "mic" {
                "hex.dictate"
            } else {
                "m.settings"
            })
            .into(),
        _ if !pin.name.is_empty() => pin.name.clone(),
        _ => {
            let file = pin
                .path
                .trim_end_matches(['\\', '/'])
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or("");
            let lower = file.to_lowercase();
            let bare = [".exe", ".lnk", ".bat", ".cmd"]
                .iter()
                .find(|end| lower.ends_with(*end))
                .and_then(|end| file.get(..file.len().checked_sub(end.len())?))
                .unwrap_or(file);
            if bare.is_empty() {
                words.get("m.pin").into()
            } else {
                bare.into()
            }
        }
    }
}

/// Shades of the palette before 0.86 are shown as the ones that took their
/// place.
fn group_colour(style: &Style) -> Option<Rgb> {
    const OLD: [(&str, &str); 11] = [
        ("#0a84ff", "#0078d4"),
        ("#5e5ce6", "#6b69d6"),
        ("#bf5af2", "#8764b8"),
        ("#ff375f", "#e3008c"),
        ("#ff453a", "#e74856"),
        ("#ff9f0a", "#f7630c"),
        ("#ffd60a", "#ffb900"),
        ("#30d158", "#13a10e"),
        ("#40c8e0", "#00b7c3"),
        ("#8e8e93", "#7a7574"),
        ("#3a3a3c", "#484644"),
    ];
    let saved = style.text("color").to_lowercase();
    let now = OLD
        .iter()
        .find(|(old, _)| *old == saved)
        .map_or(saved.as_str(), |(_, now)| now);
    parse(now)
}

pub(crate) fn colour_of(pin: &PinnedApp) -> Option<Rgb> {
    group_colour(&Style::of(pin))
}
/// The glyph someone gave a group.
pub(crate) fn glyph_of(pin: &PinnedApp) -> Option<String> {
    let name = format!("lib:{}", Style::of(pin).text("glyph"));
    super::words::glyph(&name).map(|_| name)
}

fn group(pin: &PinnedApp) -> Face {
    let style = Style::of(pin);
    let glyph = Some(style.text("glyph"))
        .filter(|name| super::words::glyph(&format!("lib:{name}")).is_some())
        .map(str::to_string);
    let mini = |child: &PinnedApp| match child.kind.as_str() {
        "widget" => {
            let widget = cards::widget_of(child);
            Mini::Glyph(cards::glyph_of(widget), Some(cards::accent(widget)))
        }
        "action" if child.icon.is_none() => Mini::Glyph(action_glyph(child), None),
        "trash" => Mini::Glyph("trash", None),
        _ => Mini::Picture(picture(child), stand(&child.name, &child.path, &child.kind)),
    };
    Face::Group {
        colour: group_colour(&style),
        cover: chosen(pin).filter(|_| glyph.is_none()),
        glyph,
        minis: pin.children.iter().take(4).map(mini).collect(),
    }
}

/// Why it is thought to come next.
pub(crate) fn why(guess: &Guess, words: &Words) -> String {
    match (guess.with.as_str(), guess.after.as_deref()) {
        ("headphones", _) => words.get("suggest.headphones").into(),
        ("screen", _) => words.get("suggest.screen").into(),
        (_, Some(after)) => words.with("suggest.after", "name", after),
        (_, None) => words.get("suggest.hour").into(),
    }
}

/// The apps that have something to say as a card.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum AppCard {
    Player,
    Browser,
    Calendar,
}

/// `name` where a word begins; a short one is all of the word, or "zen" would be
/// in "Frozen" and in "Zenkit".
fn begins_word(said: &str, name: &str) -> bool {
    said.match_indices(name).any(|(at, _)| {
        let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let before = said[..at].chars().next_back();
        let after = said[at + name.len()..].chars().next();
        !letter(before) && (name.len() > 5 || !letter(after))
    })
}

pub(crate) fn app_card(pin: &PinnedApp) -> Option<AppCard> {
    const PLAYERS: [&str; 16] = [
        "spotify",
        "itunes",
        "applemusic",
        "music.ui",
        "zunemusic",
        "vlc",
        "foobar",
        "tidal",
        "deezer",
        "winamp",
        "musicbee",
        "aimp",
        "amazon music",
        "amazonmusic",
        "youtube music",
        "youtubemusic",
    ];
    const BROWSERS: [&str; 10] = [
        "chrome",
        "msedge",
        "firefox",
        "brave",
        "opera",
        "vivaldi",
        "zen",
        "librewolf",
        "waterfox",
        "floorp",
    ];
    const CALENDARS: [&str; 4] = ["outlook", "olk.exe", "calendar", "thunderbird"];
    if pin.kind != "app" {
        return None;
    }
    // Its file and what it is called: the folders before it may be anybody's.
    let file = pin.path.rsplit(['\\', '/']).next().unwrap_or("");
    let said = format!("{file} {}", pin.name).to_lowercase();
    let is = |names: &[&str]| names.iter().any(|name| begins_word(&said, name));
    let kinds: [(&[&str], AppCard); 3] = [
        (&PLAYERS, AppCard::Player),
        (&BROWSERS, AppCard::Browser),
        (&CALENDARS, AppCard::Calendar),
    ];
    kinds
        .into_iter()
        .find(|(names, _)| is(names))
        .map(|(_, card)| card)
}

/// An app the person wants as a card, if it is one of those that can be:
/// a player, a browser or a calendar.
fn wide(
    pin: &PinnedApp,
    windows: &[&Window],
    around: &Around,
    now: &Now,
    words: &Words,
) -> Option<Face> {
    if Style::of(pin).text("appWidget") != "wide" {
        return None;
    }
    let card = app_card(pin)?;
    let (title, line, playing, actions) = if card == AppCard::Player {
        let media = around
            .readings
            .media
            .as_ref()
            .filter(|media| player(std::slice::from_ref(pin), &media.source).is_some());
        match media {
            Some(media) => (
                media.title.clone(),
                media.artist.clone(),
                Some(media.playing),
                vec!["prev", "toggle", "next"],
            ),
            None => (
                words.get("w.mediaIdle").into(),
                words.get("w.media").into(),
                None,
                Vec::new(),
            ),
        }
    } else if card == AppCard::Browser {
        let count = windows.len();
        let title = match count {
            0 => pin.name.clone(),
            1 => words.with("aw.window", "n", "1"),
            n => words.with("aw.windows", "n", &n.to_string()),
        };
        let line = windows.first().map_or_else(
            || words.get("aw.notOpen").to_string(),
            |front| front.title.clone(),
        );
        (title, line, None, vec!["plus", "lock", "external"])
    } else {
        (
            words.weekday(now),
            words.day_month(now),
            None,
            vec!["external"],
        )
    };
    Some(Face::Wide {
        picture: picture(pin),
        stand: stand(&pin.name, &pin.path, &pin.kind),
        title,
        line,
        playing,
        actions,
    })
}

pub(crate) fn count_of(pin: &PinnedApp, unread: &BTreeMap<String, usize>) -> u32 {
    if pin.kind == "group" {
        return pin
            .children
            .iter()
            .map(|child| count_of(child, unread))
            .sum();
    }
    unread.get(&pin.id).map_or(0, |many| *many as u32)
}

/// The app of the bar that is playing (`source` is its id for Windows).
pub(crate) fn player<'a>(pins: &'a [PinnedApp], source: &str) -> Option<&'a PinnedApp> {
    if source.is_empty() {
        return None;
    }
    let source: String = source.to_lowercase().split_whitespace().collect();
    pins.iter().find_map(|pin| {
        let file = pin
            .path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_lowercase();
        let file = file.trim_end_matches(".exe").trim_end_matches(".lnk");
        let name: String = pin.name.to_lowercase().split_whitespace().collect();
        let owns = pin.kind == "app"
            && [file, name.as_str()]
                .iter()
                .any(|own| !own.is_empty() && source.contains(own));
        if owns {
            Some(pin)
        } else {
            player(&pin.children, &source)
        }
    })
}

/// Everything there is on the bar now. What is away is left out.
pub(crate) fn tiles(cfg: &Config, around: &Around, now: Now, words: &Words) -> Vec<Tile> {
    let source = around
        .readings
        .media
        .as_ref()
        .map_or("", |media| media.source.as_str());
    let playing = player(&cfg.pinned, source);
    let sight = Sight {
        now,
        words,
        seen: &around.readings,
        turn: around.turn,
        ignored: &cfg.ignored_updates,
        player: playing,
    };
    let mut all: Vec<Tile> = cfg
        .pinned
        .iter()
        .filter_map(|pin| {
            let name = name_of(pin, words);
            let windows = match pin.kind.as_str() {
                "app" | "folder" | "group" => around.open.of(pin),
                _ => Vec::new(),
            };
            let waiting = pin.kind == "app"
                && windows
                    .iter()
                    .any(|window| around.attention.contains(&window.hwnd));
            let mut detail = match windows.len() {
                0 => String::new(),
                _ if waiting => words.get("dock.attention").into(),
                1 => words.get("a11y.running").into(),
                n => words.with("a11y.runningWindows", "n", &n.to_string()),
            };
            let mut count = count_of(pin, &around.unread);
            let (length, face) = match pin.kind.as_str() {
                "separator" => (Length::Line, Face::Line),
                "group" => (Length::Icon, group(pin)),
                "trash" => {
                    count = around.trash;
                    (
                        Length::Icon,
                        Face::Trash {
                            full: around.trash > 0,
                        },
                    )
                }
                "action" => {
                    let glyph = action_glyph(pin);
                    let hex = (glyph == "mic").then_some(around.dictation);
                    let lit = hex.is_some_and(|is| is != Dictation::Idle);
                    let glyph = match hex {
                        Some(Dictation::Listening) => {
                            detail = words.get("hex.listening").into();
                            glyph
                        }
                        Some(Dictation::Writing) => {
                            detail = words.get("hex.writing").into();
                            "pencil"
                        }
                        _ => glyph,
                    };
                    (
                        Length::Icon,
                        Face::Action {
                            glyph,
                            lit,
                            plate: hex.is_some(),
                            cover: chosen(pin),
                        },
                    )
                }
                "widget" => {
                    let card = card(pin, &sight);
                    if card.gone {
                        return None;
                    }
                    detail = card.hint.clone();
                    if let cards::Body::Note { count: held, .. } = &card.body {
                        count = *held;
                    }
                    (Length::Icons(cells(pin)), Face::Card(Box::new(card)))
                }
                _ => match wide(pin, &windows, around, &now, words) {
                    Some(card) => (Length::Icons(4), card),
                    None => (
                        Length::Icon,
                        Face::Icon(picture(pin), stand(&pin.name, &pin.path, &pin.kind)),
                    ),
                },
            };
            Some(Tile {
                id: pin.id.clone(),
                length,
                face,
                name,
                detail,
                running: windows.len().min(3) as u8,
                waiting,
                count,
            })
        })
        .collect();
    if !cfg.pinned.iter().any(|pin| pin.kind != "separator") {
        all.push(Tile {
            id: String::new(),
            length: Length::Icon,
            face: Face::Welcome,
            name: words.get("dock.emptyAdd").into(),
            detail: String::new(),
            running: 0,
            waiting: false,
            count: 0,
        });
    } else if let Some(guess) = around.guess.as_ref().filter(|_| cfg.suggest_next) {
        all.push(Tile {
            id: String::new(),
            length: Length::Icon,
            face: Face::Guess(
                Picture::Of(guess.path.clone()),
                stand(&guess.name, &guess.path, "app"),
            ),
            name: guess.name.clone(),
            detail: why(guess, words),
            running: 0,
            waiting: false,
            count: 0,
        });
    }
    all
}

/// The pictures a tile needs.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn pictures_of(tile: &Tile) -> Vec<Picture> {
    let mut all = match &tile.face {
        Face::Icon(picture, _) | Face::Guess(picture, _) | Face::Wide { picture, .. } => {
            vec![picture.clone()]
        }
        Face::Group { cover, minis, .. } => minis
            .iter()
            .filter_map(|mini| match mini {
                Mini::Picture(picture, _) => Some(picture.clone()),
                Mini::Glyph(..) => None,
            })
            .chain(cover.clone())
            .collect(),
        Face::Action { cover, .. } => cover.iter().cloned().collect(),
        Face::Card(card) => {
            let of = |kind: &str, id: &str| Picture::Data(format!("{kind}:{id}"));
            match &card.body {
                cards::Body::Player { art_id, .. } if !art_id.is_empty() => {
                    vec![of("art", art_id)]
                }
                cards::Body::Player { .. } => card.player.iter().cloned().collect(),
                cards::Body::Note {
                    picture: Some(id), ..
                } => vec![of("copied", id)],
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    };
    all.retain(|picture| !matches!(picture, Picture::Drawn(..)));
    all
}

#[cfg(test)]
mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;
    use serde_json::json;

    fn cfg(pins: serde_json::Value) -> Config {
        Config {
            pinned: serde_json::from_value(pins).unwrap(),
            suggest_next: true,
            ..Default::default()
        }
    }
    fn some() -> serde_json::Value {
        json!([
            { "id": "a", "kind": "app", "name": "Spotify", "path": "C:\\Apps\\Spotify.exe" },
            { "id": "s", "kind": "separator" },
            { "id": "g", "kind": "group", "name": "Grupo", "style": { "color": "#0A84FF" }, "children": [
                { "id": "b", "kind": "app", "name": "Word", "path": "C:\\word.lnk" },
                { "id": "c", "kind": "widget", "widget": "clock" },
                { "id": "d", "kind": "app", "path": "C:\\Tools\\zed.exe" } ] },
            { "id": "f", "kind": "folder", "name": "Papers", "path": "D:\\Papers" },
            { "id": "t", "kind": "trash" },
            { "id": "w", "kind": "widget", "widget": "battery", "style": { "hideWhenUnavailable": true } },
            { "id": "x", "kind": "action", "action": "dictate" } ])
    }
    fn at<'a>(all: &'a [Tile], id: &str) -> &'a Tile {
        all.iter().find(|tile| tile.id == id).unwrap()
    }

    #[test]
    fn an_app_is_told_by_its_own_name() {
        let card = |path: &str, name: &str| {
            app_card(&PinnedApp {
                kind: "app".into(),
                path: path.into(),
                name: name.into(),
                ..Default::default()
            })
        };
        let browser = Some(AppCard::Browser);
        assert_eq!(card(r"C:\Program Files\Zen\zen.exe", "Zen"), browser);
        assert_eq!(card(r"C:\Apps\launcher.exe", "Opera GX Browser"), browser);
        let tune = "shell:AppsFolder\\SpotifyAB.SpotifyMusic_zpd!Spotify";
        assert_eq!(card(tune, "Spotify"), Some(AppCard::Player));
        assert_eq!(card(r"C:\Users\zenon\draw.exe", "Draw"), None);
        assert_eq!(card(r"C:\Games\Frozen.exe", "Frozen"), None);
    }

    #[test]
    fn everything_has_its_name_its_place_and_its_marks() {
        let around = Around {
            open: serde_json::from_value(json!({
                "windows": [ { "hwnd": 5, "title": "One" }, { "hwnd": 7 }, { "hwnd": 9 } ],
                "pins": { "a": [7, 5], "b": [9] } }))
            .unwrap(),
            attention: vec![5],
            unread: BTreeMap::from([("b".into(), 2), ("d".into(), 1)]),
            trash: 4,
            readings: Readings {
                battery: Some(None),
                ..Default::default()
            },
            dictation: Dictation::Listening,
            ..Default::default()
        };
        let all = tiles(&cfg(some()), &around, NOW, words("en"));
        let ids: Vec<&str> = all.iter().map(|tile| tile.id.as_str()).collect();
        assert_eq!(ids, ["a", "s", "g", "f", "t", "x"], "a PC without battery");
        let app = at(&all, "a");
        assert_eq!((app.running, app.waiting), (2, true));
        assert_eq!(app.detail, words("en").get("dock.attention"));
        let group = at(&all, "g");
        assert_eq!(group.name, "Word, Clock +1");
        assert_eq!((group.count, group.running), (3, 1));
        let Face::Group { colour, minis, .. } = &group.face else {
            panic!("{group:?}")
        };
        assert_eq!(*colour, Some([0x00, 0x78, 0xd4]), "an old shade");
        assert!(matches!(
            minis[..],
            [Mini::Picture(..), Mini::Glyph("clock", Some(_)), _]
        ));
        assert_eq!(
            (at(&all, "t").count, &at(&all, "t").face),
            (4, &Face::Trash { full: true })
        );
        assert!(matches!(
            at(&all, "x").face,
            Face::Action {
                glyph: "mic",
                lit: true,
                ..
            }
        ));
        assert_eq!(at(&all, "s").length, Length::Line);
        assert!(!at(&all, "s").grows() && app.grows());
    }

    #[test]
    fn a_pin_without_icon_is_told_apart_from_the_next() {
        let one = stand("Notepad", "", "app");
        assert_eq!(one, stand("notepad ", "", "app").clone_with("N"));
        assert_ne!(one.colour, stand("Paint", "", "app").colour);
        assert_eq!(
            stand("Papers", "D:\\Papers", "folder").glyph,
            Some("folder")
        );
        assert_eq!(stand("", "https://x.org", "app").glyph, Some("globe"));
        assert_eq!(stand("", "", "app").letter, "?");
    }
    impl Stand {
        fn clone_with(&self, letter: &str) -> Self {
            Self {
                letter: letter.into(),
                ..self.clone()
            }
        }
    }

    #[test]
    fn pictures_come_from_what_was_chosen_first() {
        let pin = |more: serde_json::Value| -> PinnedApp {
            let mut pin = json!({ "id": "a", "kind": "app", "path": "C:\\a.exe" });
            pin.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            serde_json::from_value(pin).unwrap()
        };
        assert_eq!(picture(&pin(json!({}))), Picture::Of("C:\\a.exe".into()));
        assert_eq!(
            picture(&pin(json!({ "icon": "lib:music:tint" }))),
            Picture::Drawn("music".into(), "tint".into())
        );
        assert!(matches!(
            picture(&pin(json!({ "icon": "data:image/png;base64,AA" }))),
            Picture::Data(_)
        ));
        assert!(matches!(
            picture(&pin(json!({ "path": "C:\\cat.PNG" }))),
            Picture::File(_)
        ));
    }

    #[test]
    fn an_empty_bar_says_how_to_begin_and_a_full_one_guesses_what_comes_next() {
        let empty = tiles(&cfg(json!([])), &Around::default(), NOW, words("en"));
        assert!(matches!(
            empty[..],
            [Tile {
                face: Face::Welcome,
                ..
            }]
        ));
        let guess = Around {
            guess: serde_json::from_value(
                json!({ "name": "Teams", "path": "C:\\t.exe", "after": "Outlook" }),
            )
            .ok(),
            ..Default::default()
        };
        let mut cfg = cfg(some());
        let last = tiles(&cfg, &guess, NOW, words("en")).pop().unwrap();
        assert_eq!(last.name, "Teams");
        assert!(last.detail.contains("Outlook"));
        cfg.suggest_next = false;
        assert!(!matches!(
            tiles(&cfg, &guess, NOW, words("en")).pop().unwrap().face,
            Face::Guess(..)
        ));
    }

    #[test]
    fn an_app_can_be_a_card_with_what_it_plays_its_windows_or_the_day() {
        let wide = json!({ "appWidget": "wide" });
        let cfg = cfg(json!([
            { "id": "p", "kind": "app", "name": "Spotify", "path": "C:\\Spotify.exe", "style": wide },
            { "id": "b", "kind": "app", "name": "Firefox", "path": "C:\\firefox.exe", "style": wide },
            { "id": "c", "kind": "app", "name": "Outlook", "path": "C:\\olk.exe", "style": wide },
            { "id": "n", "kind": "app", "name": "Notepad", "path": "C:\\notepad.exe", "style": wide } ]));
        let around = Around {
            open: serde_json::from_value(json!({
                "windows": [ { "hwnd": 1, "title": "Front page" }, { "hwnd": 2 } ], "pins": { "b": [1, 2] } }))
            .unwrap(),
            ..Default::default()
        };
        let all = tiles(&cfg, &around, NOW, words("es"));
        let said = |id: &str| match &at(&all, id).face {
            Face::Wide { title, line, .. } => format!("{title} | {line}"),
            other => format!("{other:?}"),
        };
        assert_eq!(said("p"), "Nada sonando | Multimedia");
        assert_eq!(said("b"), "2 ventanas | Front page");
        assert_eq!(said("c"), "Miércoles | 23 de diciembre");
        assert!(
            said("n").starts_with("Icon"),
            "not every app has something to say"
        );
        assert_eq!(at(&all, "b").length, Length::Icons(4));
    }

    #[test]
    fn the_app_that_plays_is_found_even_inside_a_group() {
        let cfg = cfg(some());
        assert_eq!(player(&cfg.pinned, "Spotify.exe").unwrap().id, "a");
        assert_eq!(
            player(&cfg.pinned, "Microsoft.Word_8we!App").unwrap().id,
            "b"
        );
        assert!(player(&cfg.pinned, "vlc.exe").is_none() && player(&cfg.pinned, "").is_none());
    }
}
