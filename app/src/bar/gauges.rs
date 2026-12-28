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
use super::hears::News;
use super::links::Link;
use super::mail::Post;
use super::minds::Mind;
use super::notes::Button;
use super::paint::Type;
use super::panel::{Panel, Used};
use super::parts::{NOTED, PAPER};
use super::pins;
use super::screen::{cover_of, tell, Stage, Tell};
use super::scribbles::{self, Scribble};
use super::sheet::{Act, Kind, Look, Sheet};
use super::sky::{Air, City, Forecast};
use super::tiles::{name_of, player};
use super::words::{days_of, words};
use crate::assistant::help::{help, Part};
use crate::clipboard::ClipEntry;
use crate::config::PinnedApp;
use crate::host::{block_on, spawn};
use crate::plugin_tools::AppUpdate;
use crate::{native_text, win};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK};

/// What is written in a note is kept this long after it begins to change.
const KEEP: Duration = Duration::from_millis(700);
/// Apps begin and end to sound while the panel is open.
const LISTEN: Duration = Duration::from_secs(2);

/// The day weeks begin with on this PC; 0 is Sunday.
pub(super) fn week_start() -> u8 {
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
    fn read<T: serde::de::DeserializeOwned>(all: &serde_json::Value, key: &str) -> Option<T> {
        serde_json::from_value(all[key].clone()).ok()
    }
    let agents: Option<Vec<super::Agent>> = read(&all, "agents");
    let said = [
        read(&all, "media").map(|media| News::Media(Some(media))),
        read(&all, "volume").map(|(level, muted)| News::Volume(level, muted)),
        read(&all, "battery").map(|battery| News::Battery(Some(battery))),
        read(&all, "devices").map(News::Devices),
        read(&all, "plans").map(News::Coding),
        agents.map(|all| News::Agent(all.into_iter().next())),
    ];
    said.into_iter().flatten().for_each(super::hear);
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
    Fine(Vec<crate::kin::logi::Fine>),
    /// Who fills the mail, and which of them OpenCode chose.
    Senders(Result<Vec<crate::kin::post::Sender>, crate::kin::post::Why>),
    Chosen(Result<Value, String>),
    /// What a mail says in short.
    Short(u64, Result<String, String>),
    /// The meetings there were, and what came out of one.
    Meets(Result<Vec<crate::kin::meets::Meeting>, crate::kin::meets::Why>),
    Met(
        String,
        Result<crate::kin::meets::Told, crate::kin::meets::Why>,
    ),
    /// Words to answer a chat with.
    Words(u32, Result<String, String>),
    /// Something of the mail was done, well or not.
    Posted(Result<(), String>),
    Cleaned(Result<crate::kin::post::Gone, crate::kin::post::Why>),
    /// Whether it did what it was asked.
    Tried(String, bool),
    Radio(Option<bool>),
    Lights(Result<Vec<String>, String>),
    Forecast(String, Result<Forecast, ()>),
    Cities(Result<Vec<City>, ()>),
    Updates(Result<Vec<crate::plugin_tools::AppUpdate>, String>),
    /// How far the download of one is; None: it is being installed.
    Updating(String, Option<f32>),
    Updated(String, Result<(), String>),
    /// For the pictures: these are on their way.
    #[cfg(debug_assertions)]
    Going(Vec<String>),
    /// The windows of OpenCode, and whether one asks for attention.
    Minds(Vec<isize>, bool),
    /// The sensors, and whether their program is here.
    Warmth(Option<Vec<crate::sensors::Sensor>>, bool),
    Warmed(Result<Vec<crate::sensors::Sensor>, String>),
    /// One was saved, or why not.
    Fetched(u32, Result<String, String>),
    /// The program that saves is on this PC.
    Saves(bool),
    /// The window that was chosen: it is there, or not.
    Went(bool),
    /// What Booki 1 left unsaved of a note.
    Draft(String, String),
}

fn hears(what: Heard) {
    tell(Tell::Known(Known::Heard(what)));
}

/// Tell a device something, and read again all that OpenLogi knows of them.
fn look_finely(first: impl FnOnce() -> Result<(), crate::kin::logi::Why> + Send + 'static) {
    if !crate::kin::logi::there() {
        return;
    }
    std::thread::spawn(move || {
        if let Err(why) = first() {
            log::warn!("OpenLogi: {why:?}");
            let says = super::desk::text("fine.failed");
            crate::bar::say(super::notes::Note::failed(says));
        }
        hears(Heard::Fine(crate::kin::logi::fine()));
    });
}

fn look_at_meets() {
    std::thread::spawn(|| hears(Heard::Meets(crate::kin::meets::last())));
}

/// A picture that was copied, as a file for a while.
fn picture_file(id: &str) -> Option<std::path::PathBuf> {
    let png = crate::clipboard_images::bytes(id)?;
    let now = super::screen::now();
    let name = super::desk::text("clip.image");
    let when = format!(
        "{} {:02}.{:02}.{:02}",
        now.date(),
        now.hour,
        now.minute,
        now.second
    );
    let folder = std::env::temp_dir().join(env!("BOOKI_DATA"));
    std::fs::create_dir_all(&folder).ok()?;
    let file = folder.join(format!("{name} {when}.png"));
    std::fs::write(&file, png.as_slice()).ok()?;
    Some(file)
}

