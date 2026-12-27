//! The one thing worth a glance on the notch at rest, and when it steps out of
//! the way. This is what is there while its card is closed.
use super::card::{Agent, Kept};
use super::cards::Media;
use super::notes::Tone;
use super::words::Words;
use crate::capture_use::CaptureUse;
use crate::colour::Rgb;
use crate::config::{Config, PinnedApp};
use crate::plugin_tools::{DownloadEvent, Goes};
use crate::watch::screen::Screen;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

const SONG: Duration = Duration::from_secs(5);
const VOLUME: Duration = Duration::from_secs(2);
const CHARGE: Duration = Duration::from_millis(2500);
const CAPTURE: Duration = Duration::from_millis(3500);
const FAILED: Duration = Duration::from_secs(4);
const NUDGE: Duration = Duration::from_secs(4);
const LINGER: Duration = Duration::from_millis(900);
const PAUSED: Duration = Duration::from_secs(60);
/// A timer and a download at once take turns.
const TURN_MS: i64 = 6000;
const DONE_MS: i64 = 60_000;

pub(crate) const CAMERA: Rgb = [63, 169, 95];
pub(crate) const MICROPHONE: Rgb = [232, 163, 23];

impl Said {
    /// For who cannot see it.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn told(&self) -> String {
        [self.name.as_str(), &self.value].join(" ").trim().into()
    }
}

/// What it says, all in one line.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Said {
    pub glyph: &'static str,
    pub tone: Option<Rgb>,
    pub name: String,
    pub value: String,
    /// How far it is: what is behind the words goes that far.
    pub part: Option<f32>,
}

/// What it says of what it shows.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn said(glance: &Glance, words: &Words) -> Said {
    let part = |level: f32| Some((level / 100.0).clamp(0.0, 1.0));
    let percent = |level: f32| format!("{}%", level.round());
    let new = |glyph, tone: Option<Tone>| Said {
        glyph,
        tone: tone.map(Tone::colour),
        name: String::new(),
        value: String::new(),
        part: None,
    };
    match glance {
        Glance::Volume { muted: true, .. } => Said {
            name: words.get("notch.muted").into(),
            ..new("volume-x", Some(Tone::News))
        },
        Glance::Volume { level, .. } => Said {
            name: words.get("w.volume").into(),
            value: percent(*level),
            part: part(*level),
            ..new("volume", Some(Tone::News))
        },
        Glance::Charging(level) => Said {
            name: words.get("notch.charging").into(),
            value: percent(*level),
            part: part(*level),
            ..new("battery", Some(Tone::Done))
        },
        Glance::Battery(level) => Said {
            name: words.get("w.battery").into(),
            value: percent(*level),
            part: part(*level),
            ..new("battery", Some(Tone::Danger))
        },
        // The colours Windows gives them.
        Glance::Capture { names, camera } => Said {
            name: names.clone(),
            tone: Some(if *camera { CAMERA } else { MICROPHONE }),
            ..new(if *camera { "camera" } else { "mic" }, None)
        },
        Glance::Song { title, film, .. } => Said {
            name: title.clone(),
            ..new(if *film { "play" } else { "music" }, None)
        },
        Glance::Rest(rest) => Said {
            name: rest.name.clone(),
            value: rest.value.clone(),
            ..new(rest.glyph, None)
        },
        Glance::Timer { left, part } => Said {
            name: format!("{}:{:02}", left / 60, left % 60),
            part: Some(*part),
            ..new("timer", Some(Tone::Yours))
        },
        Glance::Download { failed: true, .. } => Said {
            name: words.get("dl.failed").into(),
            ..new("download", Some(Tone::Danger))
        },
        Glance::Download { percent: at, .. } => Said {
            name: at.map_or("…".into(), percent),
            part: at.and_then(part),
            ..new("download", Some(Tone::News))
        },
        Glance::Done => Said {
            name: words.get("notch.focusDone").into(),
            ..new("check", Some(Tone::Done))
        },
        Glance::Tray(count) => Said {
            name: count.to_string(),
            ..new("tray", None)
        },
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Glance {
    Volume {
        level: f32,
        muted: bool,
    },
    Charging(f32),
    Capture {
        names: String,
        camera: bool,
    },
    Battery(f32),
    /// Its cover, and its title while it introduces itself.
    Song {
        art: String,
        title: String,
        film: bool,
    },
    Timer {
        left: i64,
        part: f32,
    },
    /// None: it does not say how long it is.
    Download {
        percent: Option<f32>,
        failed: bool,
    },
    Done,
    Tray(usize),
    /// Nothing happens, and this is what somebody wants there then.
    Rest(super::rests::Rest),
}

/// What is let be seen and done, on the notch, of what plays.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Lets {
    Nothing,
    See,
    /// Its buttons. Of a film only the pause: another one takes a person to
    /// the next episode.
    Keys,
    /// And its bar, dragged. A film was taken to its middle by a click that
    /// was for the notch, so nobody has it without asking for it.
    All,
}
impl Lets {
    /// Before there were two kinds one switch was for both: "media".
    pub(crate) fn of(live: &Map<String, Value>, film: bool) -> Self {
        let own = live.get(if film { "film" } else { "song" });
        match own.and_then(Value::as_str) {
            Some("off") => Self::Nothing,
            Some("see") => Self::See,
            Some("all") => Self::All,
            None if live.get("media") == Some(&Value::Bool(false)) => Self::Nothing,
            _ => Self::Keys,
        }
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Nothing => "off",
            Self::See => "see",
            Self::Keys => "keys",
            Self::All => "all",
        }
    }
}

