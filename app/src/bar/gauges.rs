//! The panel of a widget on the screen: opened beside its card, kept up to
//! date while it is open, and used.
use super::cards::{widget_of, Style};
use super::chores::{self, Chore, Writing};
use super::clips::Clip;
use super::desk::{Anchor, Known};
use super::fetches::{self, Fetch, COLLECTOR};
use super::fresh::{self, New};
use super::gauge::{self, Gauge, On, Sound, Trace, ASSISTANT, ASSISTANT_ALONE, AUDIO};
use super::hands::Held;
use super::hears::Topic;
use super::links::Link;
use super::minds::Mind;
use super::paint::Type;
use super::panel::{Panel, Used};
use super::parts::{NOTED, PAPER};
use super::pins;
use super::screen::{cover_of, tell, Stage, Tell};
use super::scribbles::{self, Scribble};
use super::sheet::{Act, Look, Sheet};
use super::sky::{Air, City, Forecast};
use super::tiles::{name_of, player};
use super::words::{days_of, words};
use crate::clipboard::ClipEntry;
use crate::config::PinnedApp;
use crate::host::{block_on, spawn};
use crate::{native_text, win};
use serde_json::json;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK};

/// What is written in a note is kept this long after it begins to change.
const KEEP: Duration = Duration::from_millis(700);
/// Apps begin and end to sound while the panel is open.
const LISTEN: Duration = Duration::from_secs(2);

/// The day weeks begin with on this PC; 0 is Sunday.
fn week_start() -> u8 {
    let mut said = [0_u16; 4];
    let many = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut said)) };
    // Windows counts from Monday.
    let day = char::from_u32(said[0].into()).and_then(|digit| digit.to_digit(10));
    day.filter(|_| many > 0)
        .map_or(1, |day| ((day + 1) % 7) as u8)
}

/// What this PC cannot say, for the pictures: they are taken where there is no
/// sound, no battery and nothing playing. Never in a published Booki.
#[cfg(debug_assertions)]
pub(super) fn sample() {
    let given = std::env::var("BOOKI_SAMPLE").unwrap_or_default();
    let Ok(all) = serde_json::from_str::<serde_json::Value>(&given) else {
        return;
    };
    for (key, topic) in [
        ("media", Topic::Media),
        ("volume", Topic::Volume),
        ("battery", Topic::Battery),
        ("devices", Topic::Devices),
        ("plans", Topic::Plans),
        ("agents", Topic::Agent),
    ] {
        if !all[key].is_null() {
            tell(Tell::Said(topic, all[key].clone()));
        }
    }
    let sounds = all["sounds"].as_array().into_iter().flatten().map(|one| {
        let text = |key: &str| one[key].as_str().unwrap_or("").to_string();
        Sound {
            id: text("name"),
            name: text("name"),
            path: text("path"),
            percent: one["percent"].as_f64().unwrap_or(0.0) as f32,
            muted: one["muted"] == true,
        }
    });
    let sounds: Vec<Sound> = sounds.collect();
    if !sounds.is_empty() {
        tell(Tell::Known(Known::Sounds(sounds)));
    }
}

/// What was asked for the panel that is open, once it is answered.
pub(crate) enum Heard {
    Networks(Vec<crate::connectivity::WifiNetwork>),
    Audio(Vec<crate::connectivity::AudioDevice>),
    /// Whether it did what it was asked.
    Tried(String, bool),
    Radio(Option<bool>),
    Lights(Result<Vec<String>, String>),
    Forecast(String, Result<Forecast, ()>),
    Cities(Result<Vec<City>, ()>),
    Updates(Result<Vec<crate::plugin_tools::AppUpdate>, String>),
    Updated(String, Result<(), String>),
    /// The windows of the AI tools, and the ones that call.
    Minds(Vec<(String, isize)>, Vec<isize>),
    /// The sensors, and whether their program is here.
    Warmth(Option<Vec<crate::sensors::Sensor>>, bool),
    Warmed(Result<Vec<crate::sensors::Sensor>, String>),
    /// One was saved, or why not.
    Fetched(u32, Result<String, String>),
    /// The program that saves is on this PC.
    Saves(bool),
    /// The window that was chosen: it is there, or not.
    Went(bool),
    /// What a page left unsaved of a note.
    Draft(String, String),
}

fn hears(what: Heard) {
    tell(Tell::Known(Known::Heard(what)));
}

/// What a program of others said, as Booki says it.
pub(super) fn plainly(error: &str) -> String {
    let error = error.trim_start_matches("Error: ");
    let low = error.to_lowercase();
    let known = [
        ("operation is in progress", "perr.busy"),
        ("download is already running", "perr.busy"),
        ("plugin in use", "perr.inUse"),
        ("checksum", "perr.verify"),
        ("verified download", "perr.verify"),
        ("unexpected download address", "perr.verify"),
        ("expected program", "perr.verify"),
        ("too large", "perr.tooLarge"),
        ("download interrupted", "perr.network"),
        ("remote web server", "perr.lhmServer"),
        ("http or https link", "perr.link"),
        ("download folder", "perr.folder"),
        ("install the plugin first", "perr.notInstalled"),
        ("could not reach", "perr.network"),
        ("download failed", "perr.network"),
        ("took too long", "perr.timeout"),
        ("app installer", "perr.appInstaller"),
        (".orp profile", "perr.profile"),
    ];
    let words = words(native_text::current());
    match known.iter().find(|(says, _)| low.contains(says)) {
        Some((_, key)) => words.get(key).into(),
        None => format!("{} {error}", words.get("plugins.failed")),
    }
}

/// The same for what is asked when a panel opens.
#[cfg(debug_assertions)]
fn sample_of(kind: &str) -> bool {
    let given = std::env::var("BOOKI_SAMPLE").unwrap_or_default();
    let Ok(all) = serde_json::from_str::<serde_json::Value>(&given) else {
        return false;
    };
    let pairs = |key: &str| {
        let all = all[key].as_array().cloned().unwrap_or_default();
        all.into_iter().map(|one| {
            let text = |at: usize| one[at].as_str().unwrap_or("").to_string();
            (text(0), text(1), one[2] == true)
        })
    };
    match kind {
        "ai" if !all["minds"].is_null() => {
            let all = pairs("minds").enumerate();
            let all = all.map(|(nth, (id, ..))| (id, nth as isize + 1));
            hears(Heard::Minds(all.collect(), Vec::new()));
        }
        "wifi" => {
            let all = pairs("networks").map(|(ssid, signal, _)| crate::connectivity::WifiNetwork {
                ssid,
                signal: signal.parse().unwrap_or(0),
            });
            hears(Heard::Networks(all.collect()));
        }
        "bluetooth" | "devices" => {
            let all =
                pairs("audio").map(
                    |(name, address, connected)| crate::connectivity::AudioDevice {
                        name,
                        address,
                        connected,
                    },
                );
            hears(Heard::Audio(all.collect()));
        }
        "lighting" => {
            hears(Heard::Lights(Ok(pairs("lights")
                .map(|(name, ..)| name)
                .collect())));
        }
        "updates" => {
            let all = pairs("updates").map(|(name, versions, component)| {
                let (current, available) = versions.split_once(' ').unwrap_or(("", ""));
                crate::plugin_tools::AppUpdate {
                    id: name.clone(),
                    name,
                    current: current.into(),
                    available: available.into(),
                    component,
                    path: None,
                }
            });
            hears(Heard::Updates(Ok(all.collect())));
        }
        "weather" => return false,
        _ => {}
    }
    true
}