/// OpenCode is told what a mail says, and gives back a text.
async fn mind_mail(id: u64, rules: &'static str) -> Result<(u64, String), String> {
    use crate::assistant::help::text_of;
    let read = crate::util::blocking(move || crate::kin::post::read(id)).await?;
    let (message, body) = read.map_err(|_| "mail".to_string())?;
    let body: String = body.chars().take(5_000).collect();
    if body.trim().is_empty() {
        return Err("mail".into());
    }
    let about = json!({ "text": body, "language": native_text::current() });
    let answer = help(Part::Mail, rules, about).await?;
    let text = text_of(&answer, "text", 4_000).ok_or("answer")?;
    Ok((message, text))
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
        ("openrgb profile", "perr.profile"),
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
            hears(Heard::Minds(vec![1], false));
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
            let all_going = all["updating"].clone();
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
            // And one of them on its way, with those that wait.
            let going = all_going.as_array().into_iter().flatten();
            let going: Vec<String> = going
                .filter_map(|one| one.as_str().map(str::to_string))
                .collect();
            if !going.is_empty() {
                hears(Heard::Going(going));
            }
        }
        "weather" => return false,
        _ => {}
    }
    true
}

impl Stage {
    /// Its panel, when it is one of these.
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
            comes: super::sheet::Comes::Unfolds,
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
        let day = match widget_of(&pin) {
            "clock" if self.cfg.uses("day") => Some(self.day()),
            _ => None,
        };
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
            day: day.as_ref(),
            jobs: &self.desk.fetches.jobs,
            week_start: week_start(),
            accent: self.skin.as_ref()?.mark,
            tallest: self.tallest(),
            fresh: &self.desk.fresh,
            ignored: &self.cfg.ignored_updates,
            reads: self.desk.chat.talk.ready == Some(true)
                && crate::assistant::help::wanted(&self.cfg, Part::Mail),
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