impl Glance {
    /// Where the notch hides, only what needs one now gets through.
    fn urgent(&self) -> bool {
        match self {
            Self::Battery(level) => *level <= 10.0,
            Self::Volume { .. } | Self::Charging(_) | Self::Done | Self::Capture { .. } => true,
            _ => false,
        }
    }
    /// Something plays, and is seen to.
    pub(super) fn dances(&self) -> bool {
        matches!(self, Self::Song { film: false, .. })
    }
    /// It moves by itself: how soon it looks different.
    pub(crate) fn ticks(&self) -> Option<Duration> {
        match self {
            Self::Song { film: false, .. } | Self::Download { percent: None, .. } => {
                Some(Duration::from_millis(50))
            }
            Self::Timer { .. } => Some(Duration::from_secs(1)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Presence {
    Here,
    /// Smaller and fainter, over a maximized window.
    Slim,
    Away,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Shape {
    #[default]
    Tab,
    Capsule,
    Dot,
}

/// A value that is there until some moment.
type Until<T> = Option<(T, Instant)>;

/// What the notch knows.
#[derive(Default)]
pub(crate) struct Sight {
    pub shape: Shape,
    /// On the top or the bottom: only there it has room for words.
    pub wide: bool,
    pub hover: bool,
    visibility: String,
    pub(super) live: Map<String, Value>,
    song_stays: bool,
    pub(super) agents_shown: bool,
    focus: Vec<(i64, f64)>,
    pub place: &'static str,
    pub screen: Screen,
    media: Option<Media>,
    heard: Option<Instant>,
    /// When the song was read.
    read: Option<Instant>,
    song: Option<Instant>,
    battery: Option<(f32, bool)>,
    volume: Option<(f32, bool)>,
    charge: Until<f32>,
    turned: Until<(f32, bool)>,
    using: BTreeSet<(bool, String)>,
    started: Until<BTreeSet<(bool, String)>>,
    download: Option<(String, Option<f32>)>,
    /// What is being downloaded, or was when it failed: its id and its name.
    pub(super) loading: Option<(String, String)>,
    /// What to do after a block of focus.
    pub(super) next_task: Option<String>,
    failed: Option<Instant>,
    pub tray: Vec<Kept>,
    /// Windows is holding notifications.
    pub quiet: bool,
    pub agents: Vec<Agent>,
    near: bool,
    left: Option<Instant>,
    nudged: Option<Instant>,
    pub(super) rest: Option<super::rests::Rest>,
    /// It is not taken to another edge by hand.
    pub(super) fixed: bool,
    /// The download is stopped by who says it twice: until then it is asked.
    pub(super) stops: Option<Instant>,
}

fn after(at: Option<Instant>, now: Instant) -> bool {
    at.is_some_and(|at| now < at)
}

impl Sight {
    pub(crate) fn follow(&mut self, cfg: &Config) {
        fn timers(pins: &[PinnedApp], into: &mut Vec<(i64, f64)>) {
            for pin in pins {
                timers(&pin.children, into);
                if pin.widget.as_deref() != Some("focus") {
                    continue;
                }
                let style = pin.style.as_ref();
                let read = |key: &str| style.and_then(|style| style[key].as_f64());
                if let Some(ends) = read("endsAt").filter(|ends| *ends > 0.0) {
                    into.push((ends as i64, read("minutes").unwrap_or(25.0)));
                }
            }
        }
        fn task(pins: &[PinnedApp]) -> Option<String> {
            pins.iter().find_map(|pin| {
                let tasks = pin
                    .style
                    .as_ref()
                    .and_then(|style| style["tasks"].as_array());
                let own = tasks.filter(|_| pin.widget.as_deref() == Some("focus"));
                let left = own.into_iter().flatten().find(|task| task["done"] != true);
                left.and_then(|task| task["text"].as_str())
                    .map(str::to_string)
                    .or_else(|| task(&pin.children))
            })
        }
        self.next_task = task(&cfg.pinned);
        self.focus.clear();
        timers(&cfg.pinned, &mut self.focus);
        self.shape = match cfg.notch_mode.as_str() {
            "floating" => Shape::Capsule,
            "smart" => Shape::Dot,
            _ => Shape::Tab,
        };
        self.wide = !matches!(cfg.edge.as_str(), "left" | "right");
        self.hover = cfg.notch_trigger == "hover";
        self.visibility.clone_from(&cfg.notch_visibility);
        self.live.clone_from(&cfg.notch_live);
        self.song_stays = cfg.notch_music == "playing";
        self.agents_shown = cfg.notch_agents;
        self.fixed = !cfg.takes("dragBar");
    }

    fn shows(&self, what: &str) -> bool {
        self.live.get(what) != Some(&Value::Bool(false))
    }

    /// What plays is told there, if it is of a kind that somebody wants told.
    fn tells(&self, media: &Media) -> bool {
        Lets::of(&self.live, media.film()) != Lets::Nothing
    }

    pub(crate) fn media(&mut self, next: Option<Media>, now: Instant) {
        let name = |media: &Option<Media>| {
            let media = media.as_ref().filter(|media| media.playing)?;
            Some((media.title.clone(), media.artist.clone()))
        };
        let (was, is) = (name(&self.media), name(&next));
        if was.is_some() || is.is_some() || self.heard.is_none() {
            self.heard = Some(now);
        }
        let told = next.as_ref().is_some_and(|media| self.tells(media));
        if is.is_some() && is != was && told && !self.watching() {
            self.song = Some(now + SONG);
            if was.is_some() && !self.yields() {
                self.nudge(now);
            }
        }
        self.media = next;
        self.read = Some(now);
    }

    pub(crate) fn battery(&mut self, next: Option<(f32, bool)>, now: Instant) {
        if let (Some((_, false)), Some((level, true))) = (self.battery, next) {
            self.charge = Some((level, now + CHARGE));
            self.nudge(now);
        }
        self.battery = next;
    }

    pub(crate) fn volume(&mut self, next: Option<(f32, bool)>, now: Instant) {
        let was = std::mem::replace(&mut self.volume, next);
        if let (Some(was), Some(next)) = (was, next) {
            if was != next {
                self.turned = Some((next, now + VOLUME));
            }
        }
    }

    pub(crate) fn capture(&mut self, now_used: &CaptureUse, now: Instant) {
        let cameras = now_used.camera.iter().map(|app| (true, app.clone()));
        let microphones = now_used.microphone.iter().map(|app| (false, app.clone()));
        let using: BTreeSet<_> = cameras.chain(microphones).collect();
        let new: BTreeSet<_> = using.difference(&self.using).cloned().collect();
        if !new.is_empty() {
            self.nudge(now);
        }
        self.started = (!new.is_empty()).then(|| (new, now + CAPTURE));
        self.using = using;
    }

    pub(crate) fn download(&mut self, goes: &DownloadEvent, now: Instant) {
        if goes.runs() {
            let known = self.loading.take().filter(|(own, _)| *own == goes.id);
            let title = (!goes.title.is_empty()).then(|| goes.title.clone());
            let title = title.or(known.map(|(_, title)| title));
            self.loading = Some((goes.id.clone(), title.unwrap_or_default()));
            self.download = Some((goes.id.clone(), goes.part()));
            self.failed = None;
        } else if self
            .download
            .as_ref()
            .is_some_and(|(own, _)| *own == goes.id)
        {
            self.download = None;
            self.failed = (goes.state == Goes::Failed).then(|| now + FAILED);
        }
    }

    pub(crate) fn near(&mut self, near: bool, now: Instant) {
        self.left = (self.near && !near).then(|| now + LINGER);
        self.near = near;
    }

    fn nudge(&mut self, now: Instant) {
        if !self.watching() && self.place != "game" && self.visibility != "always" {
            self.nudged = Some(now + NUDGE);
        }
    }

    /// A video plays in front.
    fn watching(&self) -> bool {
        self.visibility != "always"
            && self.shows("hideVideo")
            && self.place == "video"
            && self.media.as_ref().is_some_and(|media| media.playing)
    }

    /// Over a film or a game it is a dot, or nothing.
    pub(crate) fn screen_is_taken(&self) -> bool {
        self.watching() || (self.visibility != "always" && self.place == "game")
    }

    fn over_maximized(&self) -> &str {
        match self.live.get("overMaximized").and_then(Value::as_str) {
            Some(what @ ("dim" | "full" | "hide")) => what,
            _ => match self.live.get("hideMaximized").and_then(Value::as_bool) {
                Some(true) => "hide",
                Some(false) => "full",
                None => "dim",
            },
        }
    }

    /// The app in front gets the whole edge.
    fn yields(&self) -> bool {
        if self.visibility == "always" || self.place == "creative" {
            return false;
        }
        match self.screen {
            Screen::Free => false,
            Screen::Fullscreen => self.over_maximized() != "full",
            Screen::Maximized => self.over_maximized() == "hide",
        }
    }

    pub(crate) fn presence(&self, now: Instant) -> Presence {
        if self.near || after(self.left, now) || self.visibility == "always" {
            return Presence::Here;
        }
        if self.screen_is_taken() {
            return Presence::Away;
        }
        if self.place == "creative" || after(self.nudged, now) {
            return Presence::Here;
        }
        if self.visibility == "edge" || self.yields() {
            return Presence::Away;
        }
        let dims = self.screen == Screen::Maximized && self.over_maximized() == "dim";
        if dims {
            Presence::Slim
        } else {
            Presence::Here
        }
    }

    /// `clock` is the time in milliseconds.
    pub(crate) fn glance(&self, now: Instant, clock: i64) -> Option<Glance> {
        #[cfg(debug_assertions)]
        if let Some(glance) = super::pretend::glance() {
            return Some(glance);
        }
        if !self.wide || self.screen_is_taken() {
            return None;
        }
        self.idle(now, clock)
            .filter(|glance| !self.yields() || self.place == "code" || glance.urgent())
    }

    fn idle(&self, now: Instant, clock: i64) -> Option<Glance> {
        fn alive<T: Clone>(what: &Until<T>, now: Instant) -> Option<T> {
            let (what, until) = what.as_ref()?;
            (now < *until).then(|| what.clone())
        }
        if let Some((level, muted)) = alive(&self.turned, now).filter(|_| self.shows("volume")) {
            return Some(Glance::Volume { level, muted });
        }
        if let Some(level) = alive(&self.charge, now).filter(|_| self.shows("battery")) {
            return Some(Glance::Charging(level));
        }
        if let Some(new) = alive(&self.started, now).filter(|_| self.shows("capture")) {
            let mut names: Vec<_> = new.iter().map(|(_, name)| name.as_str()).collect();
            names.dedup();
            return Some(Glance::Capture {
                names: names.join(", "),
                camera: new.iter().any(|(camera, _)| *camera),
            });
        }
        let level = match self.battery {
            Some((level, false)) if self.shows("battery") => level,
            _ => 101.0,
        };
        // A nearly flat battery outranks the music; a merely low one waits.
        if level <= 10.0 {
            return Some(Glance::Battery(level));
        }
        if let Some(media) = self.media.as_ref().filter(|media| media.playing) {
            if self.tells(media) && (self.song_stays || after(self.song, now)) {
                let new = after(self.song, now);
                return Some(Glance::Song {
                    art: media.art_id.clone(),
                    title: if new {
                        media.title.clone()
                    } else {
                        String::new()
                    },
                    film: media.film(),
                });
            }
        }
        let going = [self.timer(clock), self.downloading(now)];
        let going: Vec<_> = going.into_iter().flatten().collect();
        if !going.is_empty() {
            return Some(going[(clock / TURN_MS) as usize % going.len()].clone());
        }
        let ended = |(ends, _): &(i64, f64)| *ends <= clock && clock - ends < DONE_MS;
        if self.shows("timer") && self.focus.iter().any(ended) {
            return Some(Glance::Done);
        }
        if level <= 15.0 {
            return Some(Glance::Battery(level));
        }
        if self.keeps_files() {
            return Some(Glance::Tray(self.tray.len()));
        }
        // That somebody listens or looks is told before.
        let rest = self.rest.clone().filter(|_| self.capturing().is_none());
        rest.map(Glance::Rest)
    }

    fn timer(&self, clock: i64) -> Option<Glance> {
        let (ends, minutes) = self.focus.iter().find(|(ends, _)| *ends > clock)?;
        let left = (ends - clock + 999) / 1000;
        let whole = minutes.clamp(1.0, 180.0) * 60.0;
        self.shows("timer").then_some(Glance::Timer {
            left,
            part: (left as f64 / whole).min(1.0) as f32,
        })
    }

    fn downloading(&self, now: Instant) -> Option<Glance> {
        if !self.shows("download") {
            return None;
        }
        if after(self.failed, now) {
            return Some(Glance::Download {
                percent: None,
                failed: true,
            });
        }
        let (_, percent) = self.download.as_ref()?;
        Some(Glance::Download {
            percent: *percent,
            failed: false,
        })
    }

    /// Someone uses the microphone or the camera; true for the camera.
    pub(crate) fn capturing(&self) -> Option<bool> {
        let any = self.shows("capture") && !self.using.is_empty();
        any.then(|| self.using.iter().any(|(camera, _)| *camera))
    }

    /// Whether resting on it opens the card.
    pub(crate) fn opens(&self, now: Instant, clock: i64) -> bool {
        if !self.wide || self.hover || self.screen_is_taken() {
            return false;
        }
        if self.has_agents() || self.keeps_files() {
            return true;
        }
        self.live.get("hoverPreview") == Some(&Value::Bool(true))
            && (self.recent_song(now).is_some()
                || self.capturing().is_some()
                || self.glance(now, clock).is_some())
    }

    // ────────────────────────────── The card ──────────────────────────────

    pub(super) fn has_agents(&self) -> bool {
        self.agents_shown && !self.agents.is_empty()
    }
    pub(crate) fn keeps_files(&self) -> bool {
        !self.tray.is_empty() && self.shows("tray")
    }
    pub(crate) fn takes_files(&self) -> bool {
        self.wide && self.shows("tray")
    }
    /// The most urgent thing, wherever the notch is.
    pub(super) fn going_on(&self, now: Instant, clock: i64) -> Option<Glance> {
        self.idle(now, clock)
    }
    pub(crate) fn playing(&self) -> bool {
        self.media.as_ref().is_some_and(|media| media.playing)
    }
    /// The song that is on, or that was a moment ago.
    pub(super) fn recent_song(&self, now: Instant) -> Option<&Media> {
        let recent = self.playing() || self.heard.is_some_and(|heard| now < heard + PAUSED);
        let media = self
            .media
            .as_ref()
            .filter(|media| recent && self.tells(media))?;
        (!media.title.is_empty() || !media.artist.is_empty()).then_some(media)
    }
    /// What plays is a film, and what can be done with it there.
    pub(super) fn plays(&self) -> (bool, Lets) {
        let film = self.media.as_ref().is_some_and(Media::film);
        let lets = Lets::of(&self.live, film);
        let seeks = self.media.as_ref().is_some_and(|media| media.can_seek);
        (film, if seeks { lets } else { lets.min(Lets::Keys) })
    }
    /// How long is left of it, in milliseconds.
    pub(super) fn song_left(&self, now: Instant) -> Option<i64> {
        let whole = self.media.as_ref()?.duration_ms? as f32;
        Some((whole * (1.0 - self.song_part(now)?)) as i64)
    }
    /// How far the song is, going on by itself since it was read.
    pub(super) fn song_part(&self, now: Instant) -> Option<f32> {
        let media = self.media.as_ref()?;
        let whole = media.duration_ms.filter(|whole| *whole > 0)? as f32;
        let since = self.read.filter(|_| media.playing);
        let since = since.map_or(0.0, |read| now.duration_since(read).as_millis() as f32);
        Some(((media.position_ms? as f32 + since) / whole).min(1.0))
    }
    /// Take the song to a part of it: the milliseconds to ask for.
    pub(crate) fn seek(&mut self, part: f32, now: Instant) -> Option<u64> {
        let media = self.media.as_mut()?;
        let to = (media.duration_ms? as f32 * part) as u64;
        media.position_ms = Some(to);
        self.read = Some(now);
        Some(to)
    }
    /// Whether the camera and the microphone are used.
    pub(super) fn used(&self) -> (bool, bool) {
        let any = |wanted: bool| self.using.iter().any(|(camera, _)| *camera == wanted);
        (any(true), any(false))
    }
    pub(super) fn users(&self) -> String {
        let mut names: Vec<_> = self.using.iter().map(|(_, name)| name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        names.join(", ")
    }

    /// When something here ends by itself.
    pub(crate) fn next(&self, now: Instant, clock: i64) -> Option<Instant> {
        let mut all = vec![self.song, self.failed, self.left, self.nudged];
        all.push(self.charge.as_ref().map(|(_, until)| *until));
        all.push(self.turned.as_ref().map(|(_, until)| *until));
        all.push(self.started.as_ref().map(|(_, until)| *until));
        for (ends, _) in &self.focus {
            for moment in [*ends, ends + DONE_MS] {
                if moment > clock {
                    all.push(Some(now + Duration::from_millis((moment - clock) as u64)));
                }
            }
        }
        all.into_iter().flatten().filter(|at| *at > now).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sight() -> (Sight, Instant) {
        let sight = Sight {
            wide: true,
            visibility: "auto".into(),
            ..Default::default()
        };
        (sight, Instant::now())
    }
    fn song(title: &str, playing: bool) -> Option<Media> {
        let media = json!({ "title": title, "artist": "A", "playing": playing, "art_id": "x" });
        serde_json::from_value(media).ok()
    }

    #[test]
    fn a_song_introduces_itself_and_then_waits_in_the_card() {
        let (mut notch, now) = sight();
        notch.media(song("One", true), now);
        assert!(matches!(notch.glance(now, 0), Some(Glance::Song { .. })));
        assert_eq!(notch.glance(now + SONG, 0), None);
        notch.media(song("One", true), now + SONG);
        assert_eq!(notch.glance(now + SONG, 0), None, "it is the same one");
        notch.song_stays = true;
        assert!(notch.glance(now + SONG * 9, 0).is_some());
        notch.media(song("One", false), now);
        assert_eq!(notch.glance(now, 0), None);
    }

    #[test]
    fn what_is_urgent_comes_first_and_gets_through() {
        let (mut notch, now) = sight();
        notch.song_stays = true;
        notch.media(song("One", true), now);
        notch.battery(Some((9.0, false)), now);
        assert_eq!(notch.glance(now, 0), Some(Glance::Battery(9.0)));
        notch.volume(Some((30.0, false)), now);
        assert_eq!(
            notch.glance(now, 0),
            Some(Glance::Battery(9.0)),
            "no change"
        );
        notch.volume(Some((40.0, false)), now);
        assert!(matches!(notch.glance(now, 0), Some(Glance::Volume { .. })));
        notch.battery(Some((9.0, true)), now);
        let later = now + VOLUME;
        assert_eq!(notch.glance(later, 0), Some(Glance::Charging(9.0)));
        // Over a fullscreen app the song is not worth it; the charger is.
        notch.screen = Screen::Fullscreen;
        assert_eq!(notch.glance(later, 0), Some(Glance::Charging(9.0)));
        assert_eq!(notch.glance(now + SONG, 0), None);
    }

    #[test]
    fn a_timer_and_a_download_take_turns() {
        let (mut notch, now) = sight();
        notch.focus = vec![(1_500_000, 25.0)];
        let timer = notch.glance(now, 0).unwrap();
        assert_eq!(
            timer,
            Glance::Timer {
                left: 1500,
                part: 1.0
            }
        );
        notch.download(
            &DownloadEvent {
                id: "d".into(),
                state: Goes::On,
                percent: 41.6,
                ..Default::default()
            },
            now,
        );
        let download = Glance::Download {
            percent: Some(42.0),
            failed: false,
        };
        assert_eq!(notch.glance(now, TURN_MS), Some(download));
        assert!(matches!(notch.glance(now, 0), Some(Glance::Timer { .. })));
        let done = DownloadEvent {
            id: "d".into(),
            state: Goes::Done,
            ..Default::default()
        };
        notch.download(&done, now);
        assert!(matches!(
            notch.glance(now, TURN_MS),
            Some(Glance::Timer { .. })
        ));
        assert_eq!(notch.glance(now, 1_500_001), Some(Glance::Done));
        assert_eq!(notch.glance(now, 1_500_000 + DONE_MS), None);
    }

    #[test]
    fn it_steps_out_of_the_way_and_comes_back_for_the_pointer() {
        let (mut notch, now) = sight();
        assert_eq!(notch.presence(now), Presence::Here);
        notch.screen = Screen::Maximized;
        assert_eq!(notch.presence(now), Presence::Slim);
        notch.live.insert("hideMaximized".into(), json!(true));
        assert_eq!(notch.presence(now), Presence::Away);
        notch.near(true, now);
        assert_eq!(notch.presence(now), Presence::Here);
        notch.near(false, now);
        assert_eq!(notch.presence(now), Presence::Here, "a few pixels away");
        assert_eq!(notch.presence(now + LINGER), Presence::Away);
        notch.place = "creative";
        assert_eq!(notch.presence(now + LINGER), Presence::Here);
        notch.place = "game";
        assert_eq!(notch.presence(now + LINGER), Presence::Away);
        notch.visibility = "always".into();
        assert_eq!(notch.presence(now + LINGER), Presence::Here);
    }

    #[test]
    fn who_starts_using_the_microphone_is_named_once() {
        let (mut notch, now) = sight();
        let own = |all: &[&str]| all.iter().map(|app| app.to_string()).collect();
        let use_of = |mic: &[&str], cam: &[&str]| CaptureUse {
            microphone: own(mic),
            camera: own(cam),
        };
        notch.capture(&use_of(&["Zoom"], &["Zoom"]), now);
        let named = Glance::Capture {
            names: "Zoom".into(),
            camera: true,
        };
        assert_eq!(notch.glance(now, 0), Some(named));
        assert_eq!(notch.glance(now + CAPTURE, 0), None);
        assert_eq!(notch.capturing(), Some(true));
        notch.capture(&use_of(&["Zoom"], &[]), now);
        assert_eq!(notch.glance(now, 0), None, "stopping says nothing");
        assert_eq!(notch.capturing(), Some(false));
    }

    #[test]
    fn it_opens_only_for_something_to_see() {
        let (mut notch, now) = sight();
        assert!(!notch.opens(now, 0));
        notch.media(song("One", false), now);
        assert!(!notch.opens(now, 0), "songs are asked for in the settings");
        notch.live.insert("hoverPreview".into(), json!(true));
        assert!(notch.opens(now, 0));
        assert!(!notch.opens(now + PAUSED, 0));
        let kept = |name: &str| Kept {
            path: name.into(),
            name: name.into(),
            folder: false,
        };
        notch.tray = vec![kept("a"), kept("b")];
        assert!(notch.opens(now + PAUSED, 0));
        notch.hover = true;
        assert!(!notch.opens(now, 0), "the pointer brings the dock then");
    }
}