impl Stage {
    /// Its panel, when it is one of these. False: the page has it.
    pub(super) fn open_gauge(&mut self, id: &str, anchor: Anchor, keys: bool) -> bool {
        let pin = self.gauge_pin(id);
        let Some(pin) = pin.filter(|pin| gauge::has(widget_of(pin))) else {
            return false;
        };
        self.close_panels();
        self.desk.gauge = Some(Gauge {
            id: pin.id,
            ..Default::default()
        });
        self.open_notes();
        self.desk.gauge_anchor = anchor;
        self.follow_readings();
        #[cfg(debug_assertions)]
        sample();
        self.listen_to_apps();
        self.read_clips();
        self.look_up();
        if self.talks_on_dock() {
            return self.open_talk();
        }
        self.show_gauge(keys);
        true
    }

    /// Hers opens ready to be written in, with what was left there.
    fn open_talk(&mut self) -> bool {
        let chat = &mut self.desk.chat;
        chat.news = false;
        chat.tended();
        let kept = std::mem::take(&mut chat.kept);
        if let Some(gauge) = &mut self.desk.gauge {
            gauge.written = kept;
        }
        self.ask_ready();
        self.look_for_partners();
        self.show_gauge(true);
        self.show_talk();
        if self.desk.chat.talk.ready == Some(true) {
            self.write_in_gauge();
        }
        true
    }

    /// The talk, with her name over it and where to write under it.
    fn talk_sheet(&self) -> Option<Sheet> {
        use super::prefs::{ask, build::Build, Eyes, Prefs};
        const WIDE: f32 = 372.0;
        const HEAD: f32 = 52.0;
        const FOOT: f32 = 62.0;
        const MOST: f32 = 430.0;
        let words = words(native_text::current());
        let open = self.desk.gauge.as_ref()?;
        let now = self.prefs_now();
        let talk = self.desk.chat.talk.clone();
        let state = Prefs {
            written: open.written.clone(),
            talk,
            ..Default::default()
        };
        let paint = &self.paint;
        let measure =
            |text: &str, size: f32, weight: i32| paint.wide(text, Type::new(size, weight));
        let eyes = Eyes {
            world: &self.world,
            around: &self.around,
            now: self.said_at,
            mica: false,
        };
        let mut to = Build::new(
            [0.0, HEAD + 4.0, WIDE],
            (words, &now, &state),
            (&measure, eyes),
        );
        ask::small(&mut to);
        let long = to.y - HEAD - 18.0;
        let foot = if state.talk.ready == Some(true) {
            FOOT
        } else {
            0.0
        };
        let room = (self.tallest() - HEAD - foot).min(MOST);
        let seen = long.min(room).max(60.0).ceil();
        if foot > 0.0 {
            let line = [0.0, HEAD + seen, WIDE, 1.0];
            to.push(super::sheet::Cell::new(line, Look::Line, "").stays());
            ask::asks(&mut to, HEAD + seen, self.desk.hex.is_some());
        }
        let mut cells = std::mem::take(&mut to.cells);
        let mut end = WIDE - 8.0;
        let mut tools = vec![
            ("x", "stack.close", Act::Close),
            (
                "settings",
                "m.settings",
                Act::Pref(super::prefs::Pref::Go("assistant")),
            ),
        ];
        if !state.talk.said.is_empty() {
            let new = super::prefs::Pref::Do("ask-new", String::new());
            tools.push(("plus", "assist.begin", Act::Pref(new)));
        }
        for (glyph, says, act) in tools {
            end -= 34.0;
            let place = [end, 10.0, 32.0, 32.0];
            let cell = super::sheet::Cell::new(place, Look::Icon(glyph), words.get(says));
            cells.push(cell.does(act).stays());
        }
        let title = words.widget(ASSISTANT);
        let long_title = measure(title, 14.0, 600) + 4.0;
        let place = [16.0, 12.0, long_title, 28.0];
        let name = super::sheet::Cell::new(place, gauge::said(14.0, true, false, false), title);
        cells.push(name.stays());
        let does = words.get(ask::does(state.talk.state(&open.written)));
        let from = 16.0 + long_title + 8.0;
        let place = [from, 13.0, end - from - 6.0, 28.0];
        let does = super::sheet::Cell::new(place, gauge::said(12.0, false, true, false), does);
        cells.push(does.stays());
        cells.push(super::sheet::Cell::new([0.0, HEAD, WIDE, 1.0], Look::Line, "").stays());
        let hint = cells.iter().find(|cell| cell.writes());
        let hint = hint.map(|cell| cell.name.clone());
        Some(Sheet {
            title: title.into(),
            size: [WIDE, HEAD + seen + foot],
            field: hint
                .as_ref()
                .map(|_| super::field::Field::new(&open.written, 1_000)),
            hint: hint.unwrap_or_default(),
            cells,
            view: [HEAD + 1.0, seen - 1.0],
            long,
            ..Default::default()
        })
    }

    fn gauge_pin(&self, id: &str) -> Option<PinnedApp> {
        if id == ASSISTANT_ALONE {
            return Some(PinnedApp {
                id: id.into(),
                kind: "widget".into(),
                widget: Some(ASSISTANT.into()),
                ..Default::default()
            });
        }
        if id == COLLECTOR {
            return Some(PinnedApp {
                id: COLLECTOR.into(),
                kind: "widget".into(),
                widget: Some("collector".into()),
                ..Default::default()
            });
        }
        if id == AUDIO {
            return Some(PinnedApp {
                id: AUDIO.into(),
                kind: "widget".into(),
                widget: Some("volume".into()),
                ..Default::default()
            });
        }
        self.any_pin(id)
    }