    /// What there is today, of all that the dock knows.
    fn day(&self) -> super::day::Day {
        fn find<'a>(pins: &'a [PinnedApp], widget: &str) -> Option<&'a PinnedApp> {
            pins.iter().find_map(|pin| {
                let own = pin.kind == "widget" && widget_of(pin) == widget;
                own.then_some(pin).or_else(|| find(&pin.children, widget))
            })
        }
        let words = words(native_text::current());
        let sight = super::cards::Sight {
            now: self.said_at,
            words,
            seen: &self.around.readings,
            turn: self.around.turn,
            ignored: &self.cfg.ignored_updates,
            player: None,
            pins: &self.cfg.pinned,
            week_start: self.around.week_start,
        };
        let mut asides = Vec::new();
        let sky =
            find(&self.cfg.pinned, "weather").map(|pin| (pin, super::cards::card(pin, &sight)));
        if let Some((pin, card)) = sky {
            if let super::cards::Body::Lines { value, label } = &card.body {
                if value.starts_with(|c: char| c.is_ascii_digit() || c == '-') {
                    asides.push((card.glyph, format!("{value} · {label}"), pin.id.clone()));
                }
            }
        }
        if let Some(pin) = find(&self.cfg.pinned, "notes") {
            let style = pin.style.clone().unwrap_or_default();
            let text = scribbles::active(&style).text;
            let line = text.lines().map(str::trim).find(|line| !line.is_empty());
            if let Some(line) = line {
                asides.push(("note", line.chars().take(80).collect(), pin.id.clone()));
            }
        }
        let helps = crate::assistant::help::wanted(&self.cfg, Part::Day);
        let agenda = &self.around.readings.agenda;
        let things = super::day::things(&self.cfg.pinned, agenda, &self.said_at);
        // Only on a day with nothing, and only to who has given none.
        let bare = things.is_empty() && !super::agenda::any();
        let clock = self.desk.gauge.as_ref().map(|gauge| gauge.id.clone());
        super::day::Day {
            things,
            offers: clock.filter(|_| bare),
            asides,
            asks: helps && self.desk.chat.talk.ready == Some(true),
            thinks: self
                .desk
                .gauge
                .as_ref()
                .is_some_and(|gauge| gauge.form.thinks),
        }
    }

    /// What is written in the line of the day.
    fn day_add(&mut self, apart: bool) {
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let text = gauge.written.trim().to_string();
        if text.is_empty() {
            return;
        }
        if !apart {
            gauge.written.clear();
            let now = self.said_at;
            let wish = super::wishes::read(&text, &now, &[]);
            let task = wish.filter(|wish| matches!(wish, super::wishes::Wish::Task(..)));
            self.grant(task.unwrap_or(super::wishes::Wish::Task(text, None)));
            return self.write_in_gauge();
        }
        gauge.form.thinks = true;
        self.show_gauge(false);
        let now = self.said_at;
        spawn(async move {
            let clock = format!("{} {:02}:{:02}", now.date(), now.hour, now.minute);
            let about = json!({ "text": text, "now": clock, "language": native_text::current() });
            let answer = help(Part::Day, super::day::RULES, about).await;
            tell(Tell::Known(Known::DayMinded(answer)));
        });
    }

    pub(super) fn day_minded(&mut self, answer: Result<Value, String>) {
        let words = words(native_text::current());
        let now = self.said_at;
        let all = answer.and_then(|answer| {
            let all = super::day::apart(&answer, &now);
            (!all.is_empty())
                .then_some(all)
                .ok_or_else(|| "answer".into())
        });
        if let Some(gauge) = &mut self.desk.gauge {
            gauge.form.thinks = false;
            if all.is_ok() {
                gauge.written.clear();
            }
        }
        match all {
            Ok(all) => {
                let from = crate::clock::now_ms();
                let mut ids = Vec::new();
                self.with_focus(|style| {
                    for (nth, (text, bell)) in all.iter().enumerate() {
                        let id = format!("t{:x}", from + nth as i64);
                        if chores::put(style, text, bell.clone(), id.clone()) {
                            ids.push(id);
                        }
                    }
                    !ids.is_empty()
                });
                let says = match all.as_slice() {
                    [(text, _)] => text.clone(),
                    _ => words.with("day.added", "n", &ids.len().to_string()),
                };
                let undo = Button::new("undo", words.get("act.undo"), Act::NoTasks(ids));
                self.say(super::notes::Note::done("check", says).with(undo));
            }
            Err(error) => self.help_failed(&error),
        }
        self.renew_gauge();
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
        let remembers = (
            crate::clipboard::clip_limit(&self.cfg),
            self.cfg.clipboard_persist,
        );
        if let Some(gauge) = &mut self.desk.gauge {
            gauge.clips.compact = compact;
            (gauge.clips.most, gauge.clips.stays) = remembers;
            gauge.clips.renew(clips);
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
            Clip::Only(sort) => {
                gauge.clips.only = sort;
                if let Some(panel) = &mut self.desk.gauge_panel {
                    panel.scroll_to(0.0);
                }
            }
            Clip::Pick(id) => {
                let picks = &mut gauge.clips.picks;
                match picks.iter().position(|one| *one == id) {
                    Some(at) => drop(picks.remove(at)),
                    None => picks.push(id),
                }
                self.close_menu();
            }
            Clip::Together(copies) => {
                let text = gauge.clips.together();
                gauge.clips.picks.clear();
                if copies && !text.is_empty() {
                    spawn(clips::clipboard_copy(text));
                    let says = super::desk::text("clip.joined");
                    crate::bar::say(super::notes::Note::done("copy", says));
                }
            }
            Clip::Name(id) => {
                let name = gauge.clips.get(id).map(|one| one.name.clone());
                gauge.written = name.unwrap_or_default();
                gauge.clips.naming = Some(id);
                self.close_menu();
                return self.write_in_gauge();
            }
            Clip::Named(keeps) => {
                let name = std::mem::take(&mut gauge.written);
                if let Some(id) = gauge.clips.naming.take().filter(|_| keeps) {
                    spawn(clips::clipboard_name(id, name));
                }
            }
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
            Clip::Open(at) => {
                self.close_gauge();
                return self.run(Act::Launch(at, Vec::new()), Held::default());
            }
            Clip::Fetch(at) => {
                self.close_gauge();
                return self.take_link(&at, None);
            }
            Clip::As(text) => drop(spawn(clips::clipboard_copy(text))),
            Clip::Wear([r, g, b]) => {
                let code = format!("#{r:02x}{g:02x}{b:02x}");
                let all = [
                    ("colorSource", "custom".to_string()),
                    ("accent", code.clone()),
                ];
                let all = all.map(|(key, value)| (key.to_string(), value.into()));
                self.keep_all(all.into_iter().collect());
                let words = words(native_text::current());
                let note = super::notes::Note::done("palette", words.get("ap.accent"));
                return self.say(note.says(code));
            }
            Clip::Note(id) => {
                let Some(text) = gauge.clips.get(id).map(|one| one.text.clone()) else {
                    return;
                };
                self.close_gauge();
                return self.keep_in_note(&text);
            }
            Clip::Remind(id) => {
                let text = gauge.clips.get(id).map(|one| one.text.trim().to_string());
                let now = self.said_at;
                let wish = text.map(|text| match super::sense::what(&text, &now) {
                    super::sense::What::When(when, what) => {
                        super::wishes::Wish::Task(what, Some(when))
                    }
                    _ => super::wishes::Wish::Task(text, None),
                });
                self.close_gauge();
                if let Some(wish) = wish {
                    self.grant(wish);
                }
                return;
            }
            Clip::Mind(id, mind) => {
                let Some(text) = gauge
                    .clips
                    .get(id)
                    .filter(|one| {
                        !one.private
                            && one.image.is_none()
                            && crate::clipboard::can_share(id, &one.text)
                    })
                    .map(|one| one.text.clone())
                else {
                    return;
                };
                gauge.clips.minding = Some(id);
                self.close_menu();
                let about = json!({
                    "do": mind.name(), "text": text, "language": native_text::current(),
                });
                spawn(async move {
                    let answer = help(Part::Clip, super::clips::RULES, about).await;
                    tell(Tell::Known(Known::ClipMinded(id, answer)));
                });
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

    /// The panel of the mail, where who fills it is ticked.
    pub(super) fn clean_mail(&mut self) {
        let pins = self.cfg.pinned.iter();
        let mut all = pins.flat_map(|pin| std::iter::once(pin).chain(&pin.children));
        let id = all.find(|pin| pin.widget.as_deref() == Some("mail"));
        let Some(id) = id.map(|pin| pin.id.clone()) else {
            return;
        };
        let at = self.shown.iter().position(|shown| shown.tile.id == id);
        if self.open_gauge(&id, self.beside_tile(at), false) {
            self.use_post(Post::Clean(true));
        }
    }

    pub(super) fn use_post(&mut self, post: Post) {
        use crate::kin::post as godwit;
        use crate::util::blocking;
        if let Post::Undo(batches) = post {
            std::thread::spawn(move || {
                let says = super::desk::text(match godwit::undo(&batches) {
                    Ok(()) => "mail.back2",
                    Err(_) => "mail.noUndo",
                });
                crate::bar::say(super::notes::Note::done("undo", says));
                crate::on_screen::mail_soon();
            });
            return;
        }
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let mail = &mut gauge.mail;
        match post.clone() {
            Post::Undo(_) => {}
            Post::Unfold(id) => mail.open = (mail.open != Some(id)).then_some(id),
            Post::Look => {
                (mail.senders, mail.cleans) = (None, false);
                self.around.readings.mail = None;
                crate::on_screen::mail_soon();
            }
            Post::Godwit => {
                self.close_gauge();
                if let Some(program) = godwit::window() {
                    let program = program.to_string_lossy().into_owned();
                    self.run(Act::Launch(program, Vec::new()), Held::default());
                }
                return;
            }
            Post::Open(id) => {
                self.close_gauge();
                std::thread::spawn(move || {
                    if godwit::open(id).is_err() {
                        let says = super::desk::text("mail.noOpen");
                        crate::bar::say(super::notes::Note::failed(says));
                    }
                });
                return;
            }
            Post::Short(id) if mail.works.is_none() => {
                mail.works = Some(post);
                spawn(async move {
                    let answer = mind_mail(id, super::mail::SHORT).await;
                    hears(Heard::Short(id, answer.map(|(_, text)| text)));
                });
            }
            Post::Answer(id) if mail.works.is_none() => {
                mail.works = Some(post);
                spawn(async move {
                    let done = match mind_mail(id, super::mail::ANSWER).await {
                        Ok((message, text)) => {
                            let left = blocking(move || godwit::draft(message, &text)).await;
                            left.and_then(|left| left.map_err(|_| "mail".to_string()))
                        }
                        Err(error) => Err(error),
                    };
                    hears(Heard::Posted(done));
                });
            }
            Post::Clean(on) => {
                mail.cleans = on;
                if on && !matches!(mail.senders, Some(Ok(_))) {
                    mail.senders = None;
                    std::thread::spawn(|| hears(Heard::Senders(godwit::senders())));
                }
                if let Some(panel) = &mut self.desk.gauge_panel {
                    panel.scroll_to(0.0);
                }
            }
            Post::Tick(address) => {
                if !mail.chosen.remove(&address) {
                    mail.chosen.insert(address);
                }
            }
            Post::Choose if mail.works.is_none() => {
                let Some(Ok(all)) = &mail.senders else { return };
                let about = super::mail::told(all);
                mail.works = Some(post);
                spawn(async move {
                    let answer = help(Part::Mail, super::mail::CHOOSE, about).await;
                    hears(Heard::Chosen(answer));
                });
            }
            Post::Delete if mail.works.is_none() => {
                let from: Vec<String> = mail.chosen.iter().cloned().collect();
                mail.works = Some(post);
                let why = super::desk::text("mail.reason").to_string();
                std::thread::spawn(move || hears(Heard::Cleaned(godwit::delete(&from, &why))));
            }
            Post::Short(_) | Post::Answer(_) | Post::Choose | Post::Delete => return,
        }
        self.show_gauge(false);
        self.wake();
    }

    fn use_meet(&mut self, meet: super::meets::Meet) {
        use super::meets::Meet;
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let meets = &mut gauge.meets;
        match meet {
            Meet::Unfold(id) => {
                (meets.told, meets.taken) = (None, false);
                if meets.open.as_ref() == Some(&id) {
                    meets.open = None;
                } else {
                    meets.open = Some(id.clone());
                    std::thread::spawn(move || {
                        let told = crate::kin::meets::read(&id);
                        hears(Heard::Met(id, told));
                    });
                }
            }
            Meet::Look => {
                meets.all = None;
                look_at_meets();
            }
            Meet::Copy => {
                let Some(Ok(told)) = &meets.told else { return };
                spawn(crate::clipboard::clipboard_copy(told.summary.clone()));
                let says = super::desk::text("clip.copied");
                self.say(super::notes::Note::done("copy", says));
            }
            Meet::Tasks => {
                let Some(Ok(told)) = meets.told.clone().filter(|_| !meets.taken) else {
                    return;
                };
                meets.taken = true;
                let now = super::screen::now();
                let many = told.tasks.len().to_string();
                self.change(|pins| {
                    for text in &told.tasks {
                        let act = json!({ "act": "task", "text": text });
                        crate::assistant::add(&act, pins, &now);
                    }
                });
                let words = words(native_text::current());
                let says = words.with("meets.added", "n", &many);
                self.say(super::notes::Note::done("check", says));
            }
        }
        self.show_gauge(false);
        self.wake();
    }

    pub(super) fn use_talk(&mut self, talk: super::chats::Talk) {
        use super::chats::{self, Talk};
        let chats = match &self.around.readings.chats {
            Some(Ok(all)) => all.clone(),
            _ => Vec::new(),
        };
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let talks = &mut gauge.talks;
        match talk {
            Talk::Unfold(id) => talks.open = (talks.open != Some(id)).then_some(id),
            Talk::Open(app, id) => {
                self.close_gauge();
                return self.run(Act::OpenNotice(app, id), Held::default());
            }
            Talk::Answer(id) => {
                let Some((who, text)) = chats::told(&chats, id).filter(|_| talks.works.is_none())
                else {
                    return;
                };
                talks.works = Some(id);
                let about = json!({ "who": who, "text": text });
                spawn(async move {
                    let answer = help(Part::Mail, chats::RULES, about).await;
                    let text = answer.and_then(|answer| {
                        let text = crate::assistant::help::text_of(&answer, "text", 1_000);
                        text.ok_or_else(|| "answer".to_string())
                    });
                    hears(Heard::Words(id, text));
                });
            }
            Talk::Take => {
                let Some((id, text)) = talks.words.take() else {
                    return;
                };
                let app = chats.iter().find(|one| one.id == id);
                let app = app.map(|one| one.app_id.clone());
                self.close_gauge();
                spawn(crate::clipboard::clipboard_copy(text));
                let says = super::desk::text("chats.ready");
                self.say(super::notes::Note::done("copy", says));
                if let Some(app) = app {
                    self.run(Act::OpenNotice(app, id), Held::default());
                }
                return;
            }
            Talk::Allow => {
                self.close_gauge();
                spawn(async {
                    let access = crate::app_notices::app_notices_access(true).await;
                    if access != Ok("allowed") {
                        // Windows asks only once: after that, it is in its settings.
                        let page = "ms-settings:privacy-notifications".to_string();
                        let _ = crate::launch::launch_app(page, None, None).await;
                    }
                });
                return;
            }
        }
        self.show_gauge(false);
        self.wake();
    }

    /// What became of the cleaning, with a way back.
    fn cleaned(&mut self, done: Result<crate::kin::post::Gone, crate::kin::post::Why>) {
        use super::notes::{Button, Note};
        if let Some(gauge) = &mut self.desk.gauge {
            (gauge.mail.works, gauge.mail.senders) = (None, None);
            gauge.mail.cleans = false;
        }
        self.renew_gauge();
        crate::on_screen::mail_soon();
        let words = words(native_text::current());
        let note = match done {
            Err(_) => Note::failed(words.get("mail.noClean")),
            Ok(gone) if gone.asks => {
                Note::done("mail", words.get("mail.asks")).says(words.get("mail.asksHint"))
            }
            Ok(gone) if gone.many == 0 => {
                Note::done("mail", words.get("mail.nothing")).says(words.get("mail.nothingHint"))
            }
            Ok(gone) => {
                let says = words.with("mail.gone", "n", &gone.many.to_string());
                let kept = words.with("mail.kept", "n", &gone.kept.to_string());
                let back = Act::Post(Post::Undo(gone.batches));
                Note::done("trash", says)
                    .says(if gone.kept > 0 { &kept } else { "" })
                    .with(Button::new("undo", words.get("act.undo"), back))
            }
        };
        self.say(note);
    }

    /// What OpenCode made of it is read, and changed, before it is copied.
    pub(super) fn clip_minded(&mut self, id: u64, answer: Result<Value, String>) {
        let Some(gauge) = self.desk.gauge.as_mut() else {
            return;
        };
        if gauge.clips.minding != Some(id) {
            return;
        }
        gauge.clips.minding = None;
        let text = answer.and_then(|answer| {
            let text = |key| crate::assistant::help::text_of(&answer, key, 8_000);
            text("text").ok_or_else(|| "answer".to_string())
        });
        match text {
            Ok(text) => {
                gauge.written = text;
                gauge.clips.editing = Some(id);
                self.write_in_gauge();
            }
            Err(error) => {
                self.renew_gauge();
                self.help_failed(&error);
            }
        }
    }

    /// Why OpenCode was of no help, and what can be done about it.
    pub(super) fn help_failed(&mut self, error: &str) {
        let words = words(native_text::current());
        let key = match error {
            "secret" | "long" | "key" | "off" => format!("help.{error}"),
            _ => "help.failed".into(),
        };
        let note = super::notes::Note::failed(words.get(&key));
        self.say(match error {
            "secret" | "long" => note,
            _ => {
                let page = Act::Settings(Some("mind".into()));
                note.with(super::notes::Button::new("", words.get("m.settings"), page))
            }
        });
    }

    /// One more note, in the widget of the notes or in a new one.
    pub(super) fn keep_in_note(&mut self, text: &str) {
        fn notes_of(pins: &[PinnedApp]) -> Option<String> {
            pins.iter().find_map(|pin| {
                let own = pin.widget.as_deref() == Some("notes");
                own.then(|| pin.id.clone())
                    .or_else(|| notes_of(&pin.children))
            })
        }
        let id = notes_of(&self.cfg.pinned);
        let now = crate::clock::now_ms();
        self.change(|all| {
            let id = id.unwrap_or_else(|| {
                let id = pins::add(all, None, "", "", "widget");
                if let Some(pin) = pins::find_mut(all, &id) {
                    pin.widget = Some("notes".into());
                }
                id
            });
            if let Some(pin) = pins::find_mut(all, &id) {
                super::scribbles::add(pin.style.get_or_insert_with(|| json!({})), text, now);
            }
        });
        let words = words(native_text::current());
        self.say(super::notes::Note::done("note", words.get("clip.note")).says(text));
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
                Used::Take(at) => self.take_clip(at),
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
                    let clips = self.gauge_kind() == "clipboard"
                        && !self.edits_clip()
                        && !self.names_clip();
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
                Used::Entered(_) if self.gauge_kind() == "clock" => self.day_add(false),
                Used::Entered(_) if self.gauge_kind() == "collector" => self.use_fetch(Fetch::Add),
                Used::Entered(_) if self.gauge_kind() == "weather" => self.use_sky(Air::Find),
                Used::Entered(_) if self.gauge_kind() == "focus" => {
                    let gauge = self.desk.gauge.as_ref();
                    let new = gauge.is_some_and(|one| one.chores.writing == Writing::New);
                    self.use_chore(if new { Chore::Add } else { Chore::Keep });
                }
                Used::Entered(_) if self.edits_clip() => self.use_clip(Clip::Written(true)),
                Used::Entered(_) if self.names_clip() => self.use_clip(Clip::Named(true)),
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
                Used::Close if self.names_clip() => self.use_clip(Clip::Named(false)),
                Used::Close if self.picks_clips() => self.use_clip(Clip::Together(false)),
                Used::Close => self.close_gauge(),
                // She is at it: her answer is waited for, and then read.
                Used::Away if self.talks_on_dock() && self.desk.chat.at_it() => {
                    self.desk.chat.left = true;
                }
                // Its own menu is not somewhere else.
                Used::Away
                    if !self.desk.menu.as_ref().is_some_and(|menu| menu.shown)
                        && !self.asks_now() =>
                {
                    self.close_gauge();
                }
                _ => {}
            }
        }
    }

    /// Something that was copied goes into another program: a text as a text,
    /// and a picture as a file.
    fn take_clip(&mut self, at: usize) {
        let Some(panel) = &mut self.desk.gauge_panel else {
            return;
        };
        let id = panel
            .sheet
            .cells
            .get(at)
            .and_then(|cell| cell.id.parse().ok());
        panel.let_go();
        let window = panel.window().0 as isize;
        let gauge = self.desk.gauge.as_ref();
        let one = gauge.and_then(|gauge| gauge.clips.get(id?).cloned());
        let Some(one) = one else { return };
        let taken = match &one.image {
            None => win::give::give_text(&one.text),
            Some(image) => match picture_file(&image.id) {
                Some(file) => {
                    let path = file.to_string_lossy().into_owned();
                    let taken = super::folders::drag_out(window, vec![path]);
                    // Who took it has had the time to read it.
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(if taken { 90 } else { 1 }));
                        let _ = std::fs::remove_file(file);
                    });
                    taken
                }
                None => false,
            },
        };
        if taken {
            self.close_gauge();
        }
    }

    fn names_clip(&self) -> bool {
        let gauge = self.desk.gauge.as_ref();
        gauge.is_some_and(|gauge| gauge.clips.naming.is_some())
    }
    fn picks_clips(&self) -> bool {
        let gauge = self.desk.gauge.as_ref();
        gauge.is_some_and(|gauge| !gauge.clips.picks.is_empty())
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
            // With Ctrl, one more of those that go together, as anywhere.
            Act::Clip(Clip::Copy(id)) if held.ctrl => return self.use_clip(Clip::Pick(id)),
            Act::Clip(clip) => return self.use_clip(clip),
            Act::Link(link) => return self.use_link(link),
            Act::Post(post) => return self.use_post(post),
            Act::Talks(talk) => return self.use_talk(talk),
            Act::Meet(meet) => return self.use_meet(meet),
            Act::Sky(air) => return self.use_sky(air),
            Act::New(new) => return self.use_fresh(new),
            Act::Chore(chore) => return self.use_chore(chore),
            Act::DayAdd(apart) => return self.day_add(apart),
            Act::Task(widget, task, done) => {
                self.change(|pins| {
                    crate::reminders::answer(pins, &widget, &task, done);
                    if !done {
                        chores::undone(pins, &widget, &task);
                    }
                });
                return self.show_gauge(false);
            }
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
                if kind == "devices" {
                    look_finely(|| Ok(()));
                }
            }
            "lighting" => {
                spawn(async { hears(Heard::Lights(crate::plugin_tools::rgb_profiles().await)) });
            }
            "updates" => {
                let there = self.desk.fresh.other.is_none();
                if there {
                    self.desk.fresh.other = crate::plugin_tools::unigetui();
                }
                // What is on its way is not asked about.
                if self.desk.fresh.queue.is_empty() {
                    read_updates(None);
                }
            }
            "messages" => self.ask_ready(),
            "meetings" => look_at_meets(),
            "mail" => {
                self.ask_ready();
                crate::on_screen::mail_soon();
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
        // The card says it too, with its panel open or not.
        if let Heard::Radio(on) = what {
            self.around.readings.bluetooth = Some(on);
            self.refresh();
            return self.renew_gauge();
        }
        // Every update is told, whether its panel is still open or not.
        if let Heard::Fetched(id, done) = what {
            return self.fetched(id, done);
        }
        match what {
            // Told whether its panel is still open or not.
            Heard::Cleaned(done) => return self.cleaned(done),
            Heard::Posted(done) => {
                if let Some(gauge) = &mut self.desk.gauge {
                    gauge.mail.works = None;
                }
                self.renew_gauge();
                if let Err(error) = done {
                    self.help_failed(&error);
                }
                return;
            }
            Heard::Updated(id, result) => return self.updated(id, result),
            Heard::Updating(id, part) => {
                let fresh = &mut self.desk.fresh;
                if fresh.queue.front() == Some(&id) {
                    fresh.part = part;
                    self.tell_updates();
                }
                return;
            }
            #[cfg(debug_assertions)]
            Heard::Going(all) => {
                let fresh = &mut self.desk.fresh;
                (fresh.many, fresh.part) = (all.len() + 1, Some(0.42));
                fresh.queue = all.into();
                return self.tell_updates();
            }
            Heard::Updates(found) => {
                self.know_updates(found);
                self.meet_wants();
                return self.tell_updates();
            }
            _ => {}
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
            Heard::Fine(all) => gauge.links.fine = Some(all),
            Heard::Senders(all) => {
                if let Ok(all) = &all {
                    gauge.mail.chosen = super::mail::likely(all);
                }
                gauge.mail.senders = Some(all);
            }
            Heard::Chosen(answer) => {
                gauge.mail.works = None;
                match (answer, &gauge.mail.senders) {
                    (Ok(answer), Some(Ok(all))) => {
                        gauge.mail.chosen = super::mail::picked(all, &answer);
                    }
                    (Err(error), _) => {
                        self.renew_gauge();
                        return self.help_failed(&error);
                    }
                    _ => {}
                }
            }
            Heard::Meets(all) => gauge.meets.all = Some(all),
            Heard::Met(id, told) => {
                if gauge.meets.open.as_ref() == Some(&id) {
                    gauge.meets.told = Some(told);
                }
            }
            Heard::Words(id, answer) => {
                gauge.talks.works = None;
                match answer {
                    Ok(text) => gauge.talks.words = Some((id, text)),
                    Err(error) => {
                        self.renew_gauge();
                        return self.help_failed(&error);
                    }
                }
            }
            Heard::Short(id, answer) => {
                gauge.mail.works = None;
                match answer {
                    Ok(text) => gauge.mail.short = Some((id, text)),
                    Err(error) => {
                        self.renew_gauge();
                        return self.help_failed(&error);
                    }
                }
            }
            Heard::Tried(which, well) => {
                gauge.links.busy = None;
                gauge.links.failed = (!well).then_some(which);
            }
            Heard::Lights(all) => gauge.links.lights = Some(all),
            Heard::Forecast(place, answer) if gauge.sky.place == place => {
                gauge.sky.forecast = Some(answer);
            }
            Heard::Forecast(..) => return,
            Heard::Cities(all) => {
                gauge.sky.looking = false;
                gauge.sky.cities = Some(all);
            }
            Heard::Minds(windows, calls) => {
                gauge.minds.windows = windows;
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
            // Told before, with the panel open or not.
            _ => return,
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
                spawn(async move {
                    let done = crate::plugin_tools::rgb_apply(name.clone()).await;
                    if let Err(error) = &done {
                        crate::bar::say(super::notes::Note::failed(&*plainly(error)));
                    }
                    hears(Heard::Tried(name.unwrap_or_default(), done.is_ok()));
                });
            }
            Link::More(name) => {
                let open = gauge.links.more.as_ref() == Some(&name);
                gauge.links.more = (!open).then_some(name);
            }
            Link::Speed(id, speed) => {
                // It is seen at once, and corrected by what the device says.
                let fine = gauge.links.fine.iter_mut().flatten();
                for one in fine.filter(|one| one.id == id) {
                    if let Some((now, _)) = &mut one.speed {
                        *now = speed;
                    }
                }
                look_finely(move || crate::kin::logi::set_speed(&id, speed));
            }
            Link::Wheel(id, free) => {
                let fine = gauge.links.fine.iter_mut().flatten();
                for one in fine.filter(|one| one.id == id) {
                    one.free = Some(free);
                }
                look_finely(move || crate::kin::logi::set_free(&id, free));
            }
            Link::Lamps => {
                self.close_gauge();
                spawn(crate::plugin_tools::rgb_open());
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

    pub(super) fn use_fresh(&mut self, new: New) {
        let ignored = self.cfg.ignored_updates.clone();
        let one = &mut self.desk.fresh;
        match new {
            New::Parts => one.parts = !one.parts,
            New::Look => {
                one.list = None;
                one.failed.clear();
                read_updates(Some(true));
            }
            New::Skip(key) => self.skip_updates(|all| {
                all.retain(|other| *other != key);
                all.push(key);
            }),
            New::Again => {
                let all = one.list.iter().flatten().flatten();
                let there: Vec<String> = all.map(fresh::key).collect();
                self.skip_updates(|all| all.retain(|key| !there.contains(key)));
            }
            New::One(id) => self.queue_updates(vec![id]),
            New::All => {
                let shown = one.shown(&ignored, &std::collections::HashSet::new());
                let ids = shown.iter().map(|update| update.id.clone()).collect();
                self.queue_updates(ids);
            }
            New::Named(names) => {
                one.wants = Some(names);
                match one.list {
                    Some(Ok(_)) => self.meet_wants(),
                    _ => read_updates(None),
                }
            }
            New::Stop => {
                one.many -= one.queue.len().saturating_sub(1).min(one.many);
                one.queue.truncate(1);
            }
        }
        self.tell_updates();
    }

    /// The programs that were asked for by name, now that it is known which of
    /// them have a newer version.
    fn meet_wants(&mut self) {
        let words = words(native_text::current());
        let fresh = &mut self.desk.fresh;
        let Some(names) = fresh.wants.take() else {
            return;
        };
        if matches!(fresh.list, Some(Err(_))) {
            let says = words.get("perr.appInstaller");
            return self.say(super::notes::Note::failed(says));
        }
        let ids = fresh.called(&names, &self.cfg.ignored_updates);
        if ids.is_empty() {
            let says = match names.as_slice() {
                [name] => words.with("up.oneDone", "name", name),
                _ => words.get("up.none").to_string(),
            };
            return self.say(super::notes::Note::done("check", says));
        }
        self.queue_updates(ids);
    }

    fn skip_updates(&mut self, how: impl FnOnce(&mut Vec<String>)) {
        let saved = crate::config::update_soon(|cfg| {
            how(&mut cfg.ignored_updates);
            let old = cfg.ignored_updates.len().saturating_sub(200);
            cfg.ignored_updates.drain(..old);
            Ok(())
        });
        if saved.is_err() {
            super::desk::fail("status.saveError");
        }
        crate::bar::look_again();
    }

    /// What winget found. Those that were just updated are not said again.
    pub(super) fn know_updates(&mut self, found: Result<Vec<AppUpdate>, String>) {
        let fresh = &mut self.desk.fresh;
        let found = found.map(|mut all| {
            all.retain(|one| !fresh.done.contains(&fresh::key(one)));
            all
        });
        self.around.readings.updates = Some(found.clone().ok());
        fresh.list = Some(found);
    }

    /// The card on the dock and the panel say how it goes.
    fn tell_updates(&mut self) {
        self.around.readings.updating = self.desk.fresh.goes();
        self.refresh();
        if self.gauge_kind() == "updates" {
            self.show_gauge(false);
        }
    }

    /// The update of an app of the dock: its id, its name and the version.
    pub(super) fn newer(&self, id: &str) -> Option<(String, String, String)> {
        let pin = pins::find(&self.cfg.pinned, id).filter(|pin| pin.kind == "app")?;
        let fresh = &self.desk.fresh;
        let name = name_of(pin, words(native_text::current()));
        let one = fresh.of(&pin.path, &name, &self.cfg.ignored_updates)?;
        let waits = fresh.queue.contains(&one.id);
        (!waits).then(|| (one.id.clone(), one.name.clone(), one.available.clone()))
    }

    /// winget does one thing at a time: the others wait for their turn.
    fn queue_updates(&mut self, ids: Vec<String>) {
        let fresh = &mut self.desk.fresh;
        let idle = fresh.queue.is_empty();
        if idle {
            (fresh.many, fresh.bad, fresh.restart) = (0, 0, false);
        }
        for id in ids {
            fresh.failed.remove(&id);
            if !fresh.queue.contains(&id) {
                fresh.queue.push_back(id);
                fresh.many += 1;
            }
        }
        let Some(first) = fresh.queue.front().cloned().filter(|_| idle) else {
            return;
        };
        let name = fresh.named(&first).map(|one| one.name.clone());
        fresh.part = Some(0.0);
        update(first);
        // Asked for from a menu there is no panel to say it.
        if self.gauge_kind() != "updates" {
            let words = words(native_text::current());
            let says = words.with("up.goes", "name", &name.unwrap_or_default());
            self.say(super::notes::Note::done("download", says));
        }
    }

    fn updated(&mut self, id: String, result: Result<(), String>) {
        let seen = self.gauge_kind() == "updates";
        let words = words(native_text::current());
        let one = &mut self.desk.fresh;
        one.queue.retain(|other| *other != id);
        let update_of = one.named(&id).cloned();
        let name = update_of
            .as_ref()
            .map_or(id.clone(), |one| one.name.clone());
        let key = update_of.as_ref().map(fresh::key);
        let mut skip = None;
        let mut why = String::new();
        match result {
            Ok(()) => one.done.extend(key),
            Err(error) if error == "restart" => {
                one.restart = true;
                one.done.extend(key);
            }
            // One that winget cannot apply leaves the list for good.
            Err(error) if error == "not-applicable" => skip = key,
            Err(error) => {
                one.bad += 1;
                why = match error.as_str() {
                    "in-use" => words.with("up.inUse", "name", &name),
                    "offline" => words.get("up.offline").to_string(),
                    other => plainly(other),
                };
                one.failed.insert(id.clone(), why.clone());
            }
        }
        if let Some(next) = one.queue.front().cloned() {
            one.part = Some(0.0);
            update(next);
        } else {
            // All of them are told together at the end; one, by its name.
            let (many, bad) = (one.many, one.bad);
            let detail = if one.restart {
                words.get("up.restart")
            } else {
                ""
            };
            let note = match (many, bad) {
                _ if skip.is_some() && many == 1 => {
                    super::notes::Note::failed(words.with("up.cannot", "name", &name))
                }
                (1, 0) => {
                    super::notes::Note::done("check", words.with("up.oneDone", "name", &name))
                }
                (1, _) => {
                    let again = Act::New(New::One(id));
                    let again = Button::new("refresh", words.get("focus.retry"), again);
                    let says = words.with("up.oneFailed", "name", &name);
                    super::notes::Note::failed(says).says(why).with(again)
                }
                (_, 0) => super::notes::Note::done("check", words.get("up.done")),
                (_, bad) => {
                    let says = words.with("up.someFailed", "n", &bad.to_string());
                    super::notes::Note::failed(says)
                }
            };
            let note = if detail.is_empty() {
                note
            } else {
                note.says(detail)
            };
            one.many = 0;
            if !seen || many > 1 || !detail.is_empty() {
                self.say(note);
            }
            read_updates(Some(true));
        }
        // Gone from the card and from the panel at once.
        if let Some(Ok(all)) = self.desk.fresh.list.clone() {
            self.know_updates(Ok(all));
        }
        match skip {
            Some(key) => self.use_fresh(New::Skip(key)),
            None => self.tell_updates(),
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
        spawn(async move {
            let wish = job.wish;
            let done = crate::plugin_tools::plugin_download(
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
            Mind::Look => {
                gauge.minds.gone = false;
                spawn(async {
                    let now = crate::ai_watch::usage(true).await;
                    super::hear(News::Coding(now));
                });
                std::thread::spawn(look_at_minds);
            }
            Mind::Go(window) => {
                std::thread::spawn(move || {
                    // It may be the window of something else by now.
                    let went =
                        win::opencode_windows().contains(&window) && win::focus_window(window);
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
        // Booki 1 may have left one that it could not keep.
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
    let its = id.clone();
    let mut said = None;
    let goes = move |part: Option<f32>| {
        // winget writes many times a second.
        let step = part.map(|part| (part * 50.0) as u32);
        if said != Some(step) {
            said = Some(step);
            hears(Heard::Updating(its.clone(), part));
        }
    };
    spawn(async move {
        let done = crate::plugin_tools::app_update(id.clone(), goes).await;
        hears(Heard::Updated(id, done));
    });
}

fn read_updates(anew: Option<bool>) {
    spawn(async move { hears(Heard::Updates(crate::plugin_tools::app_updates(anew).await)) });
}

/// What can be done of the updates that were found, from their notice.
pub(super) fn for_updates(all: &[crate::config::PinnedApp]) -> Vec<Button> {
    let words = words(native_text::current());
    let card = all
        .iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
        .find(|pin| pin.kind == "widget" && pin.widget.as_deref() == Some("updates"));
    let sees =
        card.map(|pin| Button::new("", words.get("plugins.review"), Act::Open(pin.id.clone())));
    let all = Button::new("download", words.get("up.all"), Act::New(New::All)).kind(Kind::Primary);
    std::iter::once(all).chain(sees).collect()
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
    let windows = win::opencode_windows();
    let calls = crate::windows_commands::attention_windows();
    let calls = calls
        .into_iter()
        .any(|one| windows.contains(&(one as isize)));
    hears(Heard::Minds(windows, calls));
}

/// So the desk can begin with one.
pub(super) fn trace() -> Trace {
    Trace::default()
}
