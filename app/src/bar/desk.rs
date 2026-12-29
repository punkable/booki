//! What opens beside the bar and is drawn by Rust: its menus, what it says and
//! what it asks. Here is where each of them goes, what they are given and what
//! happens when something in them is used.
use super::acts::pointer_at;
use super::cards::Style;
use super::comings::Move;
use super::flyout::Flyout;
use super::gauge::{Gauge, Sound, Trace, AUDIO};
use super::hands::Held;
use super::hunt::{FileHit, Hunt, Things};
use super::menu::{self, Around};
use super::motion;
use super::notes::{self, Button, Devices, More, Note, Notes, Place as Where};
use super::panel::{Panel, Used};
use super::peek::Card;
use super::pill::Shape;
use super::pins::{self, Place};
use super::screen::{tell, Stage, Tell};
use super::sheet::{beside, Act, Files, Joint, Kind, Menu, Sheet, Side};
use super::tiles::{name_of, picture, stand, Picture};
use super::words::words;
use crate::assistant::help::Part;
use crate::clipboard::ClipEntry;
use crate::config::{self, PinnedApp};
use crate::directory::{DirItem, Summary};
use crate::host::{block_on, spawn};
use crate::partners::Sent;
use crate::{native_text, util, win, FULLSCREEN_BLACKOUT};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Which programs work with Booki is looked at this often.
const PARTNERS: Duration = Duration::from_secs(600);
/// Between a panel and what it opens beside, in units.
const GAP: f32 = 10.0;
/// The menu of an app waits this long for what it opened lately.
const MENU_READS: Duration = Duration::from_millis(110);

/// Where a panel is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Anchor {
    /// Beside the bar, in line with this point of the screen.
    Bar(f32),
    /// At a point of the screen.
    Point([f32; 2]),
    /// Beside what is open, or else the bar.
    Open,
    /// Its corner, just there.
    Corner([f32; 2]),
}

/// Its name, its path, and whether the app itself remembers it.
type Recent = (String, String, bool);

/// How to have back what was just done.
enum Undo {
    Pin(Box<PinnedApp>, Place),
    /// All of them, with whatever was done to them since.
    Pins {
        before: Vec<PinnedApp>,
        after: Vec<PinnedApp>,
    },
    /// What was in the tray of files.
    Tray(Vec<String>),
    /// Settings, by their path, as they were.
    Settings(serde_json::Map<String, serde_json::Value>),
}

/// What took a moment to be known.
pub(crate) enum Known {
    /// What an app opened lately, and how it sounds by itself.
    Recents(String, Vec<Recent>, Option<super::gauge::Sound>),
    Profiles(Vec<crate::profiles::Small>),
    /// Whether Blip is here, and where Hex is.
    Partners(bool, Option<String>),
    Sent(Vec<String>, Result<Sent, String>),
    /// What is in a folder from a place on, for the question of this number.
    Files(u32, usize, Result<Vec<DirItem>, String>),
    /// All of a folder at once, and what it holds.
    Whole(u32, String, Result<(Vec<DirItem>, Summary), String>),
    /// The icons of a folder that is about to be opened.
    Ahead(Vec<Picture>),
    Inside(String, Summary),
    /// What is loose in a folder, or why it is left alone; and what was last
    /// put in order there.
    Loose(
        String,
        Result<crate::sorts::Seen, crate::sorts::No>,
        Option<crate::sorts::Done>,
    ),
    /// Where OpenCode says that these files go: of which folder, for which
    /// question.
    Sorted(String, u32, Vec<String>, Result<serde_json::Value, String>),
    /// The files of a folder are not those that were: what to rename of it, if
    /// it is new, or what went wrong.
    Moved(Option<String>, Option<&'static str>),
    /// What the panel of a widget asked for.
    Heard(super::gauges::Heard),
    /// What Settings asked for.
    Fact(super::prefs_stage::Fact),
    /// What OpenCode understood of what was written in the launcher.
    Minded(String, Result<serde_json::Value, String>),
    /// What it wrote for them, for the question of this number.
    Wrote(u32, Result<serde_json::Value, String>),
    /// And of something that was copied.
    ClipMinded(u64, Result<serde_json::Value, String>),
    /// And of all that there is to do.
    DayMinded(Result<serde_json::Value, String>),
    /// What makes a sound now.
    Sounds(Vec<Sound>),
    /// What was copied.
    Clips(Vec<ClipEntry>),
    /// What the launcher looks through, and the files of a query.
    Things(Things),
    Found(String, Vec<FileHit>),
}

pub(super) struct Desk {
    /// What is talked about with the Assistant, here or in Settings.
    pub chat: super::prefs_talk::Chat,
    pub menu: Option<Panel>,
    which: Option<Menu>,
    anchor: Anchor,
    /// What is said, which takes nobody's keyboard, and what is asked.
    note: Option<Panel>,
    ask: Option<Panel>,
    /// The group or the folder that is open, and its panel.
    pub fly: Option<Panel>,
    pub flyout: Option<Flyout>,
    pub fly_anchor: Anchor,
    /// The notch's card.
    pub card: Option<Panel>,
    /// A folder that is being read opens then, and whether with the keyboard.
    pub fly_waits: Option<(Instant, bool)>,
    /// What the note on the screen was put next to.
    pub note_by: Option<([f32; 4], f32)>,
    /// It is the notch that says it.
    pub in_notch: bool,
    /// How many there were to see when it was shown.
    pub counted: usize,
    /// Files are being moved: how many times, and since when.
    pub moving: (u32, Option<Instant>),
    pub card_open: Option<Card>,
    /// The launcher.
    pub hunt: Option<Hunt>,
    pub hunt_panel: Option<Panel>,
    pub gallery: Option<super::gallery::Gallery>,
    pub gallery_panel: Option<Panel>,
    pub copied_at: Option<Instant>,
    /// The panel of a widget.
    pub gauge: Option<Gauge>,
    pub gauge_panel: Option<Panel>,
    pub gauge_anchor: Anchor,
    pub gauge_shown: Instant,
    /// Settings, while its window is there.
    pub prefs: Option<Box<super::prefs_stage::Open>>,
    /// The menu was asked for there.
    pub by_prefs: bool,
    pub listened: Option<Instant>,
    /// The name of what is under the hand in a panel, and when it is told.
    pub named: Option<(String, [f32; 2])>,
    pub name_at: Option<Instant>,
    pub clip_at: Option<Instant>,
    /// What the Collector saves, its panel open or not.
    pub fetches: super::fetches::Fetches,
    /// The programs with an update, and the ones being updated.
    pub fresh: super::fresh::Fresh,
    /// When the sensors are read again.
    pub warmth_at: Option<Instant>,
    /// Where the bar would go, while it is held.
    pub ghost: Option<Panel>,
    /// When what is written in a note is kept.
    pub note_at: Option<Instant>,
    pub trace: Trace,
    /// The member that is in the hand.
    pub carried: Option<String>,
    /// What the press that is going on closed: it does not open it again.
    pub closed: Option<String>,
    pub notes: Notes,
    undo: Option<Undo>,
    naming: Option<String>,
    pub devices: Devices,
    recents: Option<(String, Vec<Recent>)>,
    app_sound: Option<(String, super::gauge::Sound)>,
    /// The menu of an app, for a moment, while that is read.
    pub(super) menu_waits: Option<(Instant, Menu, Anchor, bool)>,
    pub profiles: Option<Vec<crate::profiles::Small>>,
    pub blip: bool,
    pub hex: Option<String>,
    partners_at: Option<Instant>,
}

/// The panel of all the widgets.
pub(super) use super::pins::HUB;

impl Default for Desk {
    fn default() -> Self {
        Self {
            chat: super::prefs_talk::Chat::default(),
            menu: None,
            which: None,
            anchor: Anchor::Bar(0.0),
            note: None,
            ask: None,
            fly: None,
            flyout: None,
            fly_anchor: Anchor::Bar(0.0),
            card: None,
            fly_waits: None,
            note_by: None,
            in_notch: false,
            counted: 0,
            moving: (0, None),
            card_open: None,
            hunt: None,
            hunt_panel: None,
            gallery: None,
            gallery_panel: None,
            copied_at: None,
            gauge: None,
            gauge_panel: None,
            gauge_anchor: Anchor::Bar(0.0),
            gauge_shown: Instant::now(),
            prefs: None,
            by_prefs: false,
            listened: None,
            named: None,
            name_at: None,
            clip_at: None,
            fetches: super::fetches::Fetches::default(),
            fresh: Default::default(),
            warmth_at: None,
            ghost: None,
            note_at: None,
            trace: super::gauges::trace(),
            carried: None,
            closed: None,
            notes: Notes::default(),
            undo: None,
            naming: None,
            devices: Devices::default(),
            recents: None,
            app_sound: None,
            menu_waits: None,
            profiles: None,
            blip: false,
            hex: None,
            partners_at: None,
        }
    }
}

impl Desk {
    pub(super) fn all(&self) -> impl Iterator<Item = &Panel> {
        [
            &self.fly,
            &self.menu,
            &self.note,
            &self.ask,
            &self.card,
            &self.hunt_panel,
            &self.gallery_panel,
            &self.gauge_panel,
            &self.ghost,
        ]
        .into_iter()
        .flatten()
    }
    /// What says something now.
    pub(super) fn said(&self) -> impl Iterator<Item = &Panel> {
        let both = [&self.note, &self.ask].into_iter().flatten();
        both.filter(|panel| panel.shown)
    }
    fn all_mut(&mut self) -> impl Iterator<Item = &mut Panel> {
        [
            &mut self.fly,
            &mut self.menu,
            &mut self.note,
            &mut self.ask,
            &mut self.card,
            &mut self.hunt_panel,
            &mut self.gallery_panel,
            &mut self.gauge_panel,
            &mut self.ghost,
        ]
        .into_iter()
        .flatten()
    }
    /// Something that is being used, and keeps the bar out.
    pub(super) fn open(&self) -> bool {
        let open = |panel: &Option<Panel>| panel.as_ref().is_some_and(|panel| panel.shown);
        (open(&self.menu) && !self.by_prefs)
            || open(&self.ask)
            || open(&self.fly)
            || open(&self.hunt_panel)
            || open(&self.gallery_panel)
            || open(&self.gauge_panel)
    }
    /// Something is where the names of the tiles would be.
    pub(super) fn busy(&self) -> bool {
        self.open() || self.note.as_ref().is_some_and(|note| note.shown)
    }
    /// The bar was just put over everything: what is open goes over it again,
    /// and a menu over all.
    pub(super) fn raise(&self) {
        let shown = self.all().filter(|panel| panel.shown);
        shown.for_each(Panel::raise);
        if let Some(menu) = self.menu.as_ref().filter(|menu| menu.shown) {
            menu.raise();
        }
    }
    pub(super) fn touch(&mut self) {
        self.all_mut().for_each(Panel::touch);
    }
    pub(super) fn next(&self) -> Option<Instant> {
        let caret = self.all().filter_map(Panel::next).min();
        let copied = self.copied_at.filter(|_| self.hunt.is_some());
        let copied = copied.map(|at| at + Duration::from_millis(710));
        self.notes
            .next()
            .into_iter()
            .chain(caret)
            .chain(copied)
            .chain(self.name_at)
            .chain(self.prefs.as_ref().and_then(|prefs| prefs.next()))
            .chain(self.chat.next())
            .min()
    }
}

/// Start to dictate, or end it: the text goes where the caret is.
pub(super) fn dictate_here() {
    spawn(async {
        if let Err(error) = crate::partners::dictate().await {
            log::warn!("dictate: {error}");
            let opens = Button::new("", text("hex.open"), Act::OpenPartner("hex"));
            let note = Note::failed(text("hex.failed")).with(opens);
            tell(Tell::Note(Box::new(note)));
        }
    });
}

pub(super) fn text(key: &str) -> &'static str {
    words(native_text::current()).get(key)
}

