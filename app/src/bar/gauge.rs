//! The panels of the widgets that are looked at most: the song, the volume of
//! each app, batteries, how loaded the PC is, and the clock with its month.
use super::cards::{own_device, widget_of, Device, Load, Media, Readings, Style};
use super::chores::Chores;
use super::clips::{Clip, Clips};
use super::fetches::{Form, Job, COLLECTOR};
use super::field::Field;
use super::fresh::{Fresh, New};
use super::links::{pages, Links};
use super::minds::{Mind, Minds};
use super::scribbles::{Scribble, Scribbles};
use super::sheet::{Act, Cell, Kind, Look, Sheet};
use super::sky::{Air, Sky};
use super::tiles::{stand, Picture};
use super::words::{civil, days_of, Now, Words};
use crate::colour::Rgb;
use crate::config::PinnedApp;
use crate::reminders::Coming;

const WIDE: f32 = 320.0;
pub(crate) const PAD: f32 = 14.0;
pub(crate) const INNER: f32 = WIDE - PAD * 2.0;
/// Points of the trace of a reading: a couple of minutes.
const KEPT: usize = 48;
pub(crate) const AUDIO: &str = "__audio";
/// The talk with the Assistant, and the same without a card on the dock.
pub(crate) const ASSISTANT: &str = "assistant";
pub(crate) const ASSISTANT_ALONE: &str = "__assistant";

pub(crate) fn button(at: super::sheet::Box4, glyph: &'static str, kind: Kind, says: &str) -> Cell {
    Cell::new(at, Look::Button { glyph, kind }, says)
}
/// The name of a part of a panel.
pub(crate) fn label(cells: &mut Vec<Cell>, y: f32, says: &str) -> f32 {
    cells.push(Cell::new([PAD, y, INNER, 24.0], Look::Label, says));
    y + 28.0
}
/// A line in place of what there is not.
pub(crate) fn nothing(cells: &mut Vec<Cell>, y: f32, says: &str) -> f32 {
    let look = said(12.5, false, true, true);
    cells.push(Cell::new([PAD, y, INNER, 40.0], look, says));
    y + 46.0
}

/// What makes a sound now.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Sound {
    pub id: String,
    pub name: String,
    pub path: String,
    pub percent: f32,
    pub muted: bool,
}

/// Which panel, and what it needs besides the readings of the bar.
#[derive(Default)]
pub(crate) struct Gauge {
    pub id: String,
    /// Months away from this one.
    pub month: i32,
    /// None until they are read.
    pub sounds: Option<Vec<Sound>>,
    pub clips: Clips,
    pub links: Links,
    pub sky: Sky,
    pub chores: Chores,
    pub scribbles: Scribbles,
    pub minds: Minds,
    pub mail: super::mail::Mail,
    pub talks: super::chats::Talks,
    pub meets: super::meets::Meets,
    pub form: Form,
    pub warmth: super::warmth::Warmth,
    /// What is written in its field.
    pub written: String,
}

/// The last couple of minutes of what the PC was doing.
#[derive(Default)]
pub(crate) struct Trace(Vec<[f32; 3]>);

impl Trace {
    pub(crate) fn add(&mut self, load: &Load) {
        let net = load.down() + load.up();
        self.0.push([load.of("cpu"), load.of("ram"), net]);
        let old = self.0.len().saturating_sub(KEPT);
        self.0.drain(..old);
    }
    /// From 0 to 1. Loads are out of a hundred; the network, of its own top.
    fn of(&self, which: usize) -> Vec<f32> {
        let all: Vec<f32> = self.0.iter().map(|one| one[which]).collect();
        let top = if which < 2 {
            100.0
        } else {
            all.iter().copied().fold(1.0, f32::max) * 1.25
        };
        all.into_iter().map(|one| (one / top).min(1.0)).collect()
    }
}

/// The widgets whose panel is here.
pub(crate) fn has(widget: &str) -> bool {
    matches!(
        widget,
        "media"
            | "volume"
            | "clipboard"
            | "battery"
            | "devices"
            | "system"
            | "clock"
            | "calendar"
            | "wifi"
            | "bluetooth"
            | "winsettings"
            | "lighting"
            | "weather"
            | "updates"
            | "focus"
            | "notes"
            | "ai"
            | "collector"
            | "mail"
            | "messages"
            | "meetings"
            | ASSISTANT
    )
}

pub(crate) struct On<'a> {
    pub words: &'a Words,
    pub now: Now,
    pub seen: &'a Readings,
    pub cover: Option<Picture>,
    /// How far the song is.
    pub part: Option<f32>,
    /// The app that plays can be opened: its name, if it is on the dock.
    pub player: Option<String>,
    pub trace: &'a Trace,
    pub coming: &'a [Coming],
    /// None: it is only a calendar.
    pub day: Option<&'a super::day::Day>,
    /// What the Collector saves.
    pub jobs: &'a [Job],
    /// 0 is Sunday.
    pub week_start: u8,
    pub accent: Rgb,
    pub tallest: f32,
    /// How far a word goes in a button.
    pub measure: &'a dyn Fn(&str) -> f32,
    pub fresh: &'a Fresh,
    /// Updates that were sent away, and the programs on the dock.
    pub ignored: &'a [String],
    pub on_dock: std::collections::HashSet<&'a str>,
    /// OpenCode may be asked about a mail.
    pub reads: bool,
}