    fn gauge_sheet(&self) -> Option<Sheet> {
        if self.talks_on_dock() {
            return self.talk_sheet();
        }
        let open = self.desk.gauge.as_ref()?;
        let pin = self.gauge_pin(&open.id)?;
        let words = words(native_text::current());
        let seen = &self.around.readings;
        let now = self.said_at;
        let media = seen.media.as_ref();
        let source = media.map_or("", |media| media.source.as_str());
        let playing = player(&self.cfg.pinned, source);
        let today = days_of(now.year.into(), now.month.into(), now.day.into());
        let minute = u32::from(now.hour) * 60 + u32::from(now.minute);
        let coming = crate::reminders::coming(&self.cfg.pinned, today, minute, days_of);
        let paint = &self.paint;
        let measure = |text: &str| paint.wide(text, Type::new(13.0, 400)).ceil();
        let on = On {
            words,
            measure: &measure,
            now,
            seen,
            cover: cover_of(media),
            part: self.notch.sight.song_part(Instant::now()),
            player: playing
                .map(|pin| name_of(pin, words))
                .or_else(|| source.contains('!').then(String::new)),
            trace: &self.desk.trace,
            coming: &coming,
            jobs: &self.desk.fetches.jobs,
            week_start: week_start(),
            accent: self.skin.as_ref()?.mark,
            tallest: self.tallest(),
            ignored: &self.cfg.ignored_updates,
            on_dock: self
                .cfg
                .pinned
                .iter()
                .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
                .map(|pin| pin.path.as_str())
                .filter(|path| !path.is_empty())
                .collect(),
        };
        Some(open.sheet(&pin, &on))
    }

    pub(super) fn show_gauge(&mut self, keys: bool) {
        let links = self.gauge_kind() == "collector";
        if let Some(gauge) = &mut self.desk.gauge {
            if links || gauge.clips.editing.is_some() || !gauge.scribbles.id.is_empty() {
                let wide = gauge::INNER - PAPER * 2.0;
                let page = self.paint.page(&gauge.written, NOTED, wide);
                let tall = page.map_or(0.0, |page| page.tall);
                (gauge.scribbles.tall, gauge.form.tall) = (tall, tall);
            }
        }
        let Some(sheet) = self.gauge_sheet() else {
            return self.close_gauge();
        };
        let anchor = self.desk.gauge_anchor;
        self.present(|desk| &mut desk.gauge_panel, sheet, anchor, (false, keys));
    }

    /// A reading it shows may be another one.
    pub(super) fn renew_gauge(&mut self) {
        let Some(panel) = self.desk.gauge_panel.as_ref().filter(|panel| panel.shown) else {
            return;
        };
        // Under a hand that slides nothing moves by itself.
        if self.desk.gauge.is_none() || panel.pressed() {
            return;
        }
        let sheet = self.gauge_sheet();
        let same = sheet
            .as_ref()
            .is_some_and(|new| panel.sheet.cells == new.cells && panel.sheet.size == new.size);
        if !same {
            self.show_gauge(false);
        }
    }

    pub(super) fn close_gauge(&mut self) {
        self.keep_note();
        if self.talks_on_dock() {
            // What was being written is there the next time.
            if let Some(gauge) = &mut self.desk.gauge {
                self.desk.chat.kept = std::mem::take(&mut gauge.written);
            }
            self.desk.chat.tended();
        }
        if self.desk.gauge.take().is_none() {
            return;
        }
        if let Some(panel) = &mut self.desk.gauge_panel {
            panel.hide();
        }
        self.follow_readings();
        self.see_busy();
    }

    /// What was copied, when that is what is open.
    pub(super) fn read_clips(&mut self) {
        let pin = self.desk.gauge.as_ref();
        let pin = pin.and_then(|gauge| self.gauge_pin(&gauge.id));
        if !pin.is_some_and(|pin| widget_of(&pin) == "clipboard") {
            return;
        }
        std::thread::spawn(|| {
            let clips = block_on(crate::clipboard::clipboard_history(Some(200)));
            tell(Tell::Known(Known::Clips(clips)));
        });
    }

    pub(super) fn known_clips(&mut self, clips: Vec<ClipEntry>) {
        let compact = self.cfg.clipboard_compact;
        if let Some(gauge) = &mut self.desk.gauge {
            gauge.clips.compact = compact;
            gauge.clips.all = Some(clips);
            self.show_gauge(false);
        }
    }

    pub(super) fn use_clip(&mut self, clip: Clip) {
        use crate::clipboard as clips;
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let clearing = std::mem::take(&mut gauge.clips.clearing);
        match clip {
            Clip::Copy(id) => {
                let Some(entry) = gauge.clips.get(id) else {
                    return;
                };
                match entry.image.as_ref().map(|image| image.id.clone()) {
                    Some(image) => drop(spawn(clips::clipboard_copy_image(image))),
                    None => drop(spawn(clips::clipboard_copy(entry.text.clone()))),
                }
                gauge.clips.copied = Some(id);
                self.desk.clip_at = Some(Instant::now());
            }
            Clip::Keep(id, on) => drop(spawn(clips::clipboard_favorite(id, on))),
            Clip::Private(id, on) => drop(spawn(clips::clipboard_private(id, on))),
            Clip::Forget(id) => drop(spawn(clips::clipboard_delete(id))),
            Clip::Edit(id) => {
                let Some(entry) = gauge.clips.get(id) else {
                    return;
                };
                gauge.written = entry.text.clone();
                gauge.clips.editing = Some(id);
                self.close_menu();
                return self.write_in_gauge();
            }
            Clip::Written(keep) => {
                gauge.clips.editing = None;
                let text = std::mem::take(&mut gauge.written);
                if keep && !text.trim().is_empty() {
                    spawn(clips::clipboard_copy(text));
                }
            }
            Clip::Clear if clearing => drop(spawn(clips::clipboard_clear())),
            Clip::Clear => {
                gauge.clips.clearing = true;
                self.desk.clip_at = Some(Instant::now());
            }
        }
        self.show_gauge(false);
        self.wake();
    }