/// Keep a change of what is pinned, from any thread.
pub(super) fn keep(edit: impl FnOnce(&mut Vec<PinnedApp>)) -> bool {
    let mut seen = None;
    let saved = config::update_soon(|cfg| {
        let before = cfg
            .usage_recommendations_enabled
            .then(|| cfg.pinned.clone());
        edit(&mut cfg.pinned);
        seen = before.map(|before| (before, cfg.pinned.clone()));
        Ok(())
    });
    match saved {
        Ok(()) => {
            // Where the person has things says where they want the next ones.
            if let Some((before, after)) = seen {
                crate::assistant::memory::see(before, after);
            }
            crate::bar::look_again();
            tell(Tell::Settings);
            true
        }
        Err(error) => {
            log::warn!("bar: a change was not saved: {error}");
            tell(Tell::Note(Box::new(Note::failed(text("status.saveError")))));
            false
        }
    }
}

impl Stage {
    // ──────────────────────────── Their place ────────────────────────────

    /// Panels follow Windows' text size too.
    pub(super) fn panel_scale(&self) -> f32 {
        self.scale_now * (self.world.text_scale / 100.0).clamp(1.0, 1.6)
    }

    /// The tallest a panel can be, in its units.
    pub(super) fn tallest(&self) -> f32 {
        let [_, top, _, high] = self.area;
        // What it goes beside has its own place, over it or under it.
        let notch = self.notch.place().filter(|_| !self.out);
        let bar = notch.unwrap_or(self.bar);
        let room = match self.vertical() {
            true => high,
            false => (bar[1] - top).max(top + high - bar[1] - bar[3]).min(high),
        };
        (room / self.panel_scale() - GAP - 8.0).clamp(160.0, 640.0)
    }

    fn spot(&self, size: [f32; 2], anchor: Anchor) -> [f32; 2] {
        let scale = self.panel_scale();
        let size = size.map(|side| side * scale);
        let gap = GAP * scale;
        match anchor {
            Anchor::Point([x, y]) => {
                let [left, top, w, h] = self.area;
                // Over the pointer when there is no room under it.
                let y = if y + size[1] > top + h - gap && y - size[1] > top {
                    y - size[1]
                } else {
                    y
                };
                let within = |at: f32, from: f32, room: f32, side: f32| {
                    at.min(from + room - side - gap).max(from + gap)
                };
                [within(x, left, w, size[0]), within(y, top, h, size[1])]
            }
            Anchor::Bar(along) => {
                let notch = self.notch.place().filter(|_| !self.out);
                let bar = notch.unwrap_or(self.bar);
                beside(bar, along, size, &self.cfg.edge, self.area, gap)
            }
            Anchor::Corner(at) => at,
            Anchor::Open => match self.what_is_open() {
                Some(([x, y, w, h], _)) => {
                    let along = if self.vertical() {
                        y + h / 2.0
                    } else {
                        x + w / 2.0
                    };
                    let at = beside([x, y, w, h], along, size, &self.cfg.edge, self.area, gap);
                    // With no room beyond it, over its far end.
                    [
                        at[0]
                            .min(self.area[0] + self.area[2] - size[0])
                            .max(self.area[0]),
                        at[1]
                            .min(self.area[1] + self.area[3] - size[1])
                            .max(self.area[1]),
                    ]
                }
                None => self.spot(size.map(|side| side / scale), self.middle_of_bar()),
            },
        }
    }

    /// Where what is open beside the bar is: what is said goes next to it, and
    /// not over it.
    fn what_is_open(&self) -> Option<([f32; 4], f32)> {
        let desk = &self.desk;
        let card = desk.card.as_ref().filter(|_| !self.out);
        let panels = [
            &desk.fly,
            &desk.hunt_panel,
            &desk.gallery_panel,
            &desk.gauge_panel,
        ];
        let mut all = panels.into_iter().flatten().chain(card);
        let open = all.find(|panel| panel.shown)?;
        Some((open.frame(), open.radius()))
    }

    /// The dock is away: it is the notch that says things.
    pub(super) fn notch_speaks(&self) -> bool {
        self.desk.notes.now.is_some() && !self.out && self.what_is_open().is_none()
    }

