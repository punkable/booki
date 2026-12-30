//! What each widget says on the bar, from what the engine tells (`hears.rs`).
use super::words::{Now, Words};
use crate::colour::{parse, Rgb};
use crate::config::PinnedApp;
use crate::device_battery::DeviceBattery;
use crate::plugin_tools::{AppUpdate, DownloadEvent, Goes};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

const GREEN: Rgb = [0x30, 0xa4, 0x6c];
const AMBER: Rgb = [0xf5, 0xa5, 0x24];
const RED: Rgb = [0xe5, 0x48, 0x4d];
const GREY: Rgb = [0x8a, 0x8a, 0x8a];

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Names the cover (`media_art`).
    pub art_id: String,
    pub source: String,
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    /// The player lets others move through the song.
    pub can_seek: bool,
    pub video: bool,
}
impl Media {
    /// Something to sit and watch: the player says so, or it is as long as
    /// nothing one only hears by the way. Browsers tell all as music.
    pub(crate) fn film(&self) -> bool {
        const LONG: u64 = 20 * 60_000;
        self.video || self.duration_ms.is_some_and(|whole| whole >= LONG)
    }
}
impl From<crate::media::MediaInfo> for Media {
    fn from(now: crate::media::MediaInfo) -> Self {
        // The cover is asked for apart, once per picture (`media_art`).
        Self {
            title: now.title,
            artist: now.artist,
            playing: now.playing,
            art_id: now.art_id,
            source: now.source,
            position_ms: now.position_ms,
            duration_ms: now.duration_ms,
            can_seek: now.can_seek,
            video: now.video,
        }
    }
}

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Device {
    pub name: String,
    pub level: f32,
    pub kind: String,
    pub charging: bool,
    pub settled: Option<bool>,
    /// The left one, the right one and the case of some earbuds.
    pub parts: Vec<Option<f32>>,
    /// Who read it: "airpods" for what is only heard nearby.
    pub source: String,
    /// Off or out of reach: what is told of it is the last that was heard.
    pub away: bool,
    /// It is here and says nothing of its battery.
    pub mute: bool,
}
impl From<DeviceBattery> for Device {
    fn from(now: DeviceBattery) -> Self {
        let parts = now.parts.into_iter().flatten();
        Self {
            name: now.name,
            level: now.level.into(),
            kind: now.kind.into(),
            charging: now.charging,
            settled: Some(now.settled),
            parts: parts.map(|part| part.map(f32::from)).collect(),
            source: now.source.into(),
            away: now.away,
            mute: now.mute,
        }
    }
}

impl Device {
    pub(crate) fn glyph(&self) -> &'static str {
        match self.kind.as_str() {
            "headset" => "headphones",
            "mouse" => "mouse",
            "keyboard" => "device-keyboard",
            "gamepad" => "gamepad",
            _ => "battery",
        }
    }
}

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Load {
    cpu: f32,
    mem: f32,
    disk: f32,
    net_down_kbps: f32,
    net_up_kbps: f32,
}
impl From<crate::metrics::SystemStats> for Load {
    fn from(now: crate::metrics::SystemStats) -> Self {
        Self {
            cpu: now.cpu,
            mem: now.mem,
            disk: now.disk,
            net_down_kbps: now.net_down_kbps as f32,
            net_up_kbps: now.net_up_kbps as f32,
        }
    }
}

pub(crate) use crate::clipboard::ClipSummary as Copied;
pub(crate) use crate::opencode::{Day, Usage as Coding};

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Wifi {
    pub adapter: bool,
    pub connected: bool,
    pub ssid: String,
    pub signal: f32,
}
impl From<crate::connectivity::WifiStatus> for Wifi {
    fn from(now: crate::connectivity::WifiStatus) -> Self {
        Self {
            adapter: now.adapter,
            connected: now.connected,
            ssid: now.ssid,
            signal: now.signal.into(),
        }
    }
}

pub(crate) type Hour = (String, Option<i32>, Option<f32>, Option<i32>);

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Weather {
    pub temperature_2m: Option<f32>,
    pub temperature_max: Option<f32>,
    pub temperature_min: Option<f32>,
    pub weather_code: Option<i32>,
    pub is_day: Option<i32>,
    /// The next hours: when, their code, how warm and whether it is day.
    pub hours: Vec<Hour>,
}

/// What a card says when it is not a reading.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Told {
    label: String,
    value: String,
    percent: Option<f32>,
    hint: String,
}

impl Told {
    pub(crate) fn says(value: &str) -> Self {
        Self {
            value: value.into(),
            ..Default::default()
        }
    }

    /// How a download of the Collector goes.
    pub(crate) fn download(now: &DownloadEvent, words: &Words) -> Self {
        match now.state {
            Goes::Begins | Goes::On => {
                let title = match now.title.as_str() {
                    "" => words.get("w.collector"),
                    title => title,
                };
                let percent = now.part();
                let how = percent.map_or("…".into(), |percent| format!("{percent}%"));
                Self {
                    label: String::new(),
                    value: "…".into(),
                    percent,
                    hint: format!("{title} · {how}"),
                }
            }
            Goes::Done => {
                let name = now.path.rsplit(['/', '\\']).next().unwrap_or("");
                Self {
                    label: words.get("dl.done").into(),
                    value: String::new(),
                    percent: Some(100.0),
                    hint: format!("{} · {name}", words.get("dl.done")),
                }
            }
            Goes::Failed => Self {
                value: "!".into(),
                hint: words.get("dl.failed").into(),
                ..Default::default()
            },
            Goes::Stopped => Self::default(),
        }
    }
}

/// The last thing known of everything. Outer `None`: nothing was said yet.
#[derive(Default, Clone)]
pub(crate) struct Readings {
    pub media: Option<Media>,
    pub volume: Option<(f32, bool)>,
    pub battery: Option<Option<(f32, bool)>>,
    pub load: Option<Load>,
    /// How busy the processor was lately, from 0 to 1.
    pub past: Vec<f32>,
    pub devices: Option<Vec<Device>>,
    pub coding: Coding,
    /// "working" or "error", and since when in milliseconds.
    pub works: (String, i64),
    pub updates: Option<Option<Vec<AppUpdate>>>,
    /// Which of them is being updated, of how many, and how far it all is.
    pub updating: Option<(usize, usize, f32)>,
    pub copied: Copied,
    pub wifi: Option<Wifi>,
    pub bluetooth: Option<Option<bool>>,
    pub mail: Option<Result<Vec<crate::kin::post::Thread>, crate::kin::post::Why>>,
    pub chats: Option<super::chats::Chats>,
    /// When what plays was last told, to know where it is now.
    pub song_at: i64,
    /// By "latitude,longitude"; an error when it could not be asked.
    pub weather: HashMap<String, Result<Weather, ()>>,
    /// What the calendars of the person have these days.
    pub agenda: Vec<super::ics::Event>,
    pub quiet: bool,
    pub told: HashMap<String, Told>,
    /// What the Assistant is doing.
    pub helper: Helper,
}

/// The Assistant as her card shows her: what she does, what she said last, and
/// whether nobody has read it yet.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Helper {
    pub state: super::capy::State,
    pub said: String,
    pub news: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Ring {
    /// How much of it is full (0–1).
    pub part: f32,
    pub text: String,
    pub glyph: String,
    pub tint: Rgb,
    /// The glyph's own colour, when it is not the ring's.
    pub glyph_tint: Option<Rgb>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Body {
    /// Rings with a number inside, what the network carries, and a name when
    /// the card is wide enough for it.
    Rings {
        rings: Vec<Ring>,
        rates: Option<[String; 2]>,
        name: Option<String>,
    },
    /// A large line over a small one.
    Lines { value: String, label: String },
    /// A face, a title and what is inside.
    Note {
        glyph: &'static str,
        title: String,
        line: String,
        /// There is nothing yet.
        empty: bool,
        count: u32,
        picture: Option<String>,
        action: &'static str,
    },
    /// The Assistant herself, a title and a line.
    Helper(super::capy::State, Box<[String; 2]>),
    Player {
        title: String,
        artist: String,
        playing: bool,
        art_id: String,
        source: String,
    },
}

/// How a value and its name go in the room there is: nothing is cut that says
/// little without its end, and what cannot be read is the glyph of the widget.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lay {
    Both,
    Value,
    GlyphAndValue,
    Glyph,
}
/// `narrow`: it is as wide as an icon. `named`: there is room for its name too.
pub(crate) fn lay(value: &str, narrow: bool, [named, fits]: [bool; 2]) -> Lay {
    let nothing = matches!(value, "" | "—" | "…");
    // An hour, a day or a temperature is known for what it is.
    let figure = value.starts_with(|c: char| c.is_ascii_digit() || c == '-');
    match () {
        _ if narrow && nothing => Lay::Glyph,
        _ if named || !narrow => Lay::Both,
        _ if figure => Lay::Value,
        _ if fits => Lay::GlyphAndValue,
        _ => Lay::Glyph,
    }
}