pub(crate) const fn said(size: f32, bold: bool, quiet: bool, middle: bool) -> Look {
    Look::Words {
        size,
        bold,
        quiet,
        middle,
    }
}

fn battery_tone(level: f32, charging: bool) -> Rgb {
    match level {
        _ if charging => [0x30, 0xa4, 0x6c],
        level if level <= 20.0 => [0xe5, 0x48, 0x4d],
        level if level <= 50.0 => [0xf5, 0xa5, 0x24],
        _ => [0x30, 0xa4, 0x6c],
    }
}
/// The other way round: the more is taken, the warmer.
pub(crate) fn load_tone(percent: f32) -> Rgb {
    match percent {
        percent if percent >= 80.0 => [0xe5, 0x48, 0x4d],
        percent if percent >= 50.0 => [0xf5, 0xa5, 0x24],
        _ => [0x30, 0xa4, 0x6c],
    }
}

fn minutes(ms: f32) -> String {
    let seconds = (ms / 1000.0) as u64;
    if seconds >= 3600 {
        let (h, m) = (seconds / 3600, seconds / 60 % 60);
        return format!("{h}:{m:02}:{:02}", seconds % 60);
    }
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// How a rate reads.
fn rate(kbps: f32) -> String {
    if kbps >= 1024.0 {
        format!("{:.1} MB/s", kbps / 1024.0)
    } else {
        format!("{kbps:.0} KB/s")
    }
}

/// One card: a glyph, a name with a line under it, and a value.
struct Row<'a> {
    glyph: &'static str,
    name: &'a str,
    sub: String,
    value: String,
    meter: Option<(f32, Rgb)>,
    trace: Option<(Vec<f32>, Rgb)>,
    /// Something to do with it.
    act: Option<(&'static str, &'a str, Act)>,
    /// All of it opens more of it, under it: what that is, and whether it is
    /// open.
    more: Option<(&'a str, Act, bool)>,
}

fn card(cells: &mut Vec<Cell>, y: f32, row: Row) -> f32 {
    let tall = 44.0
        + if row.meter.is_some() { 12.0 } else { 0.0 }
        + if row.trace.is_some() { 42.0 } else { 0.0 };
    let mut end = WIDE - PAD - 12.0;
    let mut plate = Cell::new([PAD, y, INNER, tall], Look::Plate, "");
    if let Some((says, act, open)) = row.more {
        plate.name = row.name.into();
        cells.push(plate.says(says).does(act));
        end -= 14.0;
        let glyph = if open { "chevron-up" } else { "chevron-down" };
        let at = [end, y + 15.0, 14.0, 14.0];
        cells.push(Cell::new(at, Look::Mark(glyph, Kind::Quiet), ""));
        end -= 6.0;
    } else {
        cells.push(plate);
    }
    let glyph = [PAD + 12.0, y + 14.0, 16.0, 16.0];
    cells.push(Cell::new(glyph, Look::Mark(row.glyph, Kind::Plain), ""));
    if let Some((glyph, says, act)) = row.act {
        end -= 26.0;
        let at = [end, y + 9.0, 26.0, 26.0];
        cells.push(Cell::new(at, Look::Icon(glyph), says).does(act));
        end -= 6.0;
    }
    let value = row.value.chars().count() as f32 * 7.4 + 8.0;
    let from = PAD + 38.0;
    let room = end - from - value - 6.0;
    let look = said(13.0, true, false, false);
    if row.sub.is_empty() {
        cells.push(Cell::new([from, y, room, 44.0], look, row.name));
    } else {
        cells.push(Cell::new([from, y + 5.0, room, 18.0], look, row.name));
        let sub = said(11.5, false, true, false);
        cells.push(Cell::new([from, y + 22.0, room, 16.0], sub, row.sub));
    }
    let place = [end - value, y, value, 44.0];
    cells.push(Cell::new(place, Look::Side, row.value));
    if let Some((percent, tone)) = row.meter {
        let at = [PAD + 12.0, y + 42.0, INNER - 24.0, 6.0];
        cells.push(Cell::new(at, Look::Bar(percent / 100.0, Some(tone)), ""));
    }
    if let Some((points, tone)) = row.trace {
        let at = [PAD + 1.0, y + 44.0, INNER - 2.0, 41.0];
        cells.push(Cell::new(at, Look::Trace(points, tone), ""));
    }
    y + tall + 8.0
}

impl Gauge {
    pub(crate) fn sheet(&self, pin: &PinnedApp, on: &On) -> Sheet {
        let words = on.words;
        let widget = widget_of(pin);
        let title = match widget {
            "clock" if on.day.is_some() => words.get("day.title"),
            widget => words.widget(widget),
        };
        let mut cells = Vec::new();
        let chip = [PAD, 12.0, 28.0, 28.0];
        let glyph = super::cards::glyph_of(widget);
        cells.push(Cell::new(chip, Look::Chip(glyph), "").stays());
        let mut tools = vec![("x", words.get("stack.close"), Act::Close)];
        if self.id != AUDIO && self.id != COLLECTOR {
            let page = Act::Settings(Some(format!("widget:{}", self.id)));
            tools.push(("settings", words.get("m.settings"), page));
        }
        match widget {
            "media" if on.player.is_some() => {
                tools.push(("external", words.get("aw.openApp"), Act::Player));
            }
            "clipboard" => {
                let says = if self.clips.clearing {
                    "clip.clearConfirm"
                } else {
                    "clip.clear"
                };
                tools.push(("trash", words.get(says), Act::Clip(Clip::Clear)));
            }
            "weather" if Style::of(pin).has_place() => {
                tools.push((
                    "search",
                    words.get("widgetFlow.changeCity"),
                    Act::Sky(Air::Change),
                ));
            }
            "ai" => tools.push((
                "refresh",
                words.get("plugins.refresh"),
                Act::Mind(Mind::Look),
            )),
            "notes" => tools.push(("plus", words.get("notes.new"), Act::Scribble(Scribble::New))),
            "updates" if on.fresh.queue.is_empty() => {
                tools.push(("refresh", words.get("apps.refresh"), Act::New(New::Look)));
            }
            "mail" => tools.push((
                "refresh",
                words.get("mail.again"),
                Act::Post(super::mail::Post::Look),
            )),
            "devices" => {
                let page = Act::Launch("ms-settings:bluetooth".into(), Vec::new());
                tools.push(("bluetooth", words.get("dev.bluetoothSettings"), page));
            }
            _ => {}
        }
        let mut end = WIDE - 8.0;
        for (glyph, says, act) in tools {
            end -= 34.0;
            let at = [end, 10.0, 32.0, 32.0];
            let sure = act == Act::Clip(Clip::Clear) && self.clips.clearing;
            let tool = Cell::new(at, Look::Icon(glyph), says).does(act).stays();
            cells.push(if sure { tool.chosen(true) } else { tool });
        }
        let name = [PAD + 38.0, 12.0, end - PAD - 42.0, 28.0];
        cells.push(Cell::new(name, said(14.0, true, false, false), title).stays());
        cells.push(Cell::new([0.0, 52.0, WIDE, 1.0], Look::Line, "").stays());
        let mut top = 62.0;
        let (mut field, mut hint) = (None, String::new());
        if widget == "clipboard" && self.clips.editing.is_none() {
            let (key, says, most) = match self.clips.naming {
                Some(_) => ("clip.nameIt", &self.written, 60),
                None => ("clip.search", &self.clips.query, 200),
            };
            hint = words.get(key).into();
            let at = [PAD, top, INNER, 32.0];
            cells.push(Cell::new(at, Look::Field, &*hint).stays());
            field = Some(Field::new(says, most));
            top += 42.0;
            if self.clips.naming.is_none() {
                top = self.clips.over(&mut cells, [PAD, top, INNER], words);
            }
        }
        let end = match widget {
            "media" => song(&mut cells, top, on),
            "volume" => self.volume(&mut cells, top, on),
            "clipboard" if self.clips.editing.is_some() => {
                Clips::editor(&mut cells, [PAD, top, INNER], self.form.tall, words)
            }
            "clipboard" => {
                let place = [PAD, top, INNER];
                self.clips.cells(&mut cells, place, (words, &on.now))
            }
            "battery" => battery(&mut cells, top, on),
            "devices" => {
                let end = devices(&mut cells, top, pin, on, (&self.id, &self.links));
                if Style::of(pin).text("device").is_empty() {
                    self.links.headphones(&mut cells, end, words)
                } else {
                    end
                }
            }
            "system" => {
                let end = system(&mut cells, top, pin, on);
                self.warmth.cells(&mut cells, end, words)
            }
            "wifi" => self.links.wifi(&mut cells, top, on.seen, words),
            "bluetooth" => self.links.bluetooth(&mut cells, top, on.seen, words),
            "winsettings" => pages(&mut cells, top, words),
            "lighting" => self.links.lights(&mut cells, top, words),
            "weather" => self.sky.cells(&mut cells, top, &Style::of(pin), words),
            "updates" => on
                .fresh
                .cells(&mut cells, top, on.ignored, &on.on_dock, words),
            "collector" => self.form.cells(&mut cells, top, on.jobs, on.measure, words),
            "meetings" => self.meets.cells(&mut cells, top, (words, &on.now)),
            "messages" => {
                let (chats, told) = (on.seen.chats.as_ref(), (words, &on.now));
                self.talks.cells(&mut cells, top, chats, on.reads, told)
            }
            "mail" => {
                let (mail, told) = (on.seen.mail.as_ref(), (words, &on.now));
                self.mail.cells(&mut cells, top, mail, on.reads, told)
            }
            "ai" => {
                let seen = (on.seen, &on.now);
                self.minds.cells(&mut cells, top, seen, on.measure, words)
            }
            "notes" => {
                let seen = (&Style::of(pin), self.written.as_str());
                self.scribbles
                    .cells(&mut cells, top, seen, on.measure, words)
            }
            "focus" => {
                let seen = (&Style::of(pin), self.written.as_str());
                let when = (&on.now, on.week_start);
                self.chores.cells(&mut cells, top, seen, when, words)
            }
            _ => self.clock(&mut cells, top, widget == "clock", pin, on),
        };
        // One that is written in has its field among the rest.
        if let Some(cell) = cells.iter().find(|cell| cell.writes()) {
            if field.is_none() {
                hint = cell.name.clone();
                field = Some(if cell.look == Look::Paper {
                    Field::new(&self.written, crate::clipboard::CLIP_EDIT_MAX).lined()
                } else {
                    Field::new(&self.written, 200)
                });
            }
        }
        let long = end - top;
        let tall = (end + 6.0).min(on.tallest);
        Sheet {
            title: title.into(),
            size: [WIDE, tall.ceil()],
            cells,
            view: [top - 4.0, tall.ceil() - top],
            long,
            field,
            hint,
            comes: super::sheet::Comes::Unfolds,
            // The months are one after another.
            place: super::walks::Place::new(format!("gauge {}", pin.id), self.month),
            ..Default::default()
        }
    }

    fn volume(&self, cells: &mut Vec<Cell>, mut y: f32, on: &On) -> f32 {
        let words = on.words;
        let quiet = said(12.5, false, true, true);
        match on.seen.volume {
            Some((percent, muted)) => {
                let master = Sound {
                    name: words.get("w.volume").into(),
                    percent,
                    muted,
                    ..Default::default()
                };
                let look = Look::Mark("volume", Kind::Plain);
                cells.push(Cell::new([PAD + 3.0, y + 12.0, 18.0, 18.0], look, ""));
                slider(cells, y, None, &master, words);
                y += 50.0;
            }
            None => y += 4.0,
        }
        cells.push(Cell::new([PAD, y, INNER, 1.0], Look::Line, ""));
        y += 8.0;
        let label = [PAD, y, INNER, 24.0];
        cells.push(Cell::new(
            label,
            Look::Label,
            words.get("plugins.audioApps"),
        ));
        y += 28.0;
        let Some(sounds) = &self.sounds else {
            let says = words.get("overhaul.loading");
            cells.push(Cell::new([PAD, y, INNER, 36.0], quiet, says));
            return y + 40.0;
        };
        if sounds.is_empty() {
            let says = words.get("plugins.noSessions");
            cells.push(Cell::new([PAD, y, INNER, 36.0], quiet, says));
            return y + 40.0;
        }
        for (at, sound) in sounds.iter().enumerate() {
            // An app can have several: numbered, two with one name are no riddle.
            let same = |other: &&Sound| other.name == sound.name;
            let mut sound = sound.clone();
            if sounds.iter().filter(same).count() > 1 {
                let nth = sounds[..=at].iter().filter(|one| one.name == sound.name);
                sound.name = format!("{} {}", sound.name, nth.count());
            }
            let icon = [PAD, y + 9.0, 24.0, 24.0];
            if sound.path.is_empty() {
                let look = Look::Mark("volume", Kind::Plain);
                cells.push(Cell::new([PAD + 3.0, y + 12.0, 18.0, 18.0], look, ""));
            } else {
                let stand = stand(&sound.name, &sound.path, "app");
                let look = Look::Face(Picture::Of(sound.path.clone()), stand);
                cells.push(Cell::new(icon, look, ""));
            }
            slider(cells, y, Some(at), &sound, words);
            y += 48.0;
        }
        y
    }

    fn clock(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        time: bool,
        pin: &PinnedApp,
        on: &On,
    ) -> f32 {
        let (words, now) = (on.words, &on.now);
        let style = Style::of(pin);
        if time {
            let cycle = style.text("hourCycle");
            let text = words.time(now, cycle, style.on("showSeconds"));
            cells.push(Cell::new(
                [PAD, y + 4.0, INNER, 42.0],
                said(32.0, true, false, true),
                text,
            ));
            let date = words.date(now);
            cells.push(Cell::new(
                [PAD, y + 46.0, INNER, 22.0],
                said(14.0, false, true, true),
                date,
            ));
            y += 80.0;
            cells.push(Cell::new([PAD, y, INNER, 1.0], Look::Line, ""));
            y += 10.0;
        }
        if let Some(day) = on.day.filter(|_| time) {
            let place = [PAD, y, INNER];
            y = day.cells(cells, place, &self.written, (now, words));
            y += 6.0;
            cells.push(Cell::new([PAD, y, INNER, 1.0], Look::Line, ""));
            y += 10.0;
        }
        let today = days_of(now.year.into(), now.month.into(), now.day.into());
        // What the calendar by itself says of the days that come.
        let coming = if time && on.day.is_some() {
            &[]
        } else {
            on.coming
        };
        for coming in coming.iter().take(3) {
            let day = match coming.day - today {
                0 => words.get("focus.today").to_string(),
                _ => {
                    let (_, _, day) = civil(coming.day);
                    format!(
                        "{} {day}",
                        words.weekday_name((coming.day + 4).rem_euclid(7) as u8)
                    )
                }
            };
            let when = format!("{day} {}", coming.at);
            cells.push(Cell::new(
                [PAD, y, 92.0, 24.0],
                said(12.0, false, true, false),
                when,
            ));
            let text = [PAD + 96.0, y, INNER - 96.0, 24.0];
            cells.push(Cell::new(
                text,
                said(12.5, false, false, false),
                &*coming.text,
            ));
            y += 26.0;
        }
        if !coming.is_empty() {
            y += 6.0;
        }

        // The month, with this day in it.
        let months = i64::from(now.year) * 12 + i64::from(now.month) - 1 + i64::from(self.month);
        let (year, month) = (months.div_euclid(12), months.rem_euclid(12) as usize + 1);
        let title = format!("{} {year}", words.month_name(month));
        let place = [PAD + 4.0, y, INNER - 150.0, 30.0];
        cells.push(Cell::new(place, said(14.0, true, false, false), title));
        let mut end = WIDE - PAD;
        for (glyph, says, act) in [
            ("chevron-right", "premium.nextMonth", Act::Month(1)),
            ("chevron-left", "premium.previousMonth", Act::Month(-1)),
        ] {
            end -= 30.0;
            let at = [end, y, 30.0, 30.0];
            cells.push(Cell::new(at, Look::Icon(glyph), words.get(says)).does(act));
        }
        if self.month != 0 {
            let at = [end - 64.0, y + 2.0, 60.0, 26.0];
            let look = Look::Button {
                glyph: "",
                kind: Kind::Plain,
            };
            let back = Cell::new(at, look, words.get("focus.today"));
            cells.push(back.does(Act::Month(0)));
        }
        y += 36.0;
        let starts = match pin
            .style
            .as_ref()
            .and_then(|style| style["weekStart"].as_u64())
        {
            Some(day @ (0 | 1)) => day as u8,
            _ => on.week_start,
        };
        let side = INNER / 7.0;
        for at in 0..7_u8 {
            let name = words.weekday_name((starts + at) % 7);
            let letter: String = name.chars().take(1).collect::<String>().to_uppercase();
            let place = [PAD + f32::from(at) * side, y, side, 24.0];
            cells.push(Cell::new(place, said(11.0, true, true, true), letter));
        }
        y += 26.0;
        let first = days_of(year, month as i64, 1);
        let next = days_of(
            if month == 12 { year + 1 } else { year },
            if month == 12 { 1 } else { month as i64 + 1 },
            1,
        );
        // The first of 1970 was a Thursday.
        let weekday = |day: i64| (day + 4).rem_euclid(7) as u8;
        let before = (weekday(first) + 7 - starts) % 7;
        for day in first..next {
            let at = (day - first) as usize + usize::from(before);
            let place = [
                PAD + (at % 7) as f32 * side,
                y + (at / 7) as f32 * 33.0,
                side,
                32.0,
            ];
            let there = on.day.is_some() && on.seen.agenda.iter().any(|one| one.day == day);
            let rings =
                day >= today && (there || on.coming.iter().any(|one| one.on(day, weekday(day))));
            let look = Look::Day {
                today: day == today,
                rings,
            };
            cells.push(Cell::new(place, look, (day - first + 1).to_string()));
        }
        let weeks = ((next - first) as usize + usize::from(before)).div_ceil(7);
        y + weeks as f32 * 33.0 + 2.0
    }
}

fn slider(cells: &mut Vec<Cell>, y: f32, at: Option<usize>, sound: &Sound, words: &Words) {
    let from = PAD + 36.0;
    let wide = INNER - 36.0 - 36.0;
    let name = [from, y, wide - 44.0, 20.0];
    cells.push(Cell::new(
        name,
        said(12.5, false, false, false),
        &*sound.name,
    ));
    let value = format!("{:.0}%", sound.percent);
    cells.push(Cell::new(
        [from + wide - 44.0, y, 44.0, 20.0],
        Look::Side,
        value,
    ));
    let slide = Look::Slide(sound.percent / 100.0, sound.muted);
    let slide = Cell::new([from, y + 20.0, wide, 20.0], slide, &*sound.name);
    cells.push(slide.does(Act::Volume(at)));
    let glyph = if sound.muted { "volume-x" } else { "volume" };
    let says = format!("{}: {}", words.get("w.muted"), sound.name);
    let mute = [WIDE - PAD - 30.0, y + 8.0, 30.0, 30.0];
    let mute = Cell::new(mute, Look::Icon(glyph), says).does(Act::Mute(at));
    cells.push(mute.chosen(sound.muted));
}

fn song(cells: &mut Vec<Cell>, y: f32, on: &On) -> f32 {
    let words = on.words;
    let media: Option<&Media> = on.seen.media.as_ref();
    let cover = [PAD, y + 2.0, 84.0, 84.0];
    cells.push(Cell::new(cover, Look::Cover(on.cover.clone()), ""));
    let from = PAD + 98.0;
    let room = INNER - 98.0;
    let mut text = |top: f32, tall: f32, look: Look, text: &str| {
        cells.push(Cell::new([from, y + top, room, tall], look, text));
    };
    match media {
        Some(media) => {
            text(6.0, 40.0, said(14.0, true, false, false), &media.title);
            text(46.0, 18.0, said(12.5, false, true, false), &media.artist);
            let player = on.player.as_deref().unwrap_or("");
            text(64.0, 18.0, said(11.5, false, true, false), player);
        }
        None => text(
            0.0,
            88.0,
            said(13.0, false, true, false),
            words.get("w.mediaIdle"),
        ),
    }
    let mut y = y + 98.0;
    let whole = media
        .and_then(|media| media.duration_ms)
        .filter(|ms| *ms > 0);
    if let (Some(media), Some(part), Some(whole)) = (media, on.part, whole) {
        let quiet = said(11.5, false, true, false);
        let at = minutes(part * whole as f32);
        cells.push(Cell::new([PAD, y, 44.0, 18.0], quiet, at));
        let mut bar = Cell::new(
            [PAD + 46.0, y, INNER - 92.0, 18.0],
            Look::Bar(part, Some(on.accent)),
            words.get("media.seek"),
        );
        if media.can_seek {
            bar = bar.does(Act::Seek);
        }
        cells.push(bar);
        let end = [WIDE - PAD - 44.0, y, 44.0, 18.0];
        cells.push(Cell::new(end, Look::Side, minutes(whole as f32)));
        y += 26.0;
    }
    let middle = WIDE / 2.0;
    let playing = media.is_some_and(|media| media.playing);
    let play = if playing { "media:pause" } else { "media:play" };
    let keys = [
        ("media:prev", "w.prev", "prev", middle - 78.0, 40.0),
        (play, "w.playPause", "toggle", middle - 24.0, 48.0),
        ("media:next", "w.next", "next", middle + 38.0, 40.0),
    ];
    for (glyph, says, what, x, side) in keys {
        let at = [x, y + (48.0 - side) / 2.0, side, side];
        let look = if what == "toggle" {
            Look::Play(glyph)
        } else {
            Look::Round(glyph, false)
        };
        cells.push(Cell::new(at, look, words.get(says)).does(Act::Song(what)));
    }
    y + 60.0
}

fn battery(cells: &mut Vec<Cell>, y: f32, on: &On) -> f32 {
    let words = on.words;
    let Some((level, charging)) = on.seen.battery.flatten() else {
        let look = said(12.5, false, true, true);
        let says = words.get("plugins.noData");
        cells.push(Cell::new([PAD, y, INNER, 40.0], look, says));
        return y + 44.0;
    };
    let name = if charging {
        "dev.charging"
    } else {
        "panelFlow.onBattery"
    };
    let row = Row {
        glyph: if charging { "zap" } else { "battery" },
        name: words.get(name),
        sub: String::new(),
        value: format!("{level:.0}%"),
        meter: Some((level, battery_tone(level, charging))),
        trace: None,
        act: None,
        more: None,
    };
    card(cells, y, row)
}

/// `heard`: headphones that have a button of their own to connect them.
fn devices(
    cells: &mut Vec<Cell>,
    mut y: f32,
    pin: &PinnedApp,
    on: &On,
    (id, links): (&str, &Links),
) -> f32 {
    let words = on.words;
    let heard = links.audio.as_deref().unwrap_or(&[]);
    let style = Style::of(pin);
    let own = style.text("device");
    let all: &[Device] = on.seen.devices.as_deref().unwrap_or(&[]);
    let mine: Vec<&Device> = match own {
        "" => all.iter().collect(),
        own => own_device(all, own, style.text("deviceKind"))
            .into_iter()
            .collect(),
    };
    let (away, here): (Vec<&Device>, Vec<&Device>) =
        mine.into_iter().partition(|device| device.away);
    if here.is_empty() && (own.is_empty() || away.is_empty()) {
        let look = said(12.5, false, true, true);
        let says = words.get("w.devicesNone");
        cells.push(Cell::new([PAD, y, INNER, 52.0], look, says));
        y += 56.0;
    }
    // With its own row to connect it, it is not told of twice.
    let quiet =
        |device: &&&Device| !own.is_empty() || !heard.iter().any(|one| one.name == device.name);
    let away: Vec<&Device> = away.iter().filter(quiet).copied().take(6).collect();
    let first = here.len();
    for (at, device) in here.into_iter().chain(away).enumerate() {
        if at == first && own.is_empty() {
            y = label(cells, y + 2.0, words.get("dev.notHere"));
        }
        // Earbuds say each one apart.
        let sides = ["dev.left", "dev.right", "dev.case"];
        let parts: Vec<String> = sides
            .iter()
            .zip(&device.parts)
            .filter_map(|(side, level)| Some(format!("{} {:.0}", words.get(side), (*level)?)))
            .collect();
        let told = !device.away && !device.mute;
        let sub = if !told {
            super::cards::told_of(device, words)
        } else if !parts.is_empty() {
            parts.join(" · ")
        } else if device.charging {
            words.get("dev.charging").into()
        } else if device.level <= 20.0 {
            words.get("dev.low").into()
        } else {
            match device.source.as_str() {
                "bluetooth" | "airpods" => "Bluetooth",
                "headsetcontrol" => "HeadsetControl",
                "logitech" | "hidpp" => "Logitech HID++",
                "openlogi" => "OpenLogi",
                "xinput" => "Xbox",
                other => other,
            }
            .into()
        };
        let fine = super::fines::of(links.fine.as_deref(), &device.name).filter(|_| !device.away);
        let facts = fine.map(|fine| super::fines::facts(fine, words));
        let sub = match facts.filter(|facts| !facts.is_empty()) {
            Some(facts) if device.charging => format!("{sub} · {facts}"),
            Some(facts) => facts,
            None => sub,
        };
        let opens = fine.filter(|fine| super::fines::opens(fine));
        let open = links.more.as_deref() == Some(&*device.name);
        let adds = Act::OwnCard(id.into(), device.name.clone(), device.kind.clone());
        let row = Row {
            glyph: device.glyph(),
            name: &device.name,
            sub,
            value: match told {
                true => format!("{:.0}%", device.level),
                false => String::new(),
            },
            meter: told.then(|| (device.level, battery_tone(device.level, device.charging))),
            trace: None,
            act: own
                .is_empty()
                .then(|| ("plus", words.get("dev.ownCard"), adds)),
            more: opens.map(|_| {
                let act = Act::Link(super::links::Link::More(device.name.clone()));
                (words.get("fine.more"), act, open)
            }),
        };
        y = card(cells, y, row);
        let Some(fine) = opens else { continue };
        if open {
            y = super::fines::cells(cells, y - 4.0, fine, words);
        }
    }
    // One with a USB receiver is read by a complement, which has its page.
    if own.is_empty() && !all.iter().any(|device| device.kind == "headset") {
        let look = Look::Button {
            glyph: "headphones",
            kind: Kind::Quiet,
        };
        let says = words.get("dev.missingHeadset");
        let page = Act::Settings(Some("plugins".into()));
        cells.push(Cell::new([PAD, y, INNER, 34.0], look, says).does(page));
        y += 40.0;
    }
    y
}

fn system(cells: &mut Vec<Cell>, mut y: f32, pin: &PinnedApp, on: &On) -> f32 {
    let words = on.words;
    let Some(load) = &on.seen.load else {
        let look = said(12.5, false, true, true);
        let says = words.get("plugins.noData");
        cells.push(Cell::new([PAD, y, INNER, 40.0], look, says));
        return y + 44.0;
    };
    let chosen = pin
        .style
        .as_ref()
        .and_then(|style| style["metrics"].as_array());
    let wanted = |one: &str| match chosen {
        Some(all) => all.iter().any(|metric| metric == one),
        None => matches!(one, "cpu" | "ram"),
    };
    for (metric, glyph, name) in [
        ("cpu", "cpu", "CPU"),
        ("ram", "memory", "RAM"),
        ("disk", "disk", words.get("w.disk")),
        ("net", "download", words.get("w.net")),
    ] {
        if !wanted(metric) {
            continue;
        }
        let net = metric == "net";
        let percent = load.of(metric);
        let tone = if net { on.accent } else { load_tone(percent) };
        let trace = match metric {
            "cpu" => Some(0),
            "ram" => Some(1),
            "net" => Some(2),
            _ => None,
        };
        let row = Row {
            glyph,
            name,
            sub: String::new(),
            value: if net {
                format!("↓ {} · ↑ {}", rate(load.down()), rate(load.up()))
            } else {
                format!("{percent:.0}%")
            },
            meter: trace.is_none().then_some((percent, tone)),
            trace: trace.map(|which| (on.trace.of(which), tone)),
            act: None,
            more: None,
        };
        y = card(cells, y, row);
    }
    y
}

#[cfg(test)]
mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;
    use serde_json::json;

    fn pin(widget: &str) -> PinnedApp {
        let pin = json!({ "id": "w", "name": "", "path": "", "kind": "widget", "widget": widget });
        serde_json::from_value(pin).unwrap()
    }
    fn sheet(gauge: &Gauge, pin: &PinnedApp, seen: &Readings) -> Sheet {
        let coming = [Coming {
            day: 20_811,
            at: "09:30".into(),
            text: "Call Ana".into(),
            days: vec![4],
        }];
        let mut trace = Trace::default();
        trace.add(&seen.load.clone().unwrap_or_default());
        let now = Now {
            year: 2026,
            month: 12,
            day: 24,
            ..NOW
        };
        let on = On {
            jobs: &[],
            measure: &|text| text.chars().count() as f32 * 7.0,
            words: words("en"),
            now,
            seen,
            cover: None,
            part: Some(0.25),
            player: None,
            trace: &trace,
            coming: &coming,
            day: Some(&super::super::day::Day::default()),
            week_start: 1,
            accent: [0, 120, 212],
            tallest: 640.0,
            fresh: &Fresh::default(),
            ignored: &[],
            on_dock: Default::default(),
            reads: true,
        };
        gauge.sheet(pin, &on)
    }
    fn fits(sheet: &Sheet) {
        for cell in &sheet.cells {
            let [x, y, w, _] = cell.at;
            assert!(x >= 0.0 && y >= 0.0 && x + w <= WIDE + 0.1, "{cell:?}");
        }
    }

    #[test]
    fn a_month_has_its_days_in_their_places() {
        let mut gauge = Gauge {
            id: "w".into(),
            ..Default::default()
        };
        let days = |sheet: &Sheet| -> Vec<(String, f32, bool, bool)> {
            let all = sheet.cells.iter().filter_map(|cell| match cell.look {
                Look::Day { today, rings } => Some((cell.name.clone(), cell.at[0], today, rings)),
                _ => None,
            });
            all.collect()
        };
        let december = sheet(&gauge, &pin("clock"), &Readings::default());
        fits(&december);
        let all = days(&december);
        assert_eq!(all.len(), 31);
        // The first of December 2026 is a Tuesday: second column from Monday.
        assert!((all[0].1 - (PAD + INNER / 7.0)).abs() < 0.1);
        let today: Vec<_> = all.iter().filter(|day| day.2).collect();
        assert_eq!(today.len(), 1);
        assert_eq!(today[0].0, "24");
        let rings: Vec<_> = all.iter().filter(|day| day.3).map(|day| &day.0).collect();
        assert_eq!(rings, ["24", "31"], "each Thursday from today on");
        gauge.month = 2;
        let february = sheet(&gauge, &pin("calendar"), &Readings::default());
        assert_eq!(days(&february).len(), 28);
        assert!(february
            .cells
            .iter()
            .any(|cell| cell.name == "February 2027"));
        assert!(february
            .cells
            .iter()
            .any(|cell| cell.act == Some(Act::Month(0))));
    }

    #[test]
    fn each_app_that_sounds_has_its_own_slider() {
        let sound = |name: &str| Sound {
            id: name.into(),
            name: name.into(),
            path: "C:/a.exe".into(),
            percent: 40.0,
            muted: false,
        };
        let gauge = Gauge {
            id: AUDIO.into(),
            sounds: Some(vec![sound("Discord"), sound("Discord"), sound("Game")]),
            ..Default::default()
        };
        let seen = Readings {
            volume: Some((70.0, false)),
            ..Default::default()
        };
        let sheet = sheet(&gauge, &pin("volume"), &seen);
        fits(&sheet);
        let slides = sheet
            .cells
            .iter()
            .filter(|cell| matches!(cell.look, Look::Slide(..)));
        let names: Vec<_> = slides.map(|cell| cell.name.as_str()).collect();
        assert_eq!(names, ["Volume", "Discord 1", "Discord 2", "Game"]);
        assert!(!sheet
            .cells
            .iter()
            .any(|cell| matches!(cell.act, Some(Act::Settings(_)))));
    }

    #[test]
    fn songs_devices_and_loads_say_what_they_are() {
        let seen = Readings {
            media: serde_json::from_value(json!({ "title": "Song", "artist": "Band", "playing": true, "duration_ms": 200_000, "can_seek": true })).ok(),
            devices: serde_json::from_value(json!([{ "name": "Buds", "level": 18, "kind": "headset", "parts": [70, 60, null] }, { "name": "Mouse", "level": 90, "kind": "mouse", "source": "bluetooth" }])).ok(),
            load: serde_json::from_value(json!({ "cpu": 12, "mem": 85 })).ok(),
            ..Default::default()
        };
        let gauge = Gauge {
            id: "w".into(),
            ..Default::default()
        };
        let says = |widget: &str| {
            let sheet = sheet(&gauge, &pin(widget), &seen);
            fits(&sheet);
            let all: Vec<_> = sheet.cells.iter().map(|cell| cell.name.clone()).collect();
            all.join("|")
        };
        assert!(says("media").contains("Song|Band"));
        assert!(says("media").contains("0:50") && says("media").contains("3:20"));
        let devices = says("devices");
        assert!(
            devices.contains("L 70 · R 60") && devices.contains("Bluetooth"),
            "{devices}"
        );
        assert!(says("system").contains("CPU|12%") && !says("system").contains("Disk"));
        assert!(says("battery").contains("Battery"));
    }

    /// What a widget keeps may be anything: its panel opens all the same.
    #[test]
    fn no_panel_falls_over_what_a_widget_keeps() {
        use super::super::prefs::tests::Dice;
        const KEYS: [&str; 18] = [
            "color",
            "cities",
            "city",
            "latitude",
            "longitude",
            "tasks",
            "notes",
            "note",
            "minutes",
            "endsAt",
            "remaining",
            "shows",
            "device",
            "zones",
            "activeNote",
            "metrics",
            "format",
            "startedAt",
        ];
        let kinds = [
            "media",
            "volume",
            "clipboard",
            "battery",
            "devices",
            "system",
            "clock",
            "calendar",
            "wifi",
            "bluetooth",
            "winsettings",
            "lighting",
            "weather",
            "updates",
            "focus",
            "notes",
            "ai",
            "collector",
        ];
        for seed in 0..1500 {
            let mut dice = Dice(seed * 104_729 + 3);
            let mut style = json!({});
            for _ in 0..dice.roll(8) {
                style[KEYS[dice.roll(KEYS.len())]] = dice.value(3);
            }
            let widget = kinds[seed as usize % kinds.len()];
            assert!(has(widget));
            let coding = json!({ "key": true, "last": -9, "days": [{ "tokens": u64::MAX / 9, "cost": 1 }, {}], "windows": [{ "label": dice.text(), "percent": 1e9, "resets_at": -5 }] });
            let seen = Readings {
                coding: serde_json::from_value(coding).unwrap(),
                ..Default::default()
            };
            let mut gauge = Gauge {
                id: "w".into(),
                written: dice.text(),
                month: [0, -5000, 90_000][dice.roll(3)],
                ..Default::default()
            };
            gauge.scribbles.sure = true;
            gauge.minds.windows = vec![1, 1];
            let all = {
                let mut own = pin(widget);
                own.style = Some(style.clone());
                sheet(&gauge, &own, &seen)
            };
            for cell in &all.cells {
                let sound = cell.at.iter().all(|side| side.is_finite());
                assert!(sound, "{seed} {widget} {style} {:?}", cell.at);
            }
        }
    }
}