    /// Where what is said goes: a part of what is open, the notch itself, or
    /// beside the bar.
    fn note_place(&self) -> Where {
        if let Some(([_, _, w, _], radius)) = self.what_is_open() {
            let side = match self.cfg.edge.as_str() {
                "top" => Side::Top,
                _ => Side::Bottom,
            };
            return Where::Tab(Some(w / self.panel_scale()), Joint::Under(side, radius));
        }
        if !self.notch_speaks() {
            return Where::Tab(None, Joint::Free);
        }
        // A notch that is stuck to its edge still is.
        let stuck = self.notch.place().is_some() && self.notch.sight.shape == Shape::Tab;
        Where::Line(match self.cfg.edge.as_str() {
            _ if !stuck => Joint::Free,
            "top" => Joint::Edge(Side::Top),
            "left" => Joint::Edge(Side::Left),
            "right" => Joint::Edge(Side::Right),
            _ => Joint::Edge(Side::Bottom),
        })
    }

    /// Its corner on the screen. None: there is no room for it there.
    fn note_corner(&self, sheet: &Sheet) -> Option<[f32; 2]> {
        let scale = self.panel_scale();
        let [w, h] = sheet.size.map(|side| (side * scale).round());
        let [left, top, wide, tall] = self.area;
        if let Joint::Under(side, lap) = sheet.joint {
            let ([x, y, _, high], _) = self.what_is_open()?;
            let lap = (lap * scale).round();
            let at = match side {
                Side::Top => y + high - lap,
                _ => y - h + lap,
            };
            return (at >= top && at + h <= top + tall).then_some([x, at]);
        }
        let stands = self.notch.place().or_else(|| {
            let (frame, _) = crate::notch_window::frame(&self.cfg.edge)?;
            Some(frame.map(|side| side as f32))
        });
        let [x, y, fw, fh] = stands?;
        let pad = match sheet.joint {
            Joint::Edge(_) => 0.0,
            _ => 6.0 * scale,
        };
        let (middle, end) = (x + (fw - w) / 2.0, y + (fh - h) / 2.0);
        let [x, y] = match self.cfg.edge.as_str() {
            "top" => [middle, y + pad],
            "left" => [x + pad, end],
            "right" => [x + fw - w - pad, end],
            _ => [middle, y + fh - h - pad],
        };
        Some([x.min(left + wide - w).max(left), y])
    }

    /// What it was next to closed, or is another size: it does not stay up
    /// there by itself.
    pub(super) fn follow_open(&mut self) {
        if self.desk.notes.now.is_some() && self.desk.note_by != self.what_is_open() {
            self.show_note();
        }
    }

    pub(super) fn middle_of_bar(&self) -> Anchor {
        let [x, y, w, h] = self.notch.place().filter(|_| !self.out).unwrap_or(self.bar);
        Anchor::Bar(if self.vertical() {
            y + h / 2.0
        } else {
            x + w / 2.0
        })
    }

    /// In line with a tile, or with the pointer.
    pub(super) fn beside_tile(&self, at: Option<usize>) -> Anchor {
        let along = match at.and_then(|at| self.shown.get(at)) {
            Some(shown) => {
                let place = shown.place;
                let from = self.bar[usize::from(self.vertical())];
                from + (place.at - self.scroll + place.length / 2.0) * self.scale
            }
            None => match pointer_at() {
                Some([x, y]) if self.near => (if self.vertical() { y } else { x }) as f32,
                _ => return self.middle_of_bar(),
            },
        };
        Anchor::Bar(along)
    }

    /// Put a sheet in one of the panels.
    pub(super) fn present(
        &mut self,
        slot: fn(&mut Desk) -> &mut Option<Panel>,
        sheet: Sheet,
        anchor: Anchor,
        how: (bool, bool),
    ) {
        let (quiet, keys) = how;
        motion::clocked("asked");
        motion::told(|| format!("{:?} is to open", sheet.title));
        self.trims_at.get_or_insert_with(super::goes::trims);
        let card = matches!(anchor, Anchor::Corner(_));
        let at = self.spot(sheet.size, anchor);
        let out_of = match anchor {
            Anchor::Bar(along) => Some([along; 2]),
            Anchor::Point(at) => Some(at),
            Anchor::Open | Anchor::Corner(_) => None,
        };
        let scale = self.panel_scale();
        let Some(skin) = &self.skin else { return };
        let panel = slot(&mut self.desk);
        if panel.is_none() {
            match Panel::new(&self.paint, quiet) {
                Ok(new) => {
                    win::set_capture_visible(new.window().0 as isize, self.cfg.capture_visible);
                    *panel = Some(new);
                }
                Err(error) => {
                    log::warn!("bar: a panel was not made: {error}");
                    return;
                }
            }
        }
        let panel = slot(&mut self.desk);
        if let Some(panel) = panel {
            panel.calm = !self.world.animations;
            panel.out_of = out_of;
            panel.round(if card {
                super::peek::RADIUS
            } else {
                super::panel::ROUND
            });
            panel.from = match self.cfg.edge.as_str() {
                "top" => [0.0, -1.0],
                "left" => [-1.0, 0.0],
                "right" => [1.0, 0.0],
                _ => [0.0, 1.0],
            };
            if let Err(error) = panel.show(&self.paint, skin, sheet, at, scale, keys) {
                log::warn!("bar: a panel was not shown: {error}");
            }
        }
        if self.desk.named.is_none() {
            self.hint.hide();
        }
        self.wake();
        self.see_busy();
        motion::clocked("shown");
    }

    // ───────────────────────────── The menus ─────────────────────────────

    pub(super) fn open_menu(&mut self, which: Menu, anchor: Anchor, keys: bool) {
        self.look_for_partners();
        match &which {
            Menu::Recents(id) => {
                if self.desk.recents.as_ref().is_none_or(|(of, _)| of != id) {
                    self.desk.recents = None;
                    self.read_recents(id.clone());
                }
            }
            Menu::Profiles if self.desk.profiles.is_none() => {
                std::thread::spawn(|| {
                    tell(Tell::Known(Known::Profiles(crate::profiles::seen_small())));
                });
            }
            // What it opened lately is there when it opens, nearly always:
            // nothing moves under the hand.
            Menu::Pin(id)
                if self.is_app(id)
                    && self.desk.which.as_ref() != Some(&which)
                    && self.desk.recents.as_ref().is_none_or(|(of, _)| of != id) =>
            {
                self.desk.recents = None;
                self.desk.app_sound = None;
                self.read_recents(id.clone());
                let until = Instant::now() + MENU_READS;
                self.desk.menu_waits = Some((until, which, anchor, keys));
                return;
            }
            _ => {}
        }
        self.desk.menu_waits = None;
        let Some(sheet) = self.menu_sheet(&which) else {
            return self.close_menu();
        };
        self.desk.which = Some(which);
        self.desk.anchor = anchor;
        self.present(|desk| &mut desk.menu, sheet, anchor, (false, keys));
    }

    fn is_app(&self, id: &str) -> bool {
        pins::find(&self.cfg.pinned, id).is_some_and(|pin| pin.kind == "app")
    }

    /// It took too long: it opens with what there is.
    pub(super) fn due_menu(&mut self, now: Instant) {
        if let Some((.., which, anchor, keys)) =
            self.desk.menu_waits.take_if(|(until, ..)| now >= *until)
        {
            self.menu_now(which, anchor, keys);
        }
    }

    fn menu_now(&mut self, which: Menu, anchor: Anchor, keys: bool) {
        if self.desk.recents.is_none() {
            // It is on its way, and is not waited for again.
            self.desk.which = Some(which.clone());
        }
        self.open_menu(which, anchor, keys);
    }

    /// How loud an app is, from its own menu, that stays.
    fn loud(&mut self, session: String, percent: u32, muted: bool) {
        if let Some((_, sound)) = &mut self.desk.app_sound {
            (sound.percent, sound.muted) = (percent as f32, muted);
        }
        spawn(crate::media::app_volume_set(session, percent, muted));
        self.renew_menu();
    }