/// A button of a card: what it does, and what is on it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Push {
    Begin,
    Wait,
    Five,
    Softer,
    Mute,
    Louder,
}
impl Card {
    /// What it says in the shortest way, next to its buttons.
    pub(crate) fn short(&self) -> &str {
        match &self.body {
            Body::Lines { value, .. } => value,
            Body::Rings { rings, .. } => rings.first().map_or("", |ring| &ring.text),
            _ => "",
        }
    }
}
impl Push {
    /// Its glyph, or its letters when no drawing says it.
    pub(crate) fn sign(self) -> Result<&'static str, &'static str> {
        match self {
            Self::Begin => Ok("play"),
            Self::Wait => Ok("pause"),
            Self::Five => Err("+5"),
            Self::Softer => Ok("minus"),
            Self::Mute => Ok("volume-x"),
            Self::Louder => Ok("plus"),
        }
    }
}
/// What a card says goes on being said at its start, where it is pressed to
/// open it as always: this much of it, by the size of the bar.
pub(crate) const SAYS: f32 = 1.04;
/// Five minutes more, beside that button while the pointer is on the card, if
/// there is room for it and for what the timer says.
pub(crate) fn go_five(wide: f32, size: f32) -> Option<[f32; 4]> {
    let [left, ..] = go_button(wide, size);
    let (long, side) = (size * 0.72, size * 0.56);
    let x = left - size * 0.12 - long;
    (x >= size * 1.35).then_some([x, (size - side) / 2.0, long, side])
}

/// The button of a timer that has it always in sight.
pub(crate) fn go_button(wide: f32, size: f32) -> [f32; 4] {
    let side = size * 0.56;
    [wide - size * 0.2 - side, (size - side) / 2.0, side, side]
}

/// Where they go in a card this wide and an icon high: at its end, as large as
/// they can be hit without looking. With no room for them all, the one that
/// matters most; with none for it, none.
pub(crate) fn pushes(all: &[Push], wide: f32, size: f32) -> Vec<(Push, [f32; 4])> {
    let side = size * 0.62;
    let gap = size * 0.1;
    let end = size * 0.14;
    let long = |push: &Push| {
        if push.sign().is_err() {
            side * 1.35
        } else {
            side
        }
    };
    let whole = |all: &[Push]| all.iter().map(|push| long(push) + gap).sum::<f32>() - gap;
    let room = wide - size * SAYS - end;
    let main = match all.first() {
        Some(Push::Softer) => &[Push::Mute][..],
        Some(_) => &all[..1],
        None => return Vec::new(),
    };
    let Some(all) = [all, main].into_iter().find(|some| whole(some) <= room) else {
        return Vec::new();
    };
    let mut x = wide - end - whole(all);
    let place = |push: &Push| {
        let at = [x, (size - side) / 2.0, long(push), side];
        x += at[2] + gap;
        (*push, at)
    };
    all.iter().map(place).collect()
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Card {
    pub body: Body,
    pub glyph: &'static str,
    pub tint: Rgb,
    pub hint: String,
    /// Off or muted.
    pub dim: bool,
    /// It asks to be looked at.
    pub alarm: bool,
    /// Its thing is not here, and the person wants it away then.
    pub gone: bool,
    /// A small mark at the corner.
    pub mark: Option<&'static str>,
    /// What can be done with it on the dock itself, while the pointer is there.
    pub buttons: &'static [Push],
    /// "glass", "solid" or "minimal".
    pub variant: String,
    /// The icon of the app that plays, for a song without a cover.
    pub player: Option<super::tiles::Picture>,
    /// The shape it has, and what is drawn in it.
    pub form: &'static str,
    pub art: Option<super::forms::Art>,
    /// How far the song is, where it is told.
    pub part: Option<f32>,
    /// What is gone of a song and all of it, as they are read.
    pub times: Option<[String; 2]>,
}

/// The glyph of a widget inside a group.
pub(crate) fn glyph_of(widget: &str) -> &'static str {
    match widget {
        "clock" => "clock",
        "calendar" => "calendar",
        "weather" => "cloud-sun",
        "system" => "cpu",
        "battery" => "battery",
        "devices" => "headphones",
        "media" => "music",
        "volume" => "volume",
        "assistant" => "sparkles",
        "notes" => "note",
        "clipboard" => "clipboard",
        "focus" => "timer",
        "pulso" => "pulso-pulso",
        "collector" => "download",
        "updates" => "refresh",
        "lighting" => "lightbulb",
        "wifi" => "wifi",
        "bluetooth" => "bluetooth",
        "winsettings" => "settings",
        "mail" => "mail",
        "messages" => "chat",
        "meetings" => "people",
        _ => "activity",
    }
}

pub(crate) fn accent(widget: &str) -> Rgb {
    let hex = match widget {
        "cpu" | "system" | "devices" | "wifi" => "#0078d4",
        "ram" | "ai" | "clipboard" => "#8764b8",
        "disk" | "clock" | "focus" => "#f7630c",
        "net" | "volume" | "weather" => "#00b7c3",
        "battery" => "#13a10e",
        "collector" | "bluetooth" => "#0f6cbd",
        "mail" => "#3b8eea",
        "updates" | "messages" => "#30a46c",
        "meetings" => "#8e6fd8",
        "calendar" | "media" | "lighting" => "#e3008c",
        "notes" => "#ffb900",
        "assistant" => "#dfaa75",
        "pulso" => "#2e5549",
        _ => "#6b6b75",
    };
    parse(hex).unwrap_or(GREY)
}
fn metric_glyph(metric: &str) -> &'static str {
    match metric {
        "cpu" => "cpu",
        "ram" => "memory",
        "disk" => "disk",
        _ => "activity",
    }
}

/// The widget a pin has now; the names of older builds are still read.
pub(crate) fn widget_of(pin: &PinnedApp) -> &str {
    match pin.widget.as_deref().unwrap_or("clock") {
        "cpu" | "ram" | "disk" | "net" => "system",
        "timer" | "tasks" => "focus",
        name => name,
    }
}

pub(crate) struct Style<'a>(Option<&'a Value>);
impl<'a> Style<'a> {
    /// All of it, as it is kept.
    pub(crate) fn whole(&self) -> Value {
        self.0.cloned().unwrap_or(Value::Null)
    }
    pub(crate) fn of(pin: &'a PinnedApp) -> Self {
        Self(pin.style.as_ref())
    }
    pub(crate) fn from(style: &'a Value) -> Self {
        Self(Some(style))
    }
    /// It has a city.
    pub(crate) fn has_place(&self) -> bool {
        self.number("latitude").is_some() && self.number("longitude").is_some()
    }
    pub(crate) fn is_place(&self, latitude: f64, longitude: f64) -> bool {
        self.number("latitude") == Some(latitude) && self.number("longitude") == Some(longitude)
    }
    fn get(&self, key: &str) -> Option<&'a Value> {
        self.0?.get(key).filter(|value| !value.is_null())
    }
    pub(crate) fn text(&self, key: &str) -> &'a str {
        self.get(key).and_then(Value::as_str).unwrap_or("")
    }
    pub(crate) fn number(&self, key: &str) -> Option<f64> {
        let value = self.get(key)?;
        value
            .as_f64()
            .or_else(|| value.as_str()?.trim().parse().ok())
    }
    pub(crate) fn on(&self, key: &str) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or(false)
    }
    /// On unless it was turned off.
    fn not_off(&self, key: &str) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or(true)
    }
    pub(crate) fn list(&self, key: &str) -> &'a [Value] {
        self.get(key)
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }
}