    fn listen_to_apps(&mut self) {
        let volume = |id: &str| {
            let pin = self.gauge_pin(id);
            pin.is_some_and(|pin| widget_of(&pin) == "volume")
        };
        if !self
            .desk
            .gauge
            .as_ref()
            .is_some_and(|gauge| volume(&gauge.id))
        {
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::var_os("BOOKI_SAMPLE").is_some() {
            return;
        }
        self.desk.listened = Some(Instant::now());
        std::thread::spawn(|| {
            let found = block_on(crate::media::app_volumes()).unwrap_or_default();
            let sounds = found.into_iter().map(|app| Sound {
                id: app.id,
                name: app.name,
                path: app.path,
                percent: app.percent as f32,
                muted: app.muted,
            });
            tell(Tell::Known(Known::Sounds(sounds.collect())));
        });
    }

    pub(super) fn heard_sounds(&mut self, sounds: Vec<Sound>) {
        let sliding = self.desk.gauge_panel.as_ref().is_some_and(Panel::pressed);
        if let Some(gauge) = self.desk.gauge.as_mut().filter(|_| !sliding) {
            gauge.sounds = Some(sounds);
            self.renew_gauge();
        }
    }

    /// When it has to be looked at again: a song goes on, apps come and go.
    pub(super) fn gauge_due(&self) -> Option<Instant> {
        self.desk.gauge.as_ref()?;
        let listens = self.desk.listened.map(|at| at + LISTEN);
        let song = self.notch.sight.playing().then(|| {
            let shown = self.desk.gauge_shown;
            shown + Duration::from_secs(1)
        });
        let clip = self.desk.clip_at.map(|at| at + self.clip_lasts());
        // A timer that runs is told each second.
        let kind = self.gauge_kind();
        let timer = (kind == "focus").then(|| self.desk.gauge_shown + Duration::from_secs(1));
        let all = listens.into_iter().chain(song).chain(clip);
        let warmth = self.desk.warmth_at.filter(|_| kind == "system");
        let all = all.chain(self.desk.note_at).chain(warmth);
        all.chain(timer).min()
    }

    /// How long a copy is told, and how long the second press is waited for.
    fn clip_lasts(&self) -> Duration {
        let gauge = self.desk.gauge.as_ref();
        let clearing = gauge.is_some_and(|gauge| gauge.clips.clearing);
        Duration::from_millis(if clearing { 3000 } else { 700 })
    }

    pub(super) fn due_gauge(&mut self, now: Instant) {
        if self.desk.gauge.is_none() {
            self.desk.listened = None;
            self.desk.clip_at = None;
            return;
        }
        if self.desk.warmth_at.take_if(|at| now >= *at).is_some() && self.gauge_kind() == "system" {
            read_warmth();
        }
        if self.desk.note_at.is_some_and(|at| now >= at) {
            self.keep_note();
        }
        let lasts = self.clip_lasts();
        if self.desk.clip_at.is_some_and(|at| now >= at + lasts) {
            self.desk.clip_at = None;
            if let Some(gauge) = &mut self.desk.gauge {
                gauge.clips.copied = None;
                gauge.clips.clearing = false;
            }
            self.show_gauge(false);
        }
        if self.desk.listened.is_some_and(|at| now >= at + LISTEN) {
            self.listen_to_apps();
        }
        if now >= self.desk.gauge_shown + Duration::from_secs(1) {
            self.desk.gauge_shown = now;
            self.renew_gauge();
        }
    }

    pub(super) fn gauge_hands(&mut self) {
        let Some(panel) = &mut self.desk.gauge_panel else {
            return;
        };
        let all = panel.hear(&self.paint);
        if all.iter().any(|used| !matches!(used, Used::Away)) {
            self.desk.chat.tended();
        }
        for used in all {
            match used {
                Used::Act(at, act, held) => {
                    let part = self
                        .desk
                        .gauge_panel
                        .as_ref()
                        .and_then(|panel| panel.part(at));
                    self.use_gauge(part, act, held);
                }
                Used::Nudge(at, act, by) => {
                    let cell = self
                        .desk
                        .gauge_panel
                        .as_ref()
                        .and_then(|panel| panel.sheet.cells.get(at));
                    let part = cell.and_then(|cell| match cell.look {
                        Look::Slide(part, _) | Look::Bar(part, _) => Some(part),
                        _ => None,
                    });
                    let part = part.map(|part| (part + by).clamp(0.0, 1.0));
                    self.use_gauge(part, act, Held::default());
                }
                Used::Wrote(text) => {
                    let clips = self.gauge_kind() == "clipboard" && !self.edits_clip();
                    if let Some(gauge) = &mut self.desk.gauge {
                        if clips {
                            gauge.clips.query = text;
                        } else {
                            gauge.written = text;
                            let note = &mut gauge.scribbles;
                            note.sure = false;
                            gauge.form.error = None;
                            if !note.id.is_empty() && !note.unsaved {
                                note.unsaved = true;
                                self.desk.note_at = Some(Instant::now() + KEEP);
                            }
                        }
                    }
                    self.show_gauge(false);
                }
                Used::Entered(_) if self.talks_on_dock() => self.do_talk("ask", ""),
                Used::Entered(_) if self.gauge_kind() == "collector" => self.use_fetch(Fetch::Add),
                Used::Entered(_) if self.gauge_kind() == "weather" => self.use_sky(Air::Find),
                Used::Entered(_) if self.gauge_kind() == "focus" => {
                    let gauge = self.desk.gauge.as_ref();
                    let new = gauge.is_some_and(|one| one.chores.writing == Writing::New);
                    self.use_chore(if new { Chore::Add } else { Chore::Keep });
                }
                Used::Entered(_) if self.edits_clip() => self.use_clip(Clip::Written(true)),
                Used::Entered(_) => {
                    let words = words(native_text::current());
                    let gauge = self.desk.gauge.as_ref();
                    if let Some(id) = gauge.and_then(|gauge| gauge.clips.first(words)) {
                        self.use_clip(Clip::Copy(id));
                    }
                }
                Used::Menu(Some(menu)) => {
                    let panel = self.desk.gauge_panel.as_ref();
                    let keys = panel.is_some_and(Panel::by_keyboard);
                    let anchor = match panel.and_then(Panel::focus_place) {
                        Some(place) if keys => Anchor::Point(place),
                        _ => self.at_pointer(),
                    };
                    self.open_menu(menu, anchor, keys);
                }
                Used::Close if self.edits_clip() => self.use_clip(Clip::Written(false)),
                Used::Close => self.close_gauge(),
                // She is at it: her answer is waited for, and then read.
                Used::Away if self.talks_on_dock() && self.desk.chat.at_it() => {
                    self.desk.chat.left = true;
                }
                // Its own menu is not somewhere else.
                Used::Away if !self.desk.menu.as_ref().is_some_and(|menu| menu.shown) => {
                    self.close_gauge();
                }
                _ => {}
            }
        }
    }

    fn edits_clip(&self) -> bool {
        let gauge = self.desk.gauge.as_ref();
        gauge.is_some_and(|gauge| gauge.clips.editing.is_some())
    }

    fn use_gauge(&mut self, part: Option<f32>, act: Act, held: Held) {
        let still = self.desk.gauge_panel.as_ref().is_some_and(Panel::pressed);
        match act {
            Act::Pref(super::prefs::Pref::Do(what, about)) => self.do_talk(what, &about),
            Act::Pref(super::prefs::Pref::Go(page)) => {
                self.close_gauge();
                self.open_prefs(Some(page));
            }
            Act::Dictate if self.talks_on_dock() => {
                // It is written where the caret is.
                self.write_in_gauge();
                super::desk::dictate_here();
            }
            Act::Seek => {
                let to = part.and_then(|part| self.notch.sight.seek(part, Instant::now()));
                if let Some(to) = to.filter(|_| !still) {
                    spawn(crate::media::media_seek(to));
                }
            }
            Act::Volume(which) => {
                let Some(percent) = part.map(|part| (part * 100.0).round()) else {
                    return;
                };
                match which {
                    None => {
                        self.around.readings.volume = Some((percent, percent <= 0.0));
                        spawn(crate::media::volume_set(percent as u32));
                    }
                    Some(which) => {
                        if let Some(sound) = self.sound(which) {
                            sound.percent = percent;
                            let (id, muted) = (sound.id.clone(), sound.muted);
                            // Asked for once, where it is let go.
                            if !still {
                                spawn(crate::media::app_volume_set(id, percent as u32, muted));
                            }
                        }
                    }
                }
            }
            Act::Mute(None) => {
                if let Some((percent, muted)) = self.around.readings.volume {
                    self.around.readings.volume = Some((percent, !muted));
                    spawn(crate::media::volume_set_state(percent as u32, !muted));
                }
            }
            Act::Mute(Some(which)) => {
                if let Some(sound) = self.sound(which) {
                    sound.muted = !sound.muted;
                    let (id, percent) = (sound.id.clone(), sound.percent as u32);
                    spawn(crate::media::app_volume_set(id, percent, sound.muted));
                }
            }
            Act::Month(by) => {
                if let Some(gauge) = &mut self.desk.gauge {
                    gauge.month = if by == 0 { 0 } else { gauge.month + by };
                }
            }
            Act::Song(what) => self.press_button("", what),
            Act::Clip(clip) => return self.use_clip(clip),
            Act::Link(link) => return self.use_link(link),
            Act::Sky(air) => return self.use_sky(air),
            Act::New(new) => return self.use_fresh(new),
            Act::Chore(chore) => return self.use_chore(chore),
            Act::Scribble(what) => return self.use_note(what),
            Act::Mind(what) => return self.use_mind(what),
            Act::Warm => {
                if let Some(gauge) = &mut self.desk.gauge {
                    (gauge.warmth.waits, gauge.warmth.error) = (true, None);
                }
                spawn(async { hears(Heard::Warmed(crate::sensors::sensors_start().await)) });
            }
            Act::Fetch(what) => return self.use_fetch(what),
            Act::Menu(menu) => return self.run(Act::Menu(menu), held),
            Act::OwnCard(beside, name, kind) => {
                self.change(|all| {
                    let label = "";
                    let id = pins::add(all, None, label, "", "widget");
                    if let Some(pin) = pins::find_mut(all, &id) {
                        pin.widget = Some("devices".into());
                        pin.style = Some(json!({ "device": name, "deviceKind": kind }));
                    }
                    pins::after(all, &id, &beside);
                });
                return self.close_gauge();
            }
            Act::Player => {
                let media = self.around.readings.media.as_ref();
                let source = media.map(|media| media.source.clone()).unwrap_or_default();
                let pin = player(&self.cfg.pinned, &source).cloned();
                self.close_gauge();
                match pin {
                    Some(pin) => self.open_pin(&pin.id),
                    None => {
                        let path = format!("shell:AppsFolder\\{source}");
                        self.run(Act::Launch(path, Vec::new()), held);
                    }
                }
                return;
            }
            act => {
                self.close_gauge();
                return self.run(act, held);
            }
        }
        self.refresh();
        self.show_gauge(false);
    }

    /// The widget whose panel is open.
    pub(super) fn gauge_kind(&self) -> String {
        let pin = self.desk.gauge.as_ref();
        let pin = pin.and_then(|gauge| self.gauge_pin(&gauge.id));
        pin.map_or(String::new(), |pin| widget_of(&pin).into())
    }

    /// Ask Windows, or who knows, for what the panel shows.
    fn look_up(&mut self) {
        let kind = self.gauge_kind();
        #[cfg(debug_assertions)]
        if sample_of(&kind) {
            return;
        }
        match kind.as_str() {
            "wifi" => {
                spawn(async { hears(Heard::Networks(crate::connectivity::wifi_networks().await)) });
            }
            "bluetooth" | "devices" => {
                spawn(async { hears(Heard::Audio(crate::connectivity::audio_devices().await)) });
            }
            "lighting" => {
                spawn(async { hears(Heard::Lights(crate::plugin_tools::rgb_profiles().await)) });
            }
            "updates" => {
                spawn(async {
                    hears(Heard::Updates(crate::plugin_tools::app_updates(None).await))
                });
            }
            "weather" => self.ask_forecast(),
            "system" => read_warmth(),
            "ai" => drop(std::thread::spawn(look_at_minds)),
            "collector" => drop(std::thread::spawn(|| {
                let there = crate::plugins::find("yt-dlp");
                let there = there.is_none_or(|one| crate::plugins::status(one).installed);
                hears(Heard::Saves(there));
            })),
            _ => {}
        }
    }

    fn ask_forecast(&mut self) {
        let pin = self.desk.gauge.as_ref();
        let pin = pin.and_then(|gauge| self.gauge_pin(&gauge.id));
        let place = pin.as_ref().and_then(super::cards::weather_place);
        let (Some((place, latitude, longitude)), Some(gauge)) = (place, &mut self.desk.gauge)
        else {
            return;
        };
        if gauge.sky.place == place && matches!(gauge.sky.forecast, Some(Ok(_))) {
            return;
        }
        gauge.sky.place.clone_from(&place);
        gauge.sky.forecast = None;
        let card = self.around.readings.weather.get(&place);
        let card = card.and_then(|card| card.as_ref().ok());
        gauge.sky.early = card.map(super::sky::Forecast::early);
        std::thread::spawn(move || {
            let answer = crate::weather::forecast(latitude, longitude);
            let known: Option<Forecast> =
                answer.ok().and_then(|all| serde_json::from_value(all).ok());
            // The card on the dock says the same as its panel.
            if let Some(card) = known.as_ref().and_then(Forecast::card) {
                tell(Tell::Weather(place.clone(), Ok(card)));
            }
            hears(Heard::Forecast(place, known.ok_or(())));
        });
    }

    pub(super) fn heard(&mut self, what: Heard) {
        // Every update is told, whether its panel is still open or not.
        if let Heard::Fetched(id, done) = what {
            return self.fetched(id, done);
        }
        if let Heard::Updated(id, result) = what {
            return self.updated(id, result);
        }
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        if matches!(what, Heard::Warmth(..) | Heard::Warmed(_)) {
            self.desk.warmth_at = Some(Instant::now() + Duration::from_secs(4));
        }
        match what {
            Heard::Networks(all) => gauge.links.networks = Some(all),
            Heard::Audio(all) => gauge.links.audio = Some(all),
            Heard::Tried(which, well) => {
                gauge.links.busy = None;
                gauge.links.failed = (!well).then_some(which);
            }
            Heard::Radio(on) => self.around.readings.bluetooth = Some(on),
            Heard::Lights(all) => gauge.links.lights = Some(all),
            Heard::Forecast(place, answer) if gauge.sky.place == place => {
                gauge.sky.forecast = Some(answer);
            }
            Heard::Forecast(..) => return,
            Heard::Cities(all) => {
                gauge.sky.looking = false;
                gauge.sky.cities = Some(all);
            }
            Heard::Updates(all) => gauge.fresh.list = Some(all),
            Heard::Minds(windows, calls) => {
                gauge.minds.windows = Some(windows);
                gauge.minds.calls = calls;
            }
            Heard::Went(true) => return self.close_gauge(),
            Heard::Went(false) => gauge.minds.gone = true,
            Heard::Draft(id, text) => {
                let same = gauge.scribbles.id == id;
                if same && !text.is_empty() && text != gauge.written {
                    gauge.scribbles.lost = Some(text);
                }
            }
            Heard::Warmth(read, there) => {
                let waits = gauge.warmth.waits;
                (gauge.warmth.read, gauge.warmth.there) = (Some(read), there);
                gauge.warmth.waits = waits && gauge.warmth.read == Some(None);
            }
            Heard::Warmed(done) => {
                gauge.warmth.waits = false;
                match done {
                    Ok(all) => gauge.warmth.read = Some(Some(all)),
                    Err(why) => gauge.warmth.error = Some(plainly(&why)),
                }
            }
            Heard::Saves(there) => gauge.form.lacks = !there,
            Heard::Updated(..) | Heard::Fetched(..) => {}
        }
        self.refresh();
        self.show_gauge(false);
    }

    fn use_link(&mut self, link: Link) {
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        match link {
            Link::Radio(on) => {
                self.around.readings.bluetooth = Some(Some(on));
                spawn(async move {
                    let now = crate::connectivity::bluetooth_set(on).await;
                    hears(Heard::Radio(now));
                    hears(Heard::Audio(crate::connectivity::audio_devices().await));
                });
            }
            Link::Audio(address, on) => {
                gauge.links.busy = Some(address.clone());
                gauge.links.failed = None;
                spawn(async move {
                    let well = crate::connectivity::audio_connect(address.clone(), on).await;
                    hears(Heard::Audio(crate::connectivity::audio_devices().await));
                    hears(Heard::Tried(address, well));
                });
            }
            Link::Light(name) => {
                gauge.links.busy = Some(name.clone().unwrap_or_default());
                let app = self.app;
                spawn(async move {
                    let done = crate::plugin_tools::rgb_apply(app, name.clone()).await;
                    if let Err(error) = &done {
                        crate::bar::say(super::notes::Note::failed(&*plainly(error)));
                    }
                    hears(Heard::Tried(name.unwrap_or_default(), done.is_ok()));
                });
            }
            Link::Lamps => {
                self.close_gauge();
                spawn(crate::plugin_tools::plugin_open("openrgb".into(), None));
                return;
            }
        }
        self.show_gauge(false);
    }

    /// Change what the widget of the open panel keeps.
    fn style_gauge(&mut self, edit: impl FnOnce(&mut serde_json::Value) -> bool) -> bool {
        let Some(id) = self.desk.gauge.as_ref().map(|gauge| gauge.id.clone()) else {
            return false;
        };
        let mut done = false;
        self.change(|all| {
            if let Some(pin) = pins::find_mut(all, &id) {
                done = edit(pin.style.get_or_insert_with(|| json!({})));
            }
        });
        done
    }

    fn use_sky(&mut self, air: Air) {
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        match air {
            Air::Change => {
                gauge.sky.changing = !gauge.sky.changing;
                gauge.sky.cities = None;
                gauge.written.clear();
            }
            Air::Find => {
                let city = gauge.written.trim().to_string();
                if city.is_empty() || gauge.sky.looking {
                    return;
                }
                gauge.sky.looking = true;
                std::thread::spawn(move || {
                    let found = crate::weather::search(&city).map_err(|_| ());
                    let found = found.map(|all| {
                        let all = all.into_iter();
                        all.filter_map(|one| serde_json::from_value(one).ok())
                            .collect()
                    });
                    hears(Heard::Cities(found));
                });
            }
            Air::City(at) => {
                let found = gauge.sky.cities.take().and_then(Result::ok);
                let Some(city) =
                    found.and_then(|mut all| (at < all.len()).then(|| all.swap_remove(at)))
                else {
                    return;
                };
                gauge.sky.changing = false;
                gauge.written.clear();
                self.style_gauge(|style| {
                    style["city"] = city.name.into();
                    style["latitude"] = city.latitude.into();
                    style["longitude"] = city.longitude.into();
                    true
                });
                self.ask_forecast();
            }
            Air::Units(unit) => {
                self.style_gauge(|style| {
                    style["units"] = unit.into();
                    true
                });
            }
            Air::Again => {
                gauge.sky.forecast = None;
                gauge.sky.place.clear();
                self.ask_forecast();
            }
        }
        self.show_gauge(false);
    }

    fn use_fresh(&mut self, new: New) {
        let ignored = self.cfg.ignored_updates.clone();
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let one = &mut gauge.fresh;
        match new {
            New::Parts => one.parts = !one.parts,
            New::Look => {
                one.list = None;
                one.failed.clear();
                spawn(async {
                    hears(Heard::Updates(
                        crate::plugin_tools::app_updates(Some(true)).await,
                    ));
                });
            }
            New::Skip(key) => {
                let saved = crate::config::update(|cfg| {
                    cfg.ignored_updates.retain(|other| *other != key);
                    cfg.ignored_updates.push(key.clone());
                    let old = cfg.ignored_updates.len().saturating_sub(200);
                    cfg.ignored_updates.drain(..old);
                    Ok(())
                });
                if saved.is_err() {
                    super::desk::fail("status.saveError");
                }
                let _ = self.app.emit("booki://config-changed", ());
                self.refresh();
            }
            New::One(id) => {
                one.failed.remove(&id);
                self.queue_updates(vec![id]);
            }
            New::All => {
                one.all = true;
                one.failed.clear();
                let on_dock = std::collections::HashSet::new();
                let shown = one.shown(&ignored, &on_dock);
                let ids = shown.iter().map(|update| update.id.clone()).collect();
                self.queue_updates(ids);
            }
        }
        self.show_gauge(false);
    }

    /// winget does one thing at a time: the others wait for their turn.
    fn queue_updates(&mut self, ids: Vec<String>) {
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let idle = gauge.fresh.queue.is_empty();
        for id in ids {
            if !gauge.fresh.queue.contains(&id) {
                gauge.fresh.queue.push_back(id);
            }
        }
        if idle {
            if let Some(id) = gauge.fresh.queue.front().cloned() {
                update(id);
            }
        }
    }

    fn updated(&mut self, id: String, result: Result<(), String>) {
        let Some(gauge) = &mut self.desk.gauge else {
            // Closed meanwhile: what was being updated ends, the rest waits
            // to be asked for again.
            spawn(crate::plugin_tools::app_updates(Some(true)));
            return;
        };
        let one = &mut gauge.fresh;
        one.queue.retain(|other| *other != id);
        let mut skip = None;
        match result {
            Ok(()) => drop(one.done.insert(id)),
            // One that winget cannot apply leaves the list for good.
            Err(error) if error.contains("not-applicable") => {
                let list = one.list.iter().flatten().flatten();
                skip = list
                    .into_iter()
                    .find(|update| update.id == id)
                    .map(fresh::key);
            }
            Err(error) => drop(one.failed.insert(id, plainly(&error))),
        }
        if let Some(next) = one.queue.front().cloned() {
            update(next);
        } else {
            if std::mem::take(&mut one.all) {
                let words = words(native_text::current());
                let bad = one.failed.len();
                let note = if bad == 0 {
                    super::notes::Note::done("check", words.get("up.done"))
                } else {
                    let many = bad.to_string();
                    super::notes::Note::failed(&*words.with("up.someFailed", "n", &many))
                };
                self.say(note);
            }
            spawn(crate::plugin_tools::app_updates(Some(true)));
        }
        match skip {
            Some(key) => self.use_fresh(New::Skip(key)),
            None => self.show_gauge(false),
        }
    }

    fn use_chore(&mut self, chore: Chore) {
        let now = self.said_at;
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let (written, writing) = (gauge.written.clone(), gauge.chores.writing.clone());
        match &chore {
            Chore::Name(id) => {
                let text = self.task(id)["text"].as_str().unwrap_or("").to_string();
                if let Some(gauge) = &mut self.desk.gauge {
                    gauge.chores.writing = Writing::Name(id.clone());
                    gauge.written = text;
                }
                return self.write_in_gauge();
            }
            Chore::Bell(id) => {
                if matches!(&writing, Writing::Bell(of, _) if of == id) {
                    gauge.chores.writing = Writing::New;
                    gauge.written.clear();
                    return self.show_gauge(false);
                }
                let id = id.clone();
                let bell = self.task(&id)["remind"].clone();
                let days = bell["days"].as_array().into_iter().flatten();
                let days = days.filter_map(|day| Some(day.as_u64()? as u8)).collect();
                let next = format!("{:02}:00", (now.hour + 1) % 24);
                let at = bell["at"].as_str().map_or(next, str::to_string);
                if let Some(gauge) = &mut self.desk.gauge {
                    gauge.chores.writing = Writing::Bell(id, days);
                    gauge.written = at;
                }
                return self.write_in_gauge();
            }
            Chore::Day(day) => {
                if let Writing::Bell(_, days) = &mut gauge.chores.writing {
                    match days.iter().position(|other| other == day) {
                        Some(at) => drop(days.remove(at)),
                        None => days.push(*day),
                    }
                }
                return self.show_gauge(false);
            }
            _ => {}
        }
        let id = format!("t{:x}", crate::clock::now_ms());
        let done =
            self.style_gauge(|style| chores::apply(&chore, style, &written, &writing, (&now, id)));
        let ends = matches!(
            chore,
            Chore::Add | Chore::Keep | Chore::NoBell | Chore::Gone(_)
        );
        if let Some(gauge) = self.desk.gauge.as_mut().filter(|_| done && ends) {
            gauge.chores.writing = Writing::New;
            gauge.written.clear();
        }
        self.show_gauge(false);
    }

    /// A link that was let go on the bar. On its own card it begins at once,
    /// and so does what can only be saved in one way.
    pub(super) fn take_link(&mut self, url: &str, card: Option<String>) {
        let Some(url) = fetches::link(url) else {
            return;
        };
        let pins = self.cfg.pinned.iter();
        let mut pins = pins.flat_map(|pin| std::iter::once(pin).chain(&pin.children));
        let on = pins.find(|pin| pin.kind == "widget" && widget_of(pin) == "collector");
        let own = on.map(|pin| pin.id.clone());
        let begins = card.is_some() || fetches::kind_of(&url) != "media";
        let id = card.or(own).unwrap_or_else(|| COLLECTOR.into());
        let at = self.shown.iter().position(|shown| shown.tile.id == id);
        let anchor = self.beside_tile(at);
        if !self.open_gauge(&id, anchor, false) {
            return;
        }
        if let Some(gauge) = &mut self.desk.gauge {
            gauge.written = url;
        }
        if begins {
            self.use_fetch(Fetch::Add);
        }
        self.show_gauge(false);
    }

    fn use_fetch(&mut self, what: Fetch) {
        let taste = fetches::Taste {
            format: self.cfg.collector_format.clone(),
            quality: self.cfg.collector_quality.clone(),
            folder: self.cfg.collector_directory.clone(),
        };
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let all = &mut self.desk.fetches;
        gauge.form.error = None;
        match what {
            Fetch::Mode(mode) => gauge.form.mode = mode,
            Fetch::Add => {
                let wishes = fetches::wishes(&gauge.written, gauge.form.mode, &taste);
                match wishes.map(|wishes| all.add(wishes)) {
                    Ok(true) => gauge.written.clear(),
                    Ok(false) => gauge.form.error = Some("refine.queueFull"),
                    Err(why) => gauge.form.error = Some(why),
                }
            }
            Fetch::Cancel(id) => {
                if all.cancel(id) {
                    let name = fetches::called(id);
                    std::thread::spawn(|| crate::plugin_tools::plugin_cancel_download(name));
                }
            }
            Fetch::Again(id) => {
                if !all.again(id) {
                    gauge.form.error = Some("refine.queueFull");
                }
            }
            Fetch::Clear => all.clear(),
        }
        self.fetch_next();
        self.show_gauge(false);
    }

    fn fetch_next(&mut self) {
        let Some(job) = self.desk.fetches.next() else {
            return;
        };
        let app = self.app;
        spawn(async move {
            let wish = job.wish;
            let done = crate::plugin_tools::plugin_download(
                app,
                wish.url,
                Some(wish.folder),
                Some(wish.format),
                Some(fetches::called(job.id)),
                Some(wish.quality),
            );
            let done = done.await.map_err(|error| match error.as_str() {
                "download cancelled" => error,
                error => plainly(error),
            });
            hears(Heard::Fetched(job.id, done));
        });
    }

    fn fetched(&mut self, id: u32, done: Result<String, String>) {
        if let Ok(path) = &done {
            let words = words(native_text::current());
            let file = std::path::Path::new(path).file_name();
            let name = file.map(|name| name.to_string_lossy().into_owned());
            let button =
                |glyph, key: &str, act| super::notes::Button::new(glyph, words.get(key), act);
            let buttons = vec![
                button("folder", "dl.open", Act::Location(path.clone())),
                button(
                    "external",
                    "refine.openFile",
                    Act::Launch(path.clone(), Vec::new()),
                ),
            ];
            let note = super::notes::Note::news("download", words.get("dl.done"), buttons);
            self.say(note.says(name.unwrap_or_default()).of("downloads"));
        }
        self.desk.fetches.ended(id, done);
        self.fetch_next();
        self.renew_gauge();
    }

    fn use_mind(&mut self, what: Mind) {
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        match what {
            Mind::How => gauge.minds.how = !gauge.minds.how,
            Mind::Look => {
                gauge.minds.gone = false;
                spawn(async {
                    let plans = crate::ai_watch::ai_usage(Some(true)).await;
                    if let Ok(plans) = serde_json::to_value(plans) {
                        tell(Tell::Said(Topic::Plans, plans));
                    }
                });
                std::thread::spawn(look_at_minds);
            }
            Mind::Go(id, window) => {
                std::thread::spawn(move || {
                    // It may be the window of something else by now.
                    let own = win::agent_windows().into_iter();
                    let there = own.into_iter().any(|one| one == (id.as_str(), window));
                    let went = there && win::focus_window(window);
                    hears(Heard::Went(went));
                    if !went {
                        look_at_minds();
                    }
                });
            }
        }
        self.show_gauge(false);
    }

    /// Take the note that is written in, as it is kept.
    fn open_notes(&mut self) {
        if self.gauge_kind() != "notes" {
            return;
        }
        let pin = self.desk.gauge.as_ref();
        let pin = pin.and_then(|gauge| self.gauge_pin(&gauge.id));
        let Some(pin) = pin else {
            return;
        };
        let now = scribbles::active(&Style::of(&pin).whole());
        let key = scribbles::draft_key(&pin.id, &now.id);
        if let Some(gauge) = &mut self.desk.gauge {
            gauge.written = now.text.clone();
            gauge.scribbles = scribbles::Scribbles {
                id: now.id.clone(),
                ..Default::default()
            };
        }
        // A page may have left one that it could not keep.
        spawn(async move {
            let found = crate::note_commands::read_note_draft(key.clone()).await;
            if let Ok(Some(text)) = found {
                hears(Heard::Draft(now.id, text));
            }
        });
    }

    /// What is written, where it is kept. False: it could not be.
    fn keep_note(&mut self) -> bool {
        self.desk.note_at = None;
        let Some(gauge) = self.desk.gauge.as_ref() else {
            return true;
        };
        if !gauge.scribbles.unsaved {
            return true;
        }
        let (id, text) = (gauge.scribbles.id.clone(), gauge.written.clone());
        let now = crate::clock::now_ms();
        self.style_gauge(|style| scribbles::write(style, &id, &text, now));
        let pin = self.desk.gauge.as_ref();
        let pin = pin.and_then(|gauge| self.gauge_pin(&gauge.id));
        let kept = pin.is_some_and(|pin| {
            let all = scribbles::notes(&Style::of(&pin).whole());
            all.iter().any(|note| note.id == id && note.text == text)
        });
        if let Some(gauge) = &mut self.desk.gauge {
            gauge.scribbles.unsaved = !kept;
            gauge.scribbles.failed = !kept;
        }
        kept
    }

    fn use_note(&mut self, what: Scribble) {
        if !self.keep_note() {
            // It would be lost: it stays where it can be copied.
            return self.show_gauge(false);
        }
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let note = &mut gauge.scribbles;
        match &what {
            Scribble::Gone if !note.sure && !gauge.written.trim().is_empty() => {
                note.sure = true;
                return self.show_gauge(false);
            }
            Scribble::Recover(back) => {
                let Some(lost) = note.lost.take() else {
                    return;
                };
                let key = scribbles::draft_key(&gauge.id, &note.id);
                if *back {
                    gauge.written = lost.clone();
                    note.unsaved = true;
                    if !self.keep_note() {
                        return self.show_gauge(false);
                    }
                }
                // Only once it is kept, or was not wanted.
                spawn(crate::note_commands::clear_note_draft(key, lost));
                return self.write_in_gauge();
            }
            _ => {}
        }
        let now = crate::clock::now_ms();
        let id = format!("n{now:x}");
        self.style_gauge(|style| scribbles::apply(&what, style, now, id));
        self.open_notes();
        self.write_in_gauge();
    }

    fn task(&self, id: &str) -> serde_json::Value {
        let pin = self.desk.gauge.as_ref();
        let pin = pin.and_then(|gauge| self.gauge_pin(&gauge.id));
        let found = pin.as_ref().and_then(|pin| {
            let tasks = Style::of(pin).list("tasks");
            tasks.iter().find(|one| one["id"] == id).cloned()
        });
        found.unwrap_or_default()
    }

    pub(super) fn write_in_gauge(&mut self) {
        self.show_gauge(true);
        if let Some(panel) = &mut self.desk.gauge_panel {
            panel.write_in(true);
        }
        self.wake();
    }

    fn sound(&mut self, which: usize) -> Option<&mut Sound> {
        self.desk.gauge.as_mut()?.sounds.as_mut()?.get_mut(which)
    }
}

fn update(id: String) {
    spawn(async move {
        let done = crate::plugin_tools::app_update(Some(id.clone())).await;
        hears(Heard::Updated(id, done));
    });
}

/// Asked again every few seconds while its panel is open.
fn read_warmth() {
    spawn(async {
        let read = crate::sensors::sensors().await;
        let there = crate::plugins::find("librehardwaremonitor");
        let there = there.is_some_and(|one| crate::plugins::status(one).installed);
        hears(Heard::Warmth(read, there));
    });
}

/// Whose windows are open.
fn look_at_minds() {
    let windows = win::agent_windows().into_iter();
    let windows = windows.map(|(id, window)| (id.to_string(), window));
    let calls = crate::windows_commands::attention_windows().into_iter();
    let calls = calls.map(|one| one as isize);
    hears(Heard::Minds(windows.collect(), calls.collect()));
}

/// So the desk can begin with one.
pub(super) fn trace() -> Trace {
    Trace::default()
}