    fn menu_sheet(&self, which: &Menu) -> Option<Sheet> {
        let place = menu::place(which);
        let from = self.desk.menu.as_ref().filter(|menu| menu.shown);
        let from = from.filter(|menu| menu.sheet.place.alike(&place));
        let least = from.map_or(0.0, |menu| menu.sheet.size[0]);
        let words = words(native_text::current());
        let away: Vec<String> = self
            .cfg
            .pinned
            .iter()
            .filter(|pin| Style::of(pin).on("hideWhenUnavailable"))
            .filter(|pin| !self.shown.iter().any(|shown| shown.tile.id == pin.id))
            .map(|pin| pin.id.clone())
            .collect();
        let guess = self.around.guess.as_ref().map(|guess| {
            let why = super::tiles::why(guess, words);
            (
                guess.name.as_str(),
                guess.path.as_str(),
                guess.program.as_str(),
                why,
            )
        });
        let measure = |text: &str, size: f32, weight: i32| {
            self.paint.wide(text, super::paint::Type::new(size, weight))
        };
        let newer = match which {
            Menu::Pin(id) => self.newer(id),
            _ => None,
        };
        let around = Around {
            cfg: &self.cfg,
            world: &self.world,
            open: &self.around.open,
            words,
            blip: self.desk.blip,
            plays: match (which, &self.around.readings.media) {
                (Menu::Pin(id), Some(media)) if !media.title.is_empty() => {
                    let own = super::tiles::player(&self.cfg.pinned, &media.source);
                    let is = own.is_some_and(|pin| pin.id == *id);
                    is.then_some((media.title.as_str(), media.playing))
                }
                _ => None,
            },
            sound: match (which, &self.desk.app_sound) {
                (Menu::Pin(id), Some((of, sound))) if of == id => {
                    Some((sound.id.as_str(), sound.percent as u32, sound.muted))
                }
                _ => None,
            },
            pastes: win::has_files(),
            minds: self
                .desk
                .chat
                .talk
                .ready
                .filter(|_| crate::assistant::help::wanted(&self.cfg, Part::Clip)),
            hex: self.desk.hex.as_deref(),
            recents: match (which, &self.desk.recents) {
                (Menu::Recents(id) | Menu::Pin(id), Some((of, all))) if of == id => Some(all),
                _ => None,
            },
            profiles: self.desk.profiles.as_deref(),
            inside: self
                .desk
                .flyout
                .as_ref()
                .filter(|flyout| !flyout.folder)
                .map(|flyout| flyout.id.as_str()),
            seen: self
                .desk
                .flyout
                .as_ref()
                .map(|flyout| (flyout.view, flyout.folder.then_some(flyout.order))),
            away: &away,
            newer: newer
                .as_ref()
                .map(|(id, name, new)| (&**id, &**name, &**new)),
            guess,
            measure: &measure,
            least,
        };
        let mut sheet = menu::menu(which, &around, self.tallest())?;
        sheet.place = place;
        Some(sheet)
    }

    /// Something it was made from is different.
    pub(super) fn renew_menu(&mut self) {
        let shown = self.desk.menu.as_ref().is_some_and(|menu| menu.shown);
        if let Some(which) = self.desk.which.clone().filter(|_| shown) {
            let same = self.menu_sheet(&which).is_some_and(|new| {
                self.desk
                    .menu
                    .as_ref()
                    .is_some_and(|menu| menu.sheet == new)
            });
            if !same {
                self.open_menu(which, self.desk.anchor, false);
            }
        }
    }

    pub(super) fn close_menu(&mut self) {
        let by_prefs = std::mem::take(&mut self.desk.by_prefs);
        self.desk.which = None;
        self.desk.menu_waits = None;
        self.desk.app_sound = None;
        self.desk.recents = None;
        self.desk.profiles = None;
        if let Some(menu) = self.desk.menu.as_mut().filter(|menu| menu.shown) {
            menu.hide();
            // Back to what it was opened from.
            if let Some(fly) = self.desk.fly.as_ref().filter(|fly| fly.shown) {
                fly.take_keyboard();
            } else if let Some(panel) = self.desk.gauge_panel.as_ref().filter(|one| one.shown) {
                panel.take_keyboard();
            } else if let Some(prefs) = &self.desk.prefs {
                if by_prefs {
                    prefs.panel.take_keyboard();
                }
            }
        }
        self.see_busy();
    }

    /// Everything that was open and is not a notice.
    pub(super) fn close_panels(&mut self) {
        self.close_gallery();
        self.close_others();
    }

    /// All but the gallery, which goes on while the dock is changed.
    pub(super) fn close_others(&mut self) {
        self.leave_question();
        self.close_menu();
        self.close_flyout();
        self.close_hunt();
        self.close_gauge();
        self.over_named();
    }

    pub(super) fn look_for_partners(&mut self) {
        if self
            .desk
            .partners_at
            .is_some_and(|at| at.elapsed() < PARTNERS)
        {
            return;
        }
        self.desk.partners_at = Some(Instant::now());
        std::thread::spawn(|| {
            let of = |id: &str| block_on(crate::partners::partner_status(id.into()));
            let (blip, hex) = (of("blip"), of("hex"));
            let known = Known::Partners(blip.path().is_some(), hex.path());
            tell(Tell::Known(known));
        });
    }

    fn read_recents(&self, id: String) {
        let Some(path) = pins::find(&self.cfg.pinned, &id).map(|pin| pin.path.clone()) else {
            return;
        };
        std::thread::spawn(move || {
            let file = |path: &str| {
                let name = path.rsplit(['\\', '/']).next().unwrap_or("");
                let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
                name.to_lowercase()
            };
            let own = file(&path);
            let sounds = block_on(crate::media::app_volumes()).unwrap_or_default();
            let sound = sounds.into_iter().find(|app| file(&app.path) == own);
            let sound = sound.map(|app| super::gauge::Sound {
                id: app.id,
                name: app.name,
                path: app.path,
                percent: app.percent as f32,
                muted: app.muted,
            });
            // What the app itself remembers says it best.
            let own = block_on(crate::recent_files::app_recent_items(path.clone()));
            let by_app = !own.is_empty();
            let all = if by_app {
                own
            } else {
                block_on(crate::recent_files::recent_files_for(path, Some(8)))
            };
            let all = all
                .into_iter()
                .map(|file| (file.name, file.path, by_app))
                .collect();
            tell(Tell::Known(Known::Recents(id, all, sound)));
        });
    }

    pub(super) fn known(&mut self, known: Known) {
        match known {
            // One that was asked for before may answer after.
            Known::Recents(id, all, sound) => {
                let of = |which: &Menu| matches!(which, Menu::Recents(own) | Menu::Pin(own) if *own == id);
                let waits = self.desk.menu_waits.take_if(|(_, which, ..)| of(which));
                if waits.is_some() || self.desk.which.as_ref().is_some_and(of) {
                    self.desk.app_sound = sound.map(|sound| (id.clone(), sound));
                    self.desk.recents = Some((id, all));
                }
                if let Some((_, which, anchor, keys)) = waits {
                    self.open_menu(which, anchor, keys);
                }
            }
            Known::Profiles(all) => {
                self.desk.profiles = Some(all);
                if self.hunt_open() {
                    self.look_for_hits();
                }
            }
            Known::Things(things) => self.known_things(things),
            Known::Minded(text, answer) => self.minded(text, answer),
            Known::Wrote(number, answer) => self.wrote_for(number, answer),
            Known::ClipMinded(id, answer) => self.clip_minded(id, answer),
            Known::DayMinded(answer) => self.day_minded(answer),
            Known::Sounds(sounds) => self.heard_sounds(sounds),
            Known::Clips(clips) => self.known_clips(clips),
            Known::Heard(what) => self.heard(what),
            Known::Fact(super::prefs_stage::Fact::Talk(super::prefs_stage::Said::Did(
                what,
                done,
            ))) => {
                self.did(what, done);
            }
            Known::Fact(fact) => self.fact(fact),
            Known::Found(query, files) => self.found_files(query, files),
            Known::Partners(blip, hex) => (self.desk.blip, self.desk.hex) = (blip, hex),
            Known::Files(asked, from, found) => {
                if let Some(flyout) = &mut self.desk.flyout {
                    flyout.found(asked, from, found);
                }
                self.renew_flyout();
            }
            Known::Ahead(icons) => {
                for icon in &icons {
                    self.pictures.want(icon);
                }
            }
            Known::Whole(asked, path, found) => {
                if let Some(flyout) = self.desk.flyout.as_mut().filter(|one| one.asked == asked) {
                    let (files, inside) = found.map_or_else(
                        |error| (Err(error), None),
                        |(all, inside)| (Ok(all), Some(inside)),
                    );
                    if let Some(inside) = inside {
                        flyout.summed(&path, inside);
                    }
                    flyout.found(asked, 0, files);
                }
                self.renew_flyout();
            }
            Known::Inside(path, inside) => {
                if let Some(flyout) = &mut self.desk.flyout {
                    flyout.summed(&path, inside);
                }
                self.renew_flyout();
            }
            Known::Loose(path, seen, last) => self.found_loose(&path, seen, last),
            Known::Sorted(path, number, told, answer) => {
                self.sorted(&path, number, &told, answer);
            }
            Known::Moved(new, wrong) => {
                if let Some(wrong) = wrong {
                    fail(wrong);
                }
                self.files_moved(new);
            }
            Known::Sent(paths, sent) => {
                // Only its own word is over, not one that came meanwhile.
                let now = self.desk.notes.now.as_ref();
                if now.is_some_and(|note| note.glyph == "send") {
                    self.end_note();
                }
                match sent {
                    Ok(Sent::Done) => {}
                    Ok(Sent::Choose(names)) if !names.is_empty() => {
                        let anchor = self.middle_of_bar();
                        self.open_menu(Menu::People(paths, names), anchor, false);
                    }
                    _ => {
                        let opens = Button::new("", text("blip.open"), Act::OpenPartner("blip"));
                        self.say(Note::failed(text("blip.missing")).with(opens));
                    }
                }
            }
        }
        self.renew_menu();
    }