/// The numbers a system widget shows, in their order.
fn metrics(style: &Style) -> Vec<&'static str> {
    let asked = style.list("metrics");
    let chosen = |name: &str| match style.get("metrics") {
        Some(Value::Array(_)) => asked.iter().any(|metric| metric == name),
        _ => name == "cpu" || name == "ram",
    };
    let shown: Vec<&str> = ["cpu", "ram", "disk", "net"]
        .into_iter()
        .filter(|name| chosen(name))
        .collect();
    if shown.is_empty() {
        vec!["cpu"]
    } else {
        shown
    }
}

/// How many devices are seen at once unless something else is said.
const SOME_DEVICES: u8 = 2;

/// How many it is once its end was pulled this far, when each more is `step`
/// long. Half of the way is enough: there its end is right under the hand.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn pulled(was: u8, by: f32, step: f32) -> u8 {
    let more = (by / step.max(1.0)).round();
    (f32::from(was) + more).clamp(1.0, 3.0) as u8
}

/// How many icons wide a widget is.
pub(crate) fn cells(pin: &PinnedApp) -> u8 {
    let style = Style::of(pin);
    let widget = widget_of(pin);
    let form = super::forms::chosen(pin);
    if widget == "system" && form.is_none_or(|form| form.key != "graph") {
        let wide = |metric: &&str| if *metric == "net" { 2 } else { 1 };
        return metrics(&style).iter().map(wide).sum();
    }
    match style.number("span") {
        Some(span) if span == 1.0 || span == 2.0 || span == 3.0 => span as u8,
        _ if form.is_some_and(|form| form.span > 0) => form.map_or(1, |form| form.span),
        _ => match widget {
            "media" | "notes" | "clipboard" => 3,
            "clock" | "focus" | "calendar" | "weather" | "wifi" | "bluetooth" | "winsettings" => 2,
            // One of its own is one ring; all of them, two side by side.
            "devices" if style.text("device").is_empty() => SOME_DEVICES,
            _ => 1,
        },
    }
}

fn rate(kbps: f32) -> String {
    if kbps >= 1024.0 {
        format!("{:.1} MB/s", kbps / 1024.0)
    } else {
        format!("{} KB/s", kbps.round())
    }
}

/// 820, 12 K, 1.2 M
pub(crate) fn tokens(n: u64) -> String {
    let n = n as f64;
    for (size, unit) in [(1e9, "B"), (1e6, "M"), (1e3, "K")] {
        if n >= size {
            let v = n / size;
            let v = if v < 10.0 {
                format!("{v:.1}").trim_end_matches(".0").to_string()
            } else {
                format!("{}", v.round())
            };
            return format!("{v} {unit}");
        }
    }
    format!("{}", n.round())
}

/// One meaning per colour everywhere.
fn battery_colour(level: f32, charging: bool) -> Rgb {
    match level {
        _ if charging => GREEN,
        level if level <= 20.0 => RED,
        level if level <= 50.0 => AMBER,
        _ => GREEN,
    }
}
fn spent_colour(percent: f32) -> Rgb {
    match percent {
        percent if percent >= 80.0 => RED,
        percent if percent >= 50.0 => AMBER,
        _ => GREEN,
    }
}

/// "SteelSeries Arctis Nova 7" is "Arctis Nova 7" on a small card.
pub(crate) fn short_name(name: &str, most: usize) -> String {
    const BRANDS: [&str; 20] = [
        "logitech",
        "logi",
        "steelseries",
        "razer",
        "corsair",
        "hyperx",
        "sony",
        "microsoft",
        "apple",
        "bose",
        "jbl",
        "samsung",
        "sennheiser",
        "jabra",
        "asus",
        "msi",
        "xbox",
        "beats",
        "anker",
        "soundcore",
    ];
    let mut plain = name.trim();
    if let Some((first, rest)) = plain.split_once(' ') {
        if BRANDS.contains(&first.to_lowercase().as_str()) {
            plain = rest.trim();
        }
    }
    for end in ["(bluetooth)", "(wireless)", "(usb)"] {
        if plain.to_lowercase().ends_with(end) {
            plain = plain[..plain.len() - end.len()].trim();
        }
    }
    if plain.chars().count() > most {
        let cut: String = plain.chars().take(most - 1).collect();
        format!("{}…", cut.trim_end())
    } else {
        plain.to_string()
    }
}

/// The device a card was made for, however its name is written now.
pub(crate) fn own_device<'a>(all: &'a [Device], name: &str, kind: &str) -> Option<&'a Device> {
    let model = |name: &str| -> String {
        short_name(name, 200)
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| {
                ![
                    "wireless",
                    "lightspeed",
                    "bluetooth",
                    "usb",
                    "keyboard",
                    "headset",
                    "mouse",
                ]
                .contains(word)
            })
            .collect()
    };
    let fits = |device: &&Device| {
        [kind, device.kind.as_str()]
            .iter()
            .any(|kind| kind.is_empty() || *kind == "other")
            || device.kind == kind
    };
    let only = |found: Vec<&'a Device>| (found.len() == 1).then(|| found[0]);
    let exact: Vec<&Device> = all.iter().filter(fits).filter(|d| d.name == name).collect();
    if !exact.is_empty() {
        return only(exact);
    }
    let wanted = model(name);
    let alike = |device: &&Device| !wanted.is_empty() && model(&device.name) == wanted;
    only(all.iter().filter(fits).filter(alike).collect())
}

fn percent_ring(percent: f32, unit: &str, glyph: &str, tint: Rgb) -> Ring {
    let percent = percent.clamp(0.0, 100.0);
    Ring {
        part: percent / 100.0,
        text: format!("{}{unit}", percent.round()),
        glyph: glyph.into(),
        tint,
        glyph_tint: None,
    }
}
fn word_ring(text: &str, glyph: &str, tint: Rgb) -> Ring {
    Ring {
        part: 0.0,
        text: text.into(),
        glyph: glyph.into(),
        tint,
        glyph_tint: None,
    }
}

/// One line of what was copied or written.
fn line_of(text: &str) -> String {
    const MOST: usize = 180;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MOST {
        return line;
    }
    let cut: String = line.chars().take(MOST - 3).collect();
    format!("{}...", cut.trim_end())
}

impl Load {
    pub(crate) fn of(&self, metric: &str) -> f32 {
        match metric {
            "cpu" => self.cpu,
            "ram" => self.mem,
            "disk" => self.disk,
            _ => 0.0,
        }
    }
    pub(crate) fn down(&self) -> f32 {
        self.net_down_kbps
    }
    pub(crate) fn up(&self) -> f32 {
        self.net_up_kbps
    }
}

/// Everything a card is made from.
pub(crate) struct Sight<'a> {
    pub now: Now,
    pub words: &'a Words,
    pub seen: &'a Readings,
    /// Which of several things a card shows: it goes round.
    pub turn: usize,
    /// Updates that were dismissed, as "id@version".
    pub ignored: &'a [String],
    /// The app that is playing, when it is on the bar.
    pub player: Option<&'a PinnedApp>,
    /// All that is pinned: a widget may tell what another one keeps.
    pub pins: &'a [PinnedApp],
    /// The day a week begins with.
    pub week_start: u8,
}

pub(crate) fn card(pin: &PinnedApp, on: &Sight) -> Card {
    let style = Style::of(pin);
    let widget = widget_of(pin);
    let own = parse(style.text("color"));
    let tint = own.unwrap_or_else(|| accent(widget));
    let mut card = Card {
        body: Body::Lines {
            value: "…".into(),
            label: String::new(),
        },
        glyph: glyph_of(widget),
        tint,
        hint: on.words.widget(widget).to_string(),
        dim: false,
        alarm: false,
        gone: false,
        mark: None,
        buttons: &[],
        variant: style.text("variant").to_string(),
        player: None,
        form: super::forms::form_of(pin, cells(pin)),
        art: None,
        part: None,
        times: None,
    };
    let mut here = true;
    let wide = matches!(style.number("span"), Some(span) if span >= 2.0);
    let mut ring = |card: &mut Card, ring: Ring, name: &str| {
        card.tint = ring.tint;
        card.body = Body::Rings {
            rings: vec![ring],
            rates: None,
            name: wide.then(|| name.to_string()),
        };
    };
    match widget {
        "clock" => clock(&mut card, &style, on),
        "calendar" => {
            card.body = Body::Lines {
                value: on.now.day.to_string(),
                label: on.words.month_weekday(&on.now),
            }
        }
        "weather" => weather(&mut card, &style, on),
        "focus" => focus(&mut card, &style, on),
        "system" => system(&mut card, &style, on),
        "media" => {
            here = on.seen.media.is_some();
            let idle = Media {
                title: on.words.get("w.mediaIdle").into(),
                artist: on.words.get("w.media").into(),
                ..Default::default()
            };
            let now = on.seen.media.as_ref().unwrap_or(&idle);
            let player = on.player.map(|pin| pin.name.as_str());
            let artist = [now.artist.as_str(), player.unwrap_or("")]
                .into_iter()
                .find(|name| !name.is_empty())
                .unwrap_or_else(|| on.words.get("w.media"));
            if on.seen.media.is_some() {
                let mut hint: Vec<&str> = vec![&now.title, &now.artist];
                hint.extend(player);
                hint.retain(|part| !part.is_empty());
                card.hint = hint.join(" — ");
            }
            card.player = on.player.map(super::tiles::picture);
            card.body = Body::Player {
                title: if now.title.is_empty() {
                    "—".into()
                } else {
                    now.title.clone()
                },
                artist: artist.into(),
                playing: now.playing,
                art_id: now.art_id.clone(),
                source: now.source.clone(),
            };
        }
        "volume" => {
            let known = on.seen.volume;
            let name = on.words.get(match known {
                Some((_, true)) => "w.muted",
                _ => "w.volume",
            });
            let shown = match known {
                Some((level, _)) => percent_ring(level, "", "volume", tint),
                None => word_ring("", "volume", tint),
            };
            if let Some((level, muted)) = known {
                card.hint = format!("{}: {}%", on.words.get("w.volume"), level.round());
                card.dim = muted;
                card.buttons = &[Push::Softer, Push::Mute, Push::Louder];
            }
            ring(&mut card, shown, name);
        }
        "battery" => match on.seen.battery {
            Some(Some((level, charging))) => {
                let tint = own.unwrap_or_else(|| battery_colour(level, charging));
                let glyph = if charging { "zap" } else { "battery" };
                ring(
                    &mut card,
                    percent_ring(level, "", glyph, tint),
                    on.words.get("w.battery"),
                );
                card.alarm = !charging && level <= 10.0;
            }
            known => {
                here = known.is_none();
                ring(
                    &mut card,
                    word_ring("—", "battery", tint),
                    on.words.get("w.battery"),
                );
            }
        },
        "devices" => {
            if let Some(all) = &on.seen.devices {
                here = devices(&mut card, &style, own, all, on, &mut ring);
            } else {
                ring(
                    &mut card,
                    word_ring("", "headphones", tint),
                    on.words.get("w.devices"),
                );
            }
        }
        "ai" => here = coding(&mut card, &style, own, on, &mut ring),
        "updates" if on.seen.updating.is_some() => {
            let (nth, many, part) = on.seen.updating.unwrap_or_default();
            let of = on.words.with("up.of", "n", &nth.to_string());
            let of = of.replace("{all}", &many.to_string());
            let going = percent_ring(part * 100.0, "%", "download", own.unwrap_or(GREEN));
            ring(&mut card, going, &of);
            card.hint = format!("{} {of}", on.words.get("up.working"));
        }
        "updates" => match &on.seen.updates {
            Some(Some(found)) => {
                let offered: Vec<&AppUpdate> = found
                    .iter()
                    .filter(|u| !on.ignored.contains(&format!("{}@{}", u.id, u.available)))
                    .collect();
                let tint = own.unwrap_or(if offered.is_empty() { GREEN } else { AMBER });
                let count = offered.len().to_string();
                let name = if offered.is_empty() {
                    on.words.get("up.none").to_string()
                } else {
                    on.words.with("up.some", "n", &count)
                };
                ring(&mut card, word_ring(&count, "refresh", tint), &name);
                let lines: Vec<String> = offered
                    .iter()
                    .take(12)
                    .map(|u| format!("{} · {} → {}", u.name, u.current, u.available))
                    .collect();
                card.hint = if lines.is_empty() {
                    name
                } else {
                    lines.join("\n")
                };
            }
            known => {
                here = known.is_none();
                ring(
                    &mut card,
                    word_ring("—", "refresh", tint),
                    on.words.get("w.updates"),
                );
                if known.is_some() {
                    card.hint = on.words.get("perr.appInstaller").into();
                }
            }
        },
        "meetings" => {
            card.hint = on.words.get("widget.meetingsDesc").into();
            card.body = Body::Lines {
                value: on.words.get("w.meetings").into(),
                label: "Anarlog".into(),
            };
        }
        "messages" => {
            let name = on.words.get("w.messages");
            here = !matches!(on.seen.chats, Some(Err(())));
            let Some(Ok(all)) = &on.seen.chats else {
                ring(&mut card, word_ring("—", "chat", tint), name);
                if !here {
                    card.hint = on.words.get("chats.denied").into();
                }
                card.art = super::forms::art(pin, &card, on);
                return card;
            };
            let many = super::chats::waiting(all);
            let count = many.to_string();
            let says = match many {
                0 => name.to_string(),
                _ => on.words.with("chats.new", "n", &count),
            };
            ring(&mut card, word_ring(&count, "chat", tint), &says);
            // Who, and not what: it is seen by who passes by.
            let mut who: Vec<&str> = Vec::new();
            for one in all.iter().filter(|one| one.waits) {
                if !who.contains(&one.who.as_str()) && who.len() < 5 {
                    who.push(&one.who);
                }
            }
            if !who.is_empty() {
                card.hint = format!("{says}\n{}", who.join("\n"));
            }
        }
        "mail" => {
            let name = on.words.get("w.mail");
            here = on.seen.mail.is_none();
            let none = Vec::new();
            let all = match &on.seen.mail {
                Some(Ok(all)) => all,
                _ => &none,
            };
            here |= matches!(on.seen.mail, Some(Ok(_)));
            let new: Vec<_> = all.iter().filter(|one| one.unread > 0).collect();
            let count = new.len().to_string();
            let says = match new.len() {
                0 => on.words.get("mail.calm").to_string(),
                _ => on.words.with("mail.new", "n", &count),
            };
            let known = matches!(on.seen.mail, Some(Ok(_)));
            let (count, says) = if known {
                (&*count, &*says)
            } else {
                ("—", name)
            };
            ring(&mut card, word_ring(count, "mail", tint), says);
            if !here {
                card.hint = on.words.get("mail.shut").into();
            }
            // Who, and not what: it is seen by who passes by.
            let mut who: Vec<&str> = new.iter().map(|one| one.who.as_str()).collect();
            who.dedup();
            who.truncate(5);
            if !who.is_empty() {
                card.hint = format!("{says}\n{}", who.join("\n"));
            }
        }
        "clipboard" => {
            let copied = &on.seen.copied;
            let (line, empty) = match (&copied.image, copied.preview.as_deref()) {
                (Some(_), _) => (on.words.get("clip.image").to_string(), false),
                (None, Some(text)) if !text.trim().is_empty() => (line_of(text), false),
                _ => (on.words.get("clip.empty").to_string(), true),
            };
            card.body = Body::Note {
                glyph: "clipboard",
                title: on.words.get("w.clipboard").into(),
                line,
                empty,
                count: copied.count as u32,
                picture: copied.image.clone(),
                action: "chevron-right",
            };
        }
        "assistant" => {
            use super::capy::State;
            let helper = &on.seen.helper;
            let does = on.words.get(match helper.state {
                State::Listens => "assist.is.listens",
                State::Thinks => "assist.is.thinks",
                State::Talks => "assist.is.talks",
                State::Writes => "assist.is.writes",
                State::Unsure => "assist.is.unsure",
                _ if helper.news => "assist.answered",
                _ => "assist.greet.ask",
            });
            let idle = matches!(helper.state, State::Calm | State::Pleased);
            let line = match helper.said.lines().next() {
                Some(said) if idle && !said.is_empty() => said,
                _ => does,
            };
            card.hint = format!("{} · {does}", card.hint);
            card.mark = helper.news.then_some("sparkles");
            let title = on.words.get("w.assistant");
            card.body = Body::Helper(helper.state, Box::new([title.into(), line.into()]));
        }
        "notes" => {
            let (first, count) = note(&style);
            let empty = on.words.get("w.notesEmpty");
            let title = if first.is_empty() { empty } else { &first };
            let line = if count > 1 {
                let many = on.words.with("notes.count", "n", &count.to_string());
                format!("{title} · {many}")
            } else {
                title.to_string()
            };
            card.body = Body::Note {
                glyph: "note",
                title: on.words.get("w.notes").into(),
                line,
                empty: first.is_empty() && count <= 1,
                count: 0,
                picture: None,
                action: "pencil",
            };
        }
        "wifi" => {
            let wifi = on.seen.wifi.clone().unwrap_or_default();
            let value = match &wifi {
                Wifi { adapter: false, .. } => on.words.get("conn.noAdapter"),
                Wifi {
                    connected: false, ..
                } => on.words.get("conn.offline"),
                Wifi { ssid, .. } if ssid.is_empty() => on.words.get("conn.on"),
                Wifi { ssid, .. } => ssid,
            };
            card.dim = !wifi.connected;
            card.hint = if wifi.connected && !wifi.ssid.is_empty() {
                format!("{} · {} · {}%", card.hint, wifi.ssid, wifi.signal.round())
            } else {
                format!("{} · {value}", card.hint)
            };
            card.body = Body::Lines {
                value: value.to_string(),
                label: on.words.get("w.wifi").into(),
            };
        }
        "bluetooth" => {
            let state = on.seen.bluetooth.flatten();
            let value = on.words.get(match state {
                None => "conn.noAdapter",
                Some(true) => "conn.on",
                Some(false) => "conn.off",
            });
            card.dim = state != Some(true);
            card.hint = format!("{} · {value}", card.hint);
            card.body = Body::Lines {
                value: value.into(),
                label: on.words.get("w.bluetooth").into(),
            };
        }
        "pulso" => {
            let current = super::studio::state();
            card.glyph = current.glyph();
            let status = if current == super::studio::State::Idle {
                "pulso.mode"
            } else {
                current.label()
            };
            let status = if crate::pulse::AVAILABLE {
                "pulse.lab"
            } else {
                status
            };
            let title = on.words.get("w.pulso");
            card.hint = format!("{title} · {}", on.words.get(status));
            card.body = Body::Lines {
                value: on.words.get(status).into(),
                label: title.into(),
            };
        }
        "winsettings" => {
            card.hint = on.words.get("widget.winsettingsDesc").into();
            card.body = Body::Lines {
                value: on.words.get("conn.open").into(),
                label: on.words.get("w.winsettings").into(),
            };
        }
        "lighting" => {
            let told = on.seen.told.get("lighting");
            card.hint = match told {
                Some(told) if !told.value.is_empty() => format!("{} · {}", card.hint, told.value),
                _ => on.words.get("widget.lightingDesc").into(),
            };
            card.body = Body::Lines {
                value: told
                    .map(|told| told.value.clone())
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| "—".into()),
                label: on.words.get("w.lighting").into(),
            };
        }
        "collector" => {
            let told = on.seen.told.get("collector").cloned().unwrap_or_default();
            let shown = match told.percent {
                Some(percent) => percent_ring(percent, "", "download", tint),
                None if told.value.is_empty() => word_ring("0", "download", tint),
                None => word_ring(&told.value, "download", tint),
            };
            let name = if told.label.is_empty() {
                on.words.get("w.collector")
            } else {
                &told.label
            };
            ring(&mut card, shown, name);
            card.hint = if told.hint.is_empty() {
                on.words.get("dl.drop").into()
            } else {
                told.hint.clone()
            };
        }
        _ => {}
    }
    card.gone = !here && style.on("hideWhenUnavailable");
    if matches!(card.form, "song" | "buttons" | "track") {
        let clock = |ms: f32| {
            let all = (ms / 1000.0) as u64;
            format!("{}:{:02}", all / 60, all % 60)
        };
        let tells = card.form == "track";
        let times = &mut card.times;
        card.part = on.seen.media.as_ref().and_then(|song| {
            let whole = song.duration_ms.filter(|whole| *whole > 0)? as f32;
            let since = if song.playing {
                on.now.ms - on.seen.song_at
            } else {
                0
            };
            let at = song.position_ms? as f32 + since.max(0) as f32;
            let at = at.min(whole);
            if tells {
                *times = Some([clock(at), clock(whole)]);
            }
            // By steps that are seen: it is not painted for each second.
            Some(((at / whole).clamp(0.0, 1.0) * 60.0).round() / 60.0)
        });
    }
    card.art = super::forms::art(pin, &card, on);
    card
}