    // ──────────────────────────── The notices ────────────────────────────

    /// Nobody wants to hear news now.
    fn quiet(&self) -> bool {
        self.around.readings.quiet
            || self.comings.is_quiet()
            || FULLSCREEN_BLACKOUT.load(Ordering::Relaxed)
    }

    pub(crate) fn say(&mut self, note: Note) {
        if note.news && !note.wanted(&self.cfg.notices) || note.passing && self.quiet() {
            return;
        }
        let note = self.with_the_last(note);
        let quiet = self.quiet();
        if !note.news {
            self.desk.undo = None;
            self.desk.naming = None;
        }
        let (another, dropped) = self.desk.notes.say(note, quiet, Instant::now());
        if let Some(old) = dropped {
            crate::activity::note("held", vec![old.text], old.detail, Vec::new());
        }
        // Another one that waits is counted too.
        if another || self.desk.notes.count(quiet).1 != self.desk.counted {
            self.show_note();
        }
    }

    /// Done again while it is still being told: it is one message of them all.
    fn with_the_last(&self, note: Note) -> Note {
        let last = self.desk.notes.now.as_ref();
        let both = last.and_then(|last| Some((last.batch.as_ref()?, note.batch.as_ref()?)));
        let Some(((was, names), (is, more))) = both.filter(|((was, _), (is, _))| was == is) else {
            return note;
        };
        let undoes = |note: &Note| note.buttons.first().map(|one| one.act.clone());
        let undo = match (last.and_then(undoes), undoes(&note)) {
            (Some(Act::Files(Files::Unbin(a))), Some(Act::Files(Files::Unbin(b)))) => {
                Files::Unbin([b, a].concat())
            }
            (Some(Act::Files(Files::PutBack(a))), Some(Act::Files(Files::PutBack(b)))) => {
                Files::PutBack([b, a].concat())
            }
            _ => return note,
        };
        let names = [more.as_slice(), names.as_slice()].concat();
        debug_assert_eq!(was, is);
        is.note(names, Act::Files(undo), words(native_text::current()))
    }

    /// The notch says what it said before, or nothing.
    fn notch_is_quiet(&mut self) {
        if std::mem::take(&mut self.desk.in_notch) {
            let after = match self.world.animations {
                true => motion::GOES / 2,
                false => Duration::ZERO,
            };
            self.uncover_at = Some(Instant::now() + after);
            self.wake();
        }
    }

    pub(super) fn show_note(&mut self) {
        let Some(note) = self.desk.notes.now.clone() else {
            for panel in [&mut self.desk.note, &mut self.desk.ask]
                .into_iter()
                .flatten()
            {
                panel.hide();
            }
            self.notch_is_quiet();
            self.see_busy();
            return;
        };
        let place = self.note_place();
        let line = matches!(place, Where::Line(_));
        let room = self.area[2] / self.panel_scale();
        let most = match line {
            true => (room - 48.0).clamp(160.0, 860.0),
            false => (room - 40.0).clamp(240.0, 520.0),
        };
        let words = words(native_text::current());
        let (nth, all) = self.desk.notes.count(self.quiet());
        self.desk.counted = all;
        let more = (all > 1).then(|| More {
            says: words
                .with("notes.of", "n", &nth.to_string())
                .replace("{of}", &all.to_string()),
            next: words.get("notes.next").into(),
        });
        let lay = |place: Where| {
            let measure = |text: &str, size: f32, weight: i32| {
                self.paint.wide(text, super::paint::Type::new(size, weight))
            };
            notes::sheet(&note, place, most, more.as_ref(), &measure)
        };
        let mut sheet = lay(place);
        let mut anchor = Anchor::Open;
        if !matches!(place, Where::Tab(_, Joint::Free)) {
            match self.note_corner(&sheet) {
                Some(at) => anchor = Anchor::Corner(at),
                // No room beyond what is open: over its far end, by itself.
                None => sheet = lay(Where::Tab(None, Joint::Free)),
            }
        }
        let radius = match (&sheet.joint, line) {
            (Joint::Under(_, radius), _) => *radius,
            (Joint::Edge(_), _) => 11.0,
            (_, true) => notes::LINE / 2.0,
            _ => super::panel::ROUND,
        };
        self.desk.note_by = self.what_is_open();
        let asks = note.asks();
        let (other, slot): (_, fn(&mut Desk) -> &mut Option<Panel>) = if asks {
            (&mut self.desk.note, |desk| &mut desk.ask)
        } else {
            (&mut self.desk.ask, |desk| &mut desk.note)
        };
        if let Some(other) = other {
            other.hide();
        }
        let grows = |panel: &mut Option<Panel>| {
            if let Some(panel) = panel {
                panel.of_notch = line;
                panel.round(radius);
            }
        };
        grows(slot(&mut self.desk));
        self.present(slot, sheet, anchor, (!asks, asks && note.field.is_none()));
        grows(slot(&mut self.desk));
        if line {
            self.desk.in_notch = true;
            self.uncover_at = None;
            // The notch is under it until it is there.
            let soon = Instant::now() + Duration::from_millis(50);
            self.notch_goes_at.get_or_insert(soon);
        } else {
            self.notch_is_quiet();
        }
        // Return on a question that cannot be undone does nothing by itself.
        if note
            .buttons
            .first()
            .is_some_and(|one| one.kind == Kind::Danger)
        {
            if let Some(panel) = &mut self.desk.ask {
                let leaves = |cell: &super::sheet::Cell| cell.act == Some(Act::Close);
                let at = panel.sheet.cells.iter().position(leaves);
                panel.go(at.or(panel.focus));
            }
        }
        if note.field.is_some() {
            if let Some(panel) = &mut self.desk.ask {
                panel.write_in(true);
            }
        }
    }

    fn end_note(&mut self) {
        // Back to what it was asked from.
        if self.asks_now() {
            let panels = [&self.desk.fly, &self.desk.gauge_panel];
            if let Some(from) = panels.into_iter().flatten().find(|panel| panel.shown) {
                from.take_keyboard();
            }
        }
        self.desk.undo = None;
        self.desk.naming = None;
        self.desk.notes.end();
        self.show_note();
        // The next one, if some waits.
        self.wake();
    }

    fn next_note(&mut self) {
        let quiet = self.quiet();
        if let Some(old) = self.desk.notes.skip(quiet, Instant::now()) {
            crate::activity::note("held", vec![old.text], old.detail, Vec::new());
        }
        self.show_note();
        self.wake();
    }

    /// A question is on the screen. What it was asked from waits for it.
    pub(super) fn asks_now(&self) -> bool {
        let shown = self.desk.ask.as_ref().is_some_and(|ask| ask.shown);
        shown && self.desk.notes.now.as_ref().is_some_and(Note::asks)
    }

    /// A question is left by choosing something else. A name that was being
    /// written is kept.
    fn leave_question(&mut self) {
        if self.asks_now() {
            self.keep_name();
            self.end_note();
        }
    }

    fn keep_name(&mut self) {
        let written = self
            .desk
            .ask
            .as_mut()
            .and_then(Panel::field)
            .map(|field| field.text().trim().to_string());
        if let (Some(id), Some(name)) = (self.desk.naming.take(), written) {
            if !name.is_empty() {
                self.change(|pins| {
                    if let Some(pin) = pins::find_mut(pins, &id) {
                        pin.name = name;
                    }
                });
            }
        }
    }

    pub(super) fn due_notes(&mut self, now: Instant) {
        let over = self.desk.note.as_ref().is_some_and(|note| note.over_it());
        let quiet = self.quiet();
        if self.desk.notes.due(quiet, over, now) {
            self.desk.undo = None;
            self.show_note();
        }
    }

    // ─────────────────────────── Changing pins ───────────────────────────

    pub(super) fn change(&mut self, edit: impl FnOnce(&mut Vec<PinnedApp>)) -> bool {
        let before = self.desk.prefs.is_some().then(|| self.cfg.pinned.clone());
        let saved = keep(edit);
        if saved {
            self.was_changed();
            self.refresh();
            if let Some(before) = before.filter(|before| *before != self.cfg.pinned) {
                self.step_kept(before);
            }
            self.renew_flyout();
        }
        saved
    }

    /// Something of the dock is another way: it is there to be seen a moment.
    pub(super) fn was_changed(&mut self) {
        const SEEN: Duration = Duration::from_secs(3);
        self.comings.linger(SEEN, Instant::now());
    }

    /// Off the dock, with a way to have it back.
    pub(super) fn remove(&mut self, id: &str, extra: Option<Button>) {
        let mut gone = None;
        if !self.change(|pins| gone = pins::remove(pins, id)) {
            return;
        }
        let Some((pin, place)) = gone else { return };
        let words = words(native_text::current());
        let name = name_of(&pin, words);
        let mut note = Note::done("trash", words.with("notice.removed", "name", &name));
        if matches!(pin.kind.as_str(), "app" | "folder") {
            note.picture = Some((picture(&pin), stand(&name, &pin.path, &pin.kind)));
        }
        if pin.kind == "group" && !pin.children.is_empty() {
            let count = pin.children.len().to_string();
            note = note.says(words.with("library.groupItems", "n", &count));
        }
        note = note.with(Button::new("undo", words.get("act.undo"), Act::Undo));
        note.buttons.extend(extra);
        self.say(note);
        self.desk.undo = Some(Undo::Pin(Box::new(pin), place));
    }

    pub(super) fn merge(&mut self, id: &str, into: &str) {
        let words = words(native_text::current());
        let before = self.cfg.pinned.clone();
        let mut done = false;
        if self.change(|pins| done = pins::merge(pins, id, into, words.get("group.new"))) && done {
            let group = pins::group_of(&self.cfg.pinned, id);
            let name = group.map(|group| name_of(group, words)).unwrap_or_default();
            let said = words.with("notice.grouped", "name", &name);
            self.offer_back("folder", said, before);
        }
    }

    /// Say what changed, and offer how it was.
    pub(super) fn offer_back(&mut self, glyph: &'static str, said: String, before: Vec<PinnedApp>) {
        let undo = Button::new("undo", text("act.undo"), Act::Undo);
        self.say(Note::done(glyph, said).with(undo));
        self.desk.undo = Some(Undo::Pins {
            before,
            after: self.cfg.pinned.clone(),
        });
    }

    /// The tray was emptied: its files are where they were, and its list too
    /// for who did not mean it.
    pub(super) fn offer_tray(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        let undo = Button::new("undo", text("act.undo"), Act::Undo);
        self.say(Note::done("tray", text("notch.trayEmptied")).with(undo));
        self.desk.undo = Some(Undo::Tray(paths));
    }

    /// One of the ways of having the dock that are ready to be put on.
    pub(super) fn wear_mood(&mut self, name: &str) {
        let words = words(native_text::current());
        let now = serde_json::to_value(&self.cfg).unwrap_or_default();
        let changes = crate::assistant::moods::changes(name, &now);
        let all = crate::assistant::moods::MOODS;
        let Some((_, key, glyph)) = all.into_iter().find(|(one, ..)| *one == name) else {
            return;
        };
        let title = words.get(key);
        if changes.is_empty() {
            return self.say(Note::done(
                glyph,
                words.with("moods.already", "name", title),
            ));
        }
        let was = |path: &str| path.split('.').fold(&now, |value, key| &value[key]).clone();
        let before = changes
            .keys()
            .map(|path| (path.clone(), was(path)))
            .collect();
        self.keep_all(changes);
        let undo = Button::new("undo", words.get("act.undo"), Act::Undo);
        self.say(Note::done(glyph, words.with("moods.done", "name", title)).with(undo));
        self.desk.undo = Some(Undo::Settings(before));
    }

    pub(super) fn undo(&mut self) -> bool {
        let Some(undo) = self.desk.undo.take() else {
            return false;
        };
        self.end_note();
        let undo = match undo {
            Undo::Settings(before) => {
                self.keep_all(before);
                return true;
            }
            Undo::Tray(paths) => {
                spawn(crate::file_tray::tray_add(paths));
                return true;
            }
            undo => undo,
        };
        self.change(|pins| match undo {
            Undo::Pin(pin, place) => pins::put_back(pins, *pin, &place),
            Undo::Pins { before, after } => {
                // What came later is not hers to take back.
                *pins = crate::assistant::care::rebase(&after, before, pins);
            }
            Undo::Settings(_) | Undo::Tray(_) => {}
        })
    }

    // ───────────────────────────── Using them ─────────────────────────────

    /// The hand is over another thing without a name of its own, or over none.
    fn over_named(&mut self) {
        let prefs = self.desk.prefs.iter().map(|prefs| &prefs.panel);
        let named = self.desk.all().chain(prefs).find_map(Panel::nameless);
        if named == self.desk.named {
            return;
        }
        let told = self.desk.named.is_some() && self.desk.name_at.is_none();
        if self.desk.named.is_some() {
            self.hint.hide();
        }
        // The first waits for a hand that rests; the next one comes at once.
        let waits = if told {
            motion::NEXT_NAME
        } else {
            motion::FIRST_NAME
        };
        self.desk.name_at = named.is_some().then(|| Instant::now() + waits);
        self.desk.named = named;
    }

    pub(super) fn tell_name(&mut self, now: Instant) {
        if self.desk.name_at.is_none_or(|at| now < at) {
            return;
        }
        self.over_named(); // it may have closed meanwhile
        self.desk.name_at = None;
        let (Some((name, at)), Some(skin)) = (&self.desk.named, &self.skin) else {
            return;
        };
        let scale = self.panel_scale();
        let texts = [name.as_str(), ""];
        let shown = self.hint.show(
            &self.paint,
            skin,
            scale,
            texts,
            None,
            *at,
            "bottom",
            self.area,
        );
        if let Err(error) = shown {
            log::debug!("bar: {error}");
        }
    }