fn clock(card: &mut Card, style: &Style, on: &Sight) {
    let cycle = style.text("hourCycle");
    let label = if style.not_off("showDate") {
        on.words.date(&on.now)
    } else {
        String::new()
    };
    let value = on.words.time(&on.now, cycle, style.on("showSeconds"));
    card.body = Body::Lines { value, label };
}

pub(crate) fn degrees(celsius: Option<f32>, units: &str) -> String {
    celsius.map_or("—".into(), |c| {
        let degrees = if units == "fahrenheit" {
            c * 9.0 / 5.0 + 32.0
        } else {
            c
        };
        // Never "-0".
        format!("{}°", degrees.round() + 0.0)
    })
}

/// Where a weather card looks, as it is asked for.
pub(crate) fn weather_place(pin: &PinnedApp) -> Option<(String, f64, f64)> {
    let style = Style::of(pin);
    let (latitude, longitude) = (style.number("latitude")?, style.number("longitude")?);
    (widget_of(pin) == "weather").then(|| (format!("{latitude},{longitude}"), latitude, longitude))
}

fn weather(card: &mut Card, style: &Style, on: &Sight) {
    let (Some(latitude), Some(longitude)) = (style.number("latitude"), style.number("longitude"))
    else {
        card.body = Body::Lines {
            value: "—".into(),
            label: on.words.get("focus.noCity").into(),
        };
        return;
    };
    let units = style.text("units");
    let city = match style.text("city") {
        "" => on.words.get("w.weather"),
        city => city,
    };
    let known = on.seen.weather.get(&format!("{latitude},{longitude}"));
    let mut label = city.to_string();
    let value = match known {
        Some(Ok(now)) => {
            if now.temperature_max.is_some() && now.temperature_min.is_some() {
                label += &format!(
                    " · {}/{}",
                    degrees(now.temperature_max, units),
                    degrees(now.temperature_min, units)
                );
            }
            degrees(now.temperature_2m, units)
        }
        Some(Err(())) => on.words.get("focus.weatherError").into(),
        None => "…".into(),
    };
    card.hint = format!("{city} · Open-Meteo");
    card.body = Body::Lines { value, label };
}

/// Seconds a timer has left.
pub(crate) fn left(style: &Style, now: i64) -> i64 {
    let whole = style
        .number("minutes")
        .filter(|m| *m != 0.0)
        .unwrap_or(25.0);
    let whole = whole.clamp(1.0, 180.0) * 60.0;
    match style.number("endsAt").filter(|end| *end != 0.0) {
        Some(end) => ((end - now as f64) / 1000.0).ceil().max(0.0) as i64,
        None => style.number("remaining").unwrap_or(whole).max(0.0) as i64,
    }
}

/// One that repeats is only done for the day it was ticked off.
pub(crate) fn done(task: &Value, today: &str) -> bool {
    let repeats = task["remind"]["days"]
        .as_array()
        .is_some_and(|days| !days.is_empty());
    task["done"] == true && (!repeats || task["doneOn"] == today)
}

fn focus(card: &mut Card, style: &Style, on: &Sight) {
    let seconds = left(style, on.now.ms);
    let runs = style.number("endsAt").is_some_and(|end| end != 0.0);
    let today = on.now.date();
    let tasks = style.list("tasks");
    let next = tasks.iter().find(|task| !done(task, &today));
    let next = next.map(|task| {
        let text = task["text"].as_str().unwrap_or("");
        match task["remind"]["at"].as_str() {
            Some(at) => format!("{at} · {text}"),
            None => text.to_string(),
        }
    });
    let time = format!("{:02}:{:02}", seconds / 60, seconds % 60);
    let name = on.words.get("w.focus");
    // Stopped halfway: what is left is what matters.
    let waits = style.number("remaining").is_some_and(|left| left > 0.0);
    let (label, value) = if runs && seconds == 0 {
        card.alarm = true;
        (on.words.get("focus.finished").into(), time)
    } else if runs || waits {
        (next.unwrap_or_else(|| name.into()), time)
    } else if !tasks.is_empty() {
        let ticked = tasks.iter().filter(|task| done(task, &today)).count();
        (
            next.unwrap_or_else(|| on.words.get("focus.allDone").into()),
            format!("{ticked}/{}", tasks.len()),
        )
    } else {
        (name.into(), time)
    };
    card.buttons = match runs && seconds > 0 {
        true => &[Push::Wait, Push::Five],
        false => &[Push::Begin, Push::Five],
    };
    card.body = Body::Lines { value, label };
}