    /// What was done to the panels since the last time.
    pub(super) fn desk_hands(&mut self) {
        let hear = |panel: &mut Option<Panel>, paint: &_| {
            panel
                .as_mut()
                .map(|panel| panel.hear(paint))
                .unwrap_or_default()
        };
        let menu = hear(&mut self.desk.menu, &self.paint);
        for used in menu {
            match used {
                Used::Act(_, act, held) => self.run(act, held),
                Used::Close => self.close_menu(),
                Used::Away => {
                    // Another program was chosen, or what it was opened from.
                    let on_fly = self.desk.fly.as_ref().is_some_and(Panel::has_keyboard);
                    let on_gauge = self
                        .desk
                        .gauge_panel
                        .as_ref()
                        .is_some_and(Panel::has_keyboard);
                    self.close_menu();
                    if !on_fly {
                        self.close_flyout();
                    }
                    if !on_gauge {
                        self.close_gauge();
                    }
                }
                _ => {}
            }
        }
        let said = hear(&mut self.desk.note, &self.paint);
        let asked = hear(&mut self.desk.ask, &self.paint);
        for used in said.into_iter().chain(asked) {
            match used {
                Used::Act(_, Act::NextNote, _) => self.next_note(),
                Used::Act(_, act, held) => {
                    if act == Act::Named {
                        self.keep_name();
                    }
                    // What is put back by these is still to be known then.
                    let undo = matches!(act, Act::Undo | Act::BackToDesktop(_));
                    if !undo {
                        self.end_note();
                    }
                    self.run(act, held);
                }
                Used::Entered(_) => {
                    self.keep_name();
                    self.end_note();
                }
                Used::Close => {
                    self.desk.naming = None;
                    self.end_note();
                }
                // The notch, pressed where it has no button, is the dock.
                Used::Blank if self.desk.in_notch => {
                    let next = self.comings.summon(Instant::now());
                    self.follow(next);
                }
                Used::Away if self.asks_now() => {
                    let has = |panel: &Option<Panel>| {
                        let panel = panel.as_ref().filter(|panel| panel.shown);
                        panel.is_some_and(Panel::has_keyboard)
                    };
                    // Another program was chosen, or what it was asked from.
                    let (fly, gauge) = (has(&self.desk.fly), has(&self.desk.gauge_panel));
                    self.keep_name();
                    self.desk.undo = None;
                    self.desk.notes.end();
                    self.show_note();
                    if !fly {
                        self.close_flyout();
                    }
                    // She is at it: her answer is waited for.
                    let waits = self.talks_on_dock() && self.desk.chat.at_it();
                    if !gauge && !waits {
                        self.close_gauge();
                    }
                    self.wake();
                }
                _ => {}
            }
        }
        self.flyout_hands();
        self.card_hands();
        self.hunt_hands();
        self.gallery_hands();
        self.gauge_hands();
        self.over_named();
        self.read_on();
        let prefs = self.desk.prefs.as_ref();
        if self.desk.all().any(Panel::waits_to_be_painted)
            || prefs.is_some_and(|prefs| prefs.panel.waits_to_be_painted())
        {
            self.wake();
        }
    }

    /// One frame of all of them. True when nothing moves any more.
    pub(super) fn step_desk(&mut self, dt: f32) -> bool {
        let Self {
            desk,
            pictures,
            paint,
            skin: Some(skin),
            ..
        } = self
        else {
            return true;
        };
        let prefs = desk.prefs.iter().map(|prefs| &prefs.panel);
        let shown = desk.all().chain(prefs).filter(|panel| panel.shown);
        let seen: Vec<Picture> = shown.flat_map(Panel::pictures).collect();
        for picture in &seen {
            pictures.want(picture);
        }
        pictures.first(&seen);
        let find = |picture: &Picture| pictures.get(picture);
        let mut rests = true;
        for panel in desk.all_mut() {
            rests &= panel.step(paint, skin, &find, dt);
        }
        if let Some(prefs) = &mut desk.prefs {
            if prefs.state.shows {
                // How things move is being seen in the viewer.
                prefs.panel.touch();
                rests = false;
            }
            rests &= prefs.panel.step(paint, &prefs.skin, &find, dt);
        }
        rests
    }

    /// The pictures they show now.
    pub(super) fn desk_pictures(&self, used: &mut HashSet<Picture>) {
        let prefs = self.desk.prefs.iter().map(|prefs| &prefs.panel);
        for panel in self.desk.all().chain(prefs) {
            used.extend(panel.pictures());
        }
        used.extend(super::parts::DESK.with_borrow(Clone::clone));
    }

    pub(super) fn any_pin(&self, id: &str) -> Option<PinnedApp> {
        if id == HUB {
            // All the widgets together, as if they were a group.
            let all = self.cfg.pinned.iter();
            let all = all.flat_map(|pin| std::iter::once(pin).chain(&pin.children));
            let widgets = all.filter(|pin| pin.kind == "widget").cloned();
            return Some(PinnedApp {
                id: HUB.into(),
                kind: "group".into(),
                name: text("refine.hub").into(),
                children: widgets.collect(),
                ..Default::default()
            });
        }
        pins::find(&self.cfg.pinned, id).cloned()
    }