fn system(card: &mut Card, style: &Style, on: &Sight) {
    let load = on.seen.load.clone().unwrap_or_default();
    let mut hint = Vec::new();
    let mut rings = Vec::new();
    let mut rates = None;
    for metric in metrics(style) {
        if metric == "net" {
            let [down, up] = [rate(load.net_down_kbps), rate(load.net_up_kbps)];
            hint.push(format!("{}: ↓ {down} · ↑ {up}", on.words.get("w.net")));
            rates = Some([format!("↓ {down}"), format!("↑ {up}")]);
            continue;
        }
        let (name, value) = match metric {
            "cpu" => ("CPU", load.cpu),
            "ram" => ("RAM", load.mem),
            _ => (on.words.get("w.disk"), load.disk),
        };
        hint.push(format!("{name} {}%", value.round()));
        rings.push(percent_ring(
            value,
            "",
            metric_glyph(metric),
            accent(metric),
        ));
    }
    if on.seen.load.is_some() {
        card.hint = hint.join(" · ");
    }
    card.body = Body::Rings {
        rings,
        rates,
        name: None,
    };
}

type Fill<'a> = &'a mut dyn FnMut(&mut Card, Ring, &str);

/// What a device says of itself in a line: its battery, that it is charging, or
/// that it is off and what it had.
pub(crate) fn told_of(device: &Device, words: &Words) -> String {
    let level = format!("{:.0}%", device.level);
    match (device.away, device.mute) {
        (true, true) => words.get("dev.off").into(),
        (true, false) => words.with("dev.offLevel", "level", &level),
        (false, true) => words.get("dev.on").into(),
        _ if device.charging => format!("{level} · {}", words.get("dev.charging")),
        _ => level,
    }
}

fn devices(
    card: &mut Card,
    style: &Style,
    own: Option<Rgb>,
    all: &[Device],
    on: &Sight,
    ring: Fill,
) -> bool {
    let name = style.text("device");
    let ring_of = |device: &Device| {
        let glyph = if device.charging {
            "zap"
        } else {
            device.glyph()
        };
        if device.mute {
            return word_ring(
                "",
                glyph,
                own.unwrap_or(if device.away { GREY } else { GREEN }),
            );
        }
        let tint = if device.away {
            GREY
        } else {
            battery_colour(device.level, device.charging)
        };
        percent_ring(device.level, "", glyph, own.unwrap_or(tint))
    };
    if !name.is_empty() {
        let glyph = match style.text("deviceKind") {
            "mouse" => "mouse",
            "keyboard" => "device-keyboard",
            "gamepad" => "gamepad",
            _ => "headphones",
        };
        let label = short_name(name, 14);
        let Some(mine) = own_device(all, name, style.text("deviceKind")) else {
            ring(card, word_ring("", glyph, own.unwrap_or(GREY)), &label);
            card.hint = format!("{name} · {}", on.words.get("dev.off"));
            card.dim = true;
            return false;
        };
        let label = match mine.charging {
            true => format!(
                "{} · {}",
                short_name(&mine.name, 14),
                on.words.get("dev.charging")
            ),
            false => short_name(&mine.name, 14),
        };
        ring(card, ring_of(mine), &label);
        card.hint = format!("{} · {}", mine.name, told_of(mine, on.words));
        card.dim = mine.away;
        card.alarm = empty(mine);
        return !mine.away;
    }
    let here: Vec<&Device> = all.iter().filter(|one| !one.away).collect();
    let Some(first) = here.first() else {
        // Nothing is on: the one that was here last, asleep.
        let last = all.first();
        let glyph = last.map_or("headphones", Device::glyph);
        let label = on.words.get("w.devices");
        ring(card, word_ring("", glyph, own.unwrap_or(GREY)), label);
        let last = last.map(|one| format!("\n{} · {}", one.name, told_of(one, on.words)));
        card.hint = format!(
            "{}{}",
            on.words.get("w.devicesNone"),
            last.unwrap_or_default()
        );
        card.dim = true;
        return false;
    };
    // As many at once as fit; a card of one goes from one to another.
    let fits =
        usize::from(style.number("span").map_or(SOME_DEVICES, |span| span as u8)).clamp(1, 3);
    if fits > 1 && here.len() > 1 {
        card.body = Body::Rings {
            rings: here.iter().take(fits).map(|one| ring_of(one)).collect(),
            rates: None,
            name: None,
        };
    } else {
        let shown = match style.not_off("rotate") {
            true => here[on.turn % here.len()],
            false => first,
        };
        let label = match shown.charging {
            true => format!("{} · {}", shown.name, on.words.get("dev.charging")),
            false => shown.name.clone(),
        };
        ring(card, ring_of(shown), &label);
    }
    let lines = here
        .iter()
        .map(|one| format!("{} · {}", one.name, told_of(one, on.words)));
    card.hint = lines.collect::<Vec<_>>().join("\n");
    card.alarm = here.iter().any(|one| empty(one));
    true
}

/// Nearly without battery, and not by one stray reading.
fn empty(device: &Device) -> bool {
    let told = !device.away && !device.mute && !device.charging;
    told && device.level <= 10.0 && device.settled != Some(false)
}

/// The local moment of a time in seconds, from the one that is known now.
pub(crate) fn local(at: i64, now: &Now) -> Option<Now> {
    if at <= 0 {
        return None;
    }
    let today = i64::from(now.hour) * 60 + i64::from(now.minute);
    let minutes = today + (at * 1000 - now.ms).div_euclid(60_000);
    let (days, minute) = (minutes.div_euclid(1440), minutes.rem_euclid(1440));
    Some(Now {
        weekday: (i64::from(now.weekday) + days).rem_euclid(7) as u8,
        hour: (minute / 60) as u8,
        minute: (minute % 60) as u8,
        ..*now
    })
}

/// Every line of the hint of OpenCode: what it does, its plan and its days.
fn coding_lines(on: &Sight) -> Vec<String> {
    let (words, coding) = (on.words, &on.seen.coding);
    let mut all = vec![format!(
        "OpenCode · {}",
        super::minds::state(on.seen, &on.now, words).0
    )];
    for one in &coding.windows {
        let of = match one.label.as_str() {
            "week" => words.get("w.aiWeek"),
            "month" => words.get("w.aiMonth"),
            other => other,
        };
        let left = (100.0 - one.percent).clamp(0.0, 100.0);
        let when = local(one.resets_at, &on.now).map(|when| words.weekday_time(&when));
        let when = when.map(|when| words.with("w.aiResets", "time", &when));
        let left = format!("{of} · {left:.0}% {}", words.get("w.aiRemaining"));
        all.push(
            [Some(left), when]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
        );
    }
    if let Some(today) = coding.days.last() {
        let used = words.with("w.aiTokens", "n", &tokens(today.tokens));
        let cost = super::minds::dollars(today.cost);
        let used = [Some(used), cost].into_iter().flatten().collect::<Vec<_>>();
        all.push(format!(
            "{} · {}",
            words.get("opencode.today"),
            used.join(" · ")
        ));
    }
    all
}

fn coding(card: &mut Card, style: &Style, own: Option<Rgb>, on: &Sight, ring: Fill) -> bool {
    let (words, coding) = (on.words, &on.seen.coding);
    let glyph = "ai-opencode";
    let works = on.seen.works.0 == "working";
    let most = coding
        .windows
        .iter()
        .max_by(|a, b| a.percent.total_cmp(&b.percent));
    let today = coding.days.last();
    let plan = most.filter(|_| style.text("shows") != "today" || today.is_none());
    let (circle, says) = match (plan, today) {
        (Some(most), _) => {
            let left = (100.0 - most.percent).clamp(0.0, 100.0);
            let tint = own.unwrap_or_else(|| spent_colour(most.percent));
            (
                percent_ring(left, "%", glyph, tint),
                words.get("w.aiRemaining"),
            )
        }
        (None, Some(today)) => {
            let used = tokens(today.tokens).replace(' ', "");
            let tint = own.unwrap_or(GREEN);
            (word_ring(&used, glyph, tint), words.get("opencode.today"))
        }
        (None, None) => {
            ring(card, word_ring("", glyph, own.unwrap_or(GREY)), "OpenCode");
            let says = match coding.key {
                true => "opencode.noPlan",
                false => "opencode.connectHint",
            };
            card.hint = format!("OpenCode\n{}", words.get(says));
            card.dim = true;
            return coding.key;
        }
    };
    let says = match works {
        true => words.get("opencode.works"),
        false => says,
    };
    ring(card, circle, &format!("OpenCode · {says}"));
    card.mark = works.then_some("agent-working");
    card.hint = coding_lines(on).join("\n");
    card.alarm = on.seen.works.0 == "error" || most.is_some_and(|most| most.percent >= 95.0);
    true
}

/// What follows the first line of the note that is open.
pub(crate) fn second(style: &Style) -> Option<String> {
    let whole = super::scribbles::active(&style.whole()).text;
    let mut lines = whole.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.nth(1).map(str::to_string)
}

/// The first line of the note that is open, and how many there are.
fn note(style: &Style) -> (String, usize) {
    let notes = style.list("notes");
    let first = |text: &str| {
        text.lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("")
            .to_string()
    };
    if notes.is_empty() {
        return (first(style.text("note")), 1);
    }
    let open = style.text("activeNote");
    let shown = notes
        .iter()
        .find(|note| !open.is_empty() && note["id"] == open)
        .or_else(|| {
            notes
                .iter()
                .max_by_key(|note| note["at"].as_f64().unwrap_or(0.0) as i64)
        });
    let text = shown.and_then(|note| note["text"].as_str()).unwrap_or("");
    (first(text), notes.len())
}

#[cfg(test)]
mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;
    use serde_json::json;

    fn pin(widget: &str, style: Value) -> PinnedApp {
        serde_json::from_value(
            json!({ "id": widget, "kind": "widget", "widget": widget, "style": style }),
        )
        .unwrap()
    }
    fn shown(widget: &str, style: Value, seen: &Readings) -> Card {
        let on = Sight {
            now: NOW,
            words: words("en"),
            seen,
            turn: 0,
            ignored: &["b@2".into()],
            player: None,
            pins: &[],
            week_start: 1,
        };
        card(&pin(widget, style), &on)
    }
    /// "72 battery" for a ring, "04:05 PM | Wed, Dec 23" for two lines.
    fn brief(card: &Card) -> String {
        match &card.body {
            Body::Rings { rings, rates, name } => {
                let mut said: Vec<String> = rings
                    .iter()
                    .map(|ring| format!("{} {}", ring.text, ring.glyph))
                    .collect();
                said.extend(rates.iter().flatten().cloned());
                said.extend(name.clone());
                said.join(", ")
            }
            Body::Lines { value, label } => format!("{value} | {label}"),
            Body::Note {
                title, line, count, ..
            } => format!("{title}: {line} ({count})"),
            Body::Player { title, artist, .. } => format!("{title} by {artist}"),
            Body::Helper(state, says) => format!("{state:?} {}: {}", says[0], says[1]),
        }
    }
    fn of<T: serde::de::DeserializeOwned>(value: Value) -> T {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn five_minutes_more_only_where_they_fit() {
        let size = 56.0;
        assert_eq!(go_five(size * 2.0 + 8.0, size), None);
        let [x, _, w, _] = go_five(size * 3.0 + 16.0, size).unwrap();
        let [go, ..] = go_button(size * 3.0 + 16.0, size);
        assert!(x > size * 1.35 && x + w < go);
    }

    #[test]
    fn what_can_be_pressed_is_large_and_leaves_room_to_open_it() {
        let (volume, timer) = (
            [Push::Softer, Push::Mute, Push::Louder],
            [Push::Wait, Push::Five],
        );
        assert!(pushes(&volume, 48.0, 48.0).is_empty(), "an icon wide: none");
        assert_eq!(pushes(&volume, 102.0, 48.0)[0].0, Push::Mute);
        for (all, wide, many) in [
            (&volume[..], 156.0, 3),
            (&volume[..], 102.0, 1),
            (&timer[..], 102.0, 1),
            (&timer[..], 156.0, 2),
        ] {
            let places = pushes(all, wide, 48.0);
            assert_eq!(places.len(), many, "{wide}");
            assert!(places[0].1[0] >= 48.0, "what it says is seen, and opens it");
            for (nth, (_, [x, y, w, h])) in places.iter().enumerate() {
                assert!(x + w <= wide && *y >= 0.0 && y + h <= 48.0);
                assert!(*w >= 28.0 && *h >= 28.0);
                if let Some((_, next)) = places.get(nth + 1) {
                    assert!(x + w < next[0]);
                }
            }
        }
    }

    #[test]
    fn a_widget_is_as_long_as_its_end_is_pulled() {
        assert_eq!(
            pulled(1, 20.0, 54.0),
            1,
            "a hand that shakes changes nothing"
        );
        assert_eq!(pulled(1, 28.0, 54.0), 2);
        assert_eq!(pulled(1, 400.0, 54.0), 3);
        assert_eq!(pulled(3, -60.0, 54.0), 2);
        assert_eq!(pulled(2, -400.0, 54.0), 1);
    }

    #[test]
    fn what_changes_with_the_time() {
        let none = Readings::default();
        let said = |widget, style| brief(&shown(widget, style, &none));
        assert_eq!(said("clock", json!({})), "04:05 PM | Wed, Dec 23");
        assert_eq!(
            said(
                "clock",
                json!({ "showDate": false, "hourCycle": "24", "showSeconds": true })
            ),
            "16:05:09 | "
        );
        assert_eq!(said("calendar", json!({})), "23 | Dec Wed");
        assert_eq!(said("focus", json!({ "minutes": 50 })), "50:00 | Focus");
        let running = json!({ "endsAt": NOW.ms + 61_000, "tasks": [
            { "text": "Mail", "done": true }, { "text": "Call Ana", "remind": { "at": "17:30" } } ] });
        assert_eq!(said("focus", running), "01:01 | 17:30 · Call Ana");
        let over = shown("focus", json!({ "endsAt": NOW.ms - 5 }), &none);
        assert!(over.alarm && brief(&over).starts_with("00:00"));
        // One that repeats was ticked off yesterday.
        let again = json!({ "tasks": [{ "text": "Water", "done": true, "doneOn": "2026-12-22", "remind": { "at": "9:00", "days": [1, 3] } }] });
        assert_eq!(said("focus", again), "0/1 | 9:00 · Water");
        // An old name still works.
        assert_eq!(said("timer", json!({})), "25:00 | Focus");
    }

    #[test]
    fn the_weather_of_the_city_that_was_chosen() {
        let mut seen = Readings::default();
        let place = json!({ "city": "Madrid", "latitude": 40.4, "longitude": -3.7 });
        assert_eq!(
            brief(&shown("weather", json!({}), &seen)),
            "— | Choose a city"
        );
        assert_eq!(brief(&shown("weather", place.clone(), &seen)), "… | Madrid");
        let now = json!({ "temperature_2m": 7.6, "temperature_max": 11.0, "temperature_min": 2.4 });
        seen.weather.insert("40.4,-3.7".into(), Ok(of(now)));
        assert_eq!(
            brief(&shown("weather", place.clone(), &seen)),
            "8° | Madrid · 11°/2°"
        );
        let mut far = place;
        far["units"] = "fahrenheit".into();
        assert_eq!(
            brief(&shown("weather", far, &seen)),
            "46° | Madrid · 52°/36°"
        );
    }

    #[test]
    fn a_battery_changes_colour_and_asks_for_help() {
        let at = |level, charging| {
            let seen = Readings {
                battery: Some(Some((level, charging))),
                ..Default::default()
            };
            shown("battery", json!({}), &seen)
        };
        assert_eq!(brief(&at(72.0, false)), "72 battery");
        assert_eq!((at(72.0, false).tint, at(40.0, false).tint), (GREEN, AMBER));
        assert!(at(8.0, false).alarm && at(8.0, false).tint == RED);
        assert!(!at(8.0, true).alarm && brief(&at(8.0, true)) == "8 zap");
        // A colour picked by hand stays.
        let mine = Readings {
            battery: Some(Some((8.0, false))),
            ..Default::default()
        };
        let mine = shown("battery", json!({ "color": "#123456" }), &mine);
        assert_eq!(mine.tint, [0x12, 0x34, 0x56]);
        // A PC without one: away only if that was asked.
        let none = Readings {
            battery: Some(None),
            ..Default::default()
        };
        assert!(!shown("battery", json!({}), &none).gone);
        assert!(shown("battery", json!({ "hideWhenUnavailable": true }), &none).gone);
        assert!(
            !shown(
                "battery",
                json!({ "hideWhenUnavailable": true }),
                &Readings::default()
            )
            .gone
        );
    }

    #[test]
    fn a_name_that_does_not_fit_is_a_glyph_and_never_half_a_word() {
        let (tight, small, room) = ([false, false], [false, true], [true, true]);
        assert_eq!(lay("Games", true, room), Lay::Both);
        assert_eq!(lay("Madrid", false, tight), Lay::Both, "a wide one is read");
        assert_eq!(lay("—", true, small), Lay::Glyph);
        assert_eq!(lay("—", true, room), Lay::Glyph, "a dash says nothing");
        assert_eq!(lay("12°", true, small), Lay::Value);
        assert_eq!(lay("On", true, small), Lay::GlyphAndValue);
        assert_eq!(lay("A very long network", true, tight), Lay::Glyph);
        for widget in ["lighting", "wifi", "bluetooth", "weather", "winsettings"] {
            assert!(super::super::words::glyph(glyph_of(widget)).is_some());
        }
    }

    #[test]
    fn a_download_says_how_it_goes_on_its_card() {
        let words = words("en");
        let told = |state, percent, title: &str, path: &str| {
            let now = DownloadEvent {
                state,
                percent,
                title: title.into(),
                path: path.into(),
                ..Default::default()
            };
            Told::download(&now, words)
        };
        let going = told(Goes::On, 41.6, "Song", "");
        assert_eq!(
            (going.percent, going.hint.as_str()),
            (Some(42.0), "Song · 42%")
        );
        let unknown = told(Goes::On, -1.0, "", "");
        assert_eq!((unknown.percent, unknown.value.as_str()), (None, "…"));
        let done = told(Goes::Done, 100.0, "", "C:\\Music\\a.mp3");
        assert!(done.hint.ends_with("a.mp3"), "{}", done.hint);
        assert_eq!(told(Goes::Stopped, 0.0, "", ""), Told::default());
    }

    #[test]
    fn devices_take_turns_or_one_has_its_own_card() {
        let seen = Readings {
            devices: Some(of(json!([
                { "name": "Logitech G502 X", "level": 9, "kind": "mouse" },
                { "name": "SteelSeries Arctis Nova 7 (Wireless)", "level": 80, "kind": "headset", "charging": true } ]))),
            ..Default::default()
        };
        let all = shown("devices", json!({ "span": 2 }), &seen);
        assert_eq!(brief(&all), "9 mouse, 80 zap", "both, side by side");
        let first = shown("devices", json!({ "span": 1 }), &seen);
        assert_eq!(brief(&first), "9 mouse");
        assert!(all.alarm && all.hint.lines().count() == 2);
        let one = json!({ "device": "Arctis Nova 7 Wireless", "deviceKind": "headset", "span": 2 });
        assert_eq!(
            brief(&shown("devices", one, &seen)),
            "80 zap, Arctis Nova 7 · Charging"
        );
        let gone = shown("devices", json!({ "device": "Keychron K2" }), &seen);
        assert_eq!(brief(&gone), " headphones");
        assert!(gone.dim);
    }

    #[test]
    fn a_device_that_is_off_says_so_and_what_it_had() {
        let mut seen = Readings {
            devices: Some(of(json!([
                { "name": "MX Keys", "level": 0, "kind": "keyboard", "mute": true },
                { "name": "WH-1000XM5", "level": 62, "kind": "headset", "away": true } ]))),
            ..Default::default()
        };
        let off = shown(
            "devices",
            json!({ "device": "WH-1000XM5", "span": 2 }),
            &seen,
        );
        assert_eq!(brief(&off), "62 headphones, WH-1000XM5");
        assert!(
            off.dim && !off.alarm && off.hint.contains("Off · it had 62%"),
            "{}",
            off.hint
        );
        // Of all of them, the one that is here.
        let all = shown("devices", json!({}), &seen);
        assert!(
            all.hint == "MX Keys · Connected" && !all.dim,
            "{}",
            all.hint
        );
        let rest = seen.devices.as_mut().map(|all| all.remove(0));
        assert!(rest.is_some());
        let none = shown("devices", json!({}), &seen);
        assert!(
            none.dim && none.hint.contains("WH-1000XM5"),
            "{}",
            none.hint
        );
    }

    #[test]
    fn the_pc_and_its_network() {
        let seen = Readings {
            load: Some(of(
                json!({ "cpu": 12.4, "mem": 61, "disk": 80, "net_down_kbps": 2048, "net_up_kbps": 90 }),
            )),
            ..Default::default()
        };
        let all = json!({ "metrics": ["net", "ram", "cpu"] });
        assert_eq!(cells(&pin("system", all.clone())), 4);
        let card = shown("system", all, &seen);
        assert_eq!(brief(&card), "12 cpu, 61 memory, ↓ 2.0 MB/s, ↑ 90 KB/s");
        assert_eq!(cells(&pin("cpu", json!({}))), 2, "it shows two by default");
        assert_eq!(cells(&pin("clock", json!({ "span": 3 }))), 3);
        assert_eq!(cells(&pin("media", json!({}))), 3);
        assert_eq!(cells(&pin("volume", json!({}))), 1);
    }

    #[test]
    fn what_is_left_of_the_plan_and_what_was_used() {
        let mut seen = Readings {
            coding: of(
                json!({ "here": true, "key": true, "days": [{ "tokens": 9_000 }, { "tokens": 1_260_000, "cost": 4_200 }], "windows": [
                { "label": "5h", "percent": 30, "resets_at": NOW.ms / 1000 + 3600 }, { "label": "week", "percent": 62 } ] }),
            ),
            ..Default::default()
        };
        let card = shown("ai", json!({ "span": 2 }), &seen);
        assert_eq!(brief(&card), "38% ai-opencode, OpenCode · left");
        assert_eq!((card.tint, card.mark), (AMBER, None));
        assert!(
            card.hint.contains("5h · 70% left · resets Wed 05:05 PM"),
            "{}",
            card.hint
        );
        assert!(
            card.hint.contains("Today · 1.3 M tokens · $0.42"),
            "{}",
            card.hint
        );
        let today = json!({ "shows": "today", "span": 2 });
        assert_eq!(
            brief(&shown("ai", today, &seen)),
            "1.3M ai-opencode, OpenCode · Today"
        );
        seen.works = ("working".into(), NOW.ms - 60_000);
        let busy = shown("ai", json!({ "span": 2 }), &seen);
        assert!(busy.mark.is_some() && busy.hint.contains("Working · 1 min"));
        // With nothing known of it there is no number.
        let none = shown("ai", json!({}), &Readings::default());
        assert!(
            none.dim && brief(&none) == " ai-opencode",
            "{}",
            brief(&none)
        );
    }

    #[test]
    fn what_was_copied_noted_played_and_updated() {
        let mut seen = Readings {
            copied: of(json!({ "count": 12, "preview": "  one\n two  " })),
            updates: Some(Some(of(json!([
                { "id": "a", "name": "A", "current": "1", "available": "2" }, { "id": "b", "name": "B", "current": "1", "available": "2" } ])))),
            ..Default::default()
        };
        assert_eq!(
            brief(&shown("clipboard", json!({}), &seen)),
            "Clipboard: one two (12)"
        );
        assert_eq!(
            brief(&shown("updates", json!({}), &seen)),
            "1 refresh",
            "one was dismissed"
        );
        let notes = json!({ "notes": [{ "id": "x", "text": "Old", "at": 1 }, { "id": "y", "text": "\n New ", "at": 2 }] });
        assert_eq!(
            brief(&shown("notes", notes, &seen)),
            "Note: New · 2 notes (0)"
        );
        assert_eq!(
            brief(&shown("media", json!({}), &seen)),
            "Nothing playing by Media"
        );
        seen.media = Some(of(
            json!({ "title": "Song", "artist": "", "playing": true }),
        ));
        assert_eq!(brief(&shown("media", json!({}), &seen)), "Song by Media");
    }
}