    pub(super) fn run(&mut self, act: Act, _held: Held) {
        // Another menu takes the place of this one; the rest ends it.
        if let Act::Menu(menu) = act {
            let keys = self.desk.menu.as_ref().is_some_and(Panel::by_keyboard);
            let shown = self.desk.menu.as_ref().is_some_and(|menu| menu.shown);
            let anchor = if shown {
                self.desk.anchor
            } else {
                self.at_pointer()
            };
            return self.open_menu(menu, anchor, keys);
        }
        let from_prefs = self.desk.by_prefs;
        if !from_prefs && self.run_in_flyout(&act) {
            return;
        }
        self.close_menu();
        let now = Instant::now();
        match act {
            Act::ChooseTakes => super::prefs_stage::choose_takes(),
            Act::OpenTakes => super::studio::dispatch("OPEN-TAKES", self.cfg.media_tools.clone()),
            Act::RecordScreen | Act::RecordWindow | Act::RecordSilent => {
                if let Some(skin) = self.skin.as_ref() {
                    super::studio::appearance(skin, self.world.animations);
                }
                let mut opts = self.cfg.media_tools.clone();
                if act == Act::RecordSilent {
                    opts.mic = false;
                    opts.silent = true;
                    opts.fast = false;
                    opts.qhd = false;
                    opts.encoder.clear();
                }
                let source = if act == Act::RecordWindow {
                    "WINDOW"
                } else {
                    "START"
                };
                super::studio::dispatch(source, opts);
            }
            Act::Clip(clip) => self.use_clip(clip),
            Act::Post(post) => self.use_post(post),
            Act::RuleStop(id) => crate::rules::stop(id),
            Act::Talks(talk) => self.use_talk(talk),
            Act::New(new) => self.use_fresh(new),
            Act::Focus(window) => {
                self.comings.done(now);
                win::focus_window(window);
            }
            Act::CloseWindows(windows) => {
                for window in windows {
                    win::close_window(window);
                }
            }
            Act::Open(id) => self.open_pin(&id),
            Act::NewWindow(id) => {
                if let Some(pin) = self.any_pin(&id) {
                    self.launch(pin, None);
                }
            }
            Act::Admin(id) => {
                if let Some(pin) = self.any_pin(&id) {
                    self.launch(pin, Some("runas"));
                }
            }
            Act::OpenAll(id) => {
                if let Some(pin) = self.any_pin(&id) {
                    self.open_all(&pin);
                }
            }
            Act::Launch(path, args) => {
                let pin = PinnedApp {
                    name: pins::name_of_file(&path),
                    path,
                    args,
                    kind: "app".into(),
                    ..Default::default()
                };
                self.launch(pin, None);
            }
            Act::Location(path) => {
                spawn(crate::files::open_location(path));
            }
            Act::Copy(text) => {
                win::set_clipboard_text(&text);
            }
            Act::CopySecret(text) => {
                win::set_clipboard_secret(&text);
            }
            Act::OpenWith(path) => {
                spawn(crate::files::open_with(path));
            }
            Act::Blip(paths, choice) => send(paths, choice),
            Act::OpenPartner(id) => {
                spawn(async move {
                    let partner = crate::partners::partner_status(id.into()).await;
                    if let Some(path) = partner.path() {
                        let _ = crate::launch::launch_app(path, None, None).await;
                    }
                });
            }
            Act::Dictate => self.dictate(),
            Act::Pref(pref) => self.use_pref(pref, None),
            Act::Renew(what) => self.update_booki(what),
            Act::Settings(place) => super::open_prefs(place),
            Act::Panel(id) => {
                self.close_flyout();
                let id = id.unwrap_or_else(|| AUDIO.into());
                let at = self.shown.iter().position(|shown| shown.tile.id == id);
                self.open_gauge(&id, self.beside_tile(at), false);
            }
            Act::Widgets => {
                let anchor = self.beside_tile(None);
                self.open_flyout(HUB, anchor, false);
            }
            Act::Gallery(id) => self.open_gallery(id),
            Act::Search => self.open_hunt(),
            Act::Remove(id) => self.remove(&id, None),
            Act::TakeOut(id) => {
                self.change(|pins| {
                    pins::take_out(pins, &id);
                });
            }
            Act::Separator(id) => {
                self.change(|pins| pins::separator_after(pins, &id));
            }
            Act::Ungroup(id) => {
                let before = self.cfg.pinned.clone();
                let words = words(native_text::current());
                let name = self.any_pin(&id).map(|pin| name_of(&pin, words));
                if self.change(|pins| {
                    pins::ungroup(pins, &id);
                }) {
                    let name = name.unwrap_or_default();
                    let said = words.with("notice.ungrouped", "name", &name);
                    self.offer_back("ungroup", said, before);
                }
            }
            Act::Deed(what) => self.put_right(what),
            Act::Style(id, key, value) => {
                self.change(|pins| pins::style(pins, &id, key, value));
            }
            Act::Rename(id) | Act::Customize(id) if from_prefs => {
                self.use_pref(super::prefs::Pref::Do("pin-open", id), None);
            }
            Act::Rename(id) => {
                self.close_flyout();
                self.ask_name(id);
            }
            Act::First(id) => {
                self.change(|pins| pins::first(pins, &id));
            }
            Act::Named | Act::Close | Act::NextNote | Act::Unfold(_) => {}
            Act::ChangeIcon(id) => choose_icon(id),
            Act::ClearIcon(id) => {
                self.change(|pins| {
                    if let Some(pin) = pins::find_mut(pins, &id) {
                        pin.icon = None;
                    }
                });
            }
            Act::AddTo(id, folder) => choose_member(id, folder),
            Act::PinGuess(name, path) => {
                self.change(|pins| {
                    pins::add(pins, None, &name, &path, "app");
                });
            }
            Act::NeverGuess(program) => {
                spawn(crate::foresight::suggestion_dismiss(program));
            }
            Act::Shortcut(id, to_desktop) => relocate(id, to_desktop, false),
            Act::BackToDesktop(id) => {
                if self.undo() {
                    relocate(id, true, true);
                }
            }
            Act::AskEmptyBin => {
                let empties = Button::new("trash", text("trash.empty"), Act::EmptyBin);
                let note = Note::ask("trash", text("trash.emptyAsk"))
                    .says(text("trash.emptySub"))
                    .with(empties.kind(Kind::Danger))
                    .with(Button::new("", text("trash.cancel"), Act::Close));
                self.say(note);
            }
            Act::EmptyBin => {
                spawn(async {
                    if let Err(error) = crate::files::empty_trash().await {
                        log::warn!("bin: {error}");
                        fail("overhaul.failed");
                    }
                });
            }
            Act::Files(what) => self.do_files(what),
            Act::Sort(what) => {
                self.sort(what);
            }
            Act::Tune(key, value) => self.tune(key, value),
            Act::Loud(session, percent, muted) => self.loud(session, percent, muted),
            Act::Song(what) => self.press_button("", what),
            Act::NotLater(id) => self.not_later(id),
            Act::NoTasks(ids) => {
                self.change(|pins| super::chores::forget(pins, &ids));
            }
            act @ (Act::Move(..) | Act::Trash(_)) => self.move_files(act),
            Act::Profile(name) => {
                crate::auto_profile::by_hand();
                std::thread::spawn(move || {
                    if let Err(error) = crate::profiles::switch_to(&name, None) {
                        log::warn!("profile: {error}");
                        fail("overhaul.failed");
                    }
                });
            }
            Act::Finish(style) => {
                let saved = config::update_soon(|cfg| {
                    cfg.surface_style = style.into();
                    Ok(())
                });
                match saved {
                    Ok(()) => {
                        crate::bar::look_again();
                        self.refresh();
                    }
                    Err(_) => fail("status.saveError"),
                }
            }
            Act::Talk(text) => self.talk_here(text),
            Act::Undo => {
                self.undo();
            }
            Act::Task(widget, task, done) => {
                self.change(|pins| crate::reminders::answer(pins, &widget, &task, done));
            }
            Act::OpenNotice(program, id) => {
                spawn(async move {
                    let path = format!("shell:AppsFolder\\{program}");
                    let _ = crate::launch::launch_app(path, None, None).await;
                    let _ = crate::app_notices::app_notice_done(id).await;
                });
            }
            _ => {}
        }
    }

    pub(super) fn dictate(&mut self) {
        // The text goes to the window behind.
        self.comings.done(Instant::now());
        dictate_here();
    }

    fn ask_name(&mut self, id: String) {
        let Some(pin) = self.any_pin(&id) else { return };
        let words = words(native_text::current());
        let done = Button::new("", words.get("w.done"), Act::Named).kind(Kind::Primary);
        let mut note = Note::ask("pencil", words.get("apps.rename")).with(done);
        note.field = Some(name_of(&pin, words));
        self.say(note);
        self.desk.naming = Some(id);
    }

    /// It has just come out, went or changed place.
    pub(super) fn move_note(&mut self) {
        if self.desk.notes.now.is_some() {
            self.show_note();
        }
    }

    /// Whether something open keeps the bar out.
    pub(super) fn follow_desk(&mut self, next: Option<Move>) {
        if matches!(next, Some(Move::Tuck | Move::Vanish)) {
            self.close_panels();
            // What was done goes with the bar, unless the hand is on it.
            let over = self.desk.note.as_ref().is_some_and(|note| note.over_it());
            if !over && self.desk.notes.left() {
                self.desk.undo = None;
                self.show_note();
            }
        }
    }
}

pub(super) fn pulso_notice(key: &str) {
    tell(Tell::Note(Box::new(Note::done("pulso-pulso", text(key)))));
}

/// Something failed away from the bar's thread.
pub(super) fn fail(key: &str) {
    tell(Tell::Note(Box::new(Note::failed(text(key)))));
}

fn send(paths: Vec<String>, choice: Option<String>) {
    std::thread::spawn(move || {
        let (done, waits) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            // Its list comes at once; only a slow answer needs a word.
            let slow = waits.recv_timeout(Duration::from_millis(500));
            if slow == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                let mut note = Note::done("send", text("blip.opening"));
                note.stays = Some(Duration::from_secs(12));
                tell(Tell::Note(Box::new(note)));
            }
        });
        let sent = block_on(crate::partners::blip_send(paths.clone(), choice));
        drop(done);
        if let Err(error) = &sent {
            log::warn!("blip: {error}");
        }
        tell(Tell::Known(Known::Sent(paths, sent)));
    });
}

fn choose_icon(id: String) {
    std::thread::spawn(move || {
        let kinds = ["png", "jpg", "jpeg", "ico", "webp", "bmp", "gif", "svg"];
        let title = text("m.changeIcon");
        let chosen = crate::host::pick(false, title, Some((title, &kinds)));
        let Some(path) = chosen.map(|file| file.to_string_lossy().into_owned()) else {
            return;
        };
        let icon = util::read_image_data_uri(&path).unwrap_or(path);
        keep(|pins| {
            if let Some(pin) = pins::find_mut(pins, &id) {
                pin.icon = Some(icon);
            }
        });
    });
}

fn choose_member(id: String, folder: bool) {
    std::thread::spawn(move || {
        let title = text(if folder {
            "m.addFolder"
        } else {
            "apps.addToFolder"
        });
        let chosen = crate::host::pick(folder, title, None);
        let Some(path) = chosen.map(|file| file.to_string_lossy().into_owned()) else {
            return;
        };
        let kind = if folder || std::path::Path::new(&path).is_dir() {
            "folder"
        } else {
            "app"
        };
        let name = pins::name_of_file(&path);
        keep(|pins| {
            pins::add(pins, Some(&id), &name, &path, kind);
        });
    });
}

fn relocate(id: String, to_desktop: bool, then_remove: bool) {
    std::thread::spawn(move || {
        let moved = block_on(crate::launch::relocate_shortcut(id.clone(), to_desktop));
        match moved {
            Ok(_) => {
                keep(|pins| {
                    if then_remove {
                        pins::remove(pins, &id);
                    }
                });
            }
            Err(error) => {
                log::warn!("shortcut: {error}");
                fail("shortcut.error");
            }
        }
    });
}
