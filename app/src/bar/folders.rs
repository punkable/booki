//! A group or a folder that is open: reading what is in it, looking through
//! it, and taking things out of it.
use super::acts::pointer_at;
use super::cards::{card, Sight};
use super::desk::{Anchor, Known};
use super::flyout::{before, mark, Flyout, On, State, Writing, PAGE};
use super::hands::Held;
use super::notes::{Batch, Button, Note};
use super::panel::{Panel, Used};
use super::pins;
use super::screen::{tell, Stage, Tell};
use super::sheet::{Act, Files, Kind, Menu, Sheet};
use super::sorting::Sort;
use super::tiles::{name_of, player, stand, Picture};
use super::words::words;
use crate::assistant::help::{wanted, Part};
use crate::config::PinnedApp;
use crate::directory::{self, DirItem, Summary};
use crate::{icon_cache, native_text};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_C, VK_F, VK_F2, VK_F5, VK_V, VK_Z};

type Edit = Box<dyn FnOnce(&mut Vec<PinnedApp>)>;

/// The last question that was asked: the ones before it are not worth reading.
static ASKED: AtomicU32 = AtomicU32::new(0);

/// `drag` only looks at which kind of window begins it.
struct From(isize);
impl raw_window_handle::HasWindowHandle for From {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let window = std::num::NonZeroIsize::new(self.0)
            .ok_or(raw_window_handle::HandleError::Unavailable)?;
        let window = raw_window_handle::Win32WindowHandle::new(window);
        // SAFETY: it is the bar's own window, alive while it drags.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(window.into()) })
    }
}

/// What is being dragged left from here: the notch does not take it back.
pub(super) static OWN_DRAG: AtomicBool = AtomicBool::new(false);

/// Files go out in a real drag of Windows, so where they are let go decides
/// what becomes of them. True when something took them.
pub(super) fn drag_out(window: isize, paths: Vec<String>) -> bool {
    OWN_DRAG.store(true, Ordering::Release);
    let taken = drag_away(window, paths);
    OWN_DRAG.store(false, Ordering::Release);
    taken
}

fn drag_away(window: isize, paths: Vec<String>) -> bool {
    let icon = paths.first().and_then(|path| icon_cache::icon(path));
    let taken = Arc::new(AtomicBool::new(false));
    let told = taken.clone();
    let dragged = drag::start_drag(
        &From(window),
        drag::DragItem::Files(paths.into_iter().map(PathBuf::from).collect()),
        drag::Image::Raw(icon.unwrap_or_default()),
        move |end, _| told.store(matches!(end, drag::DragResult::Dropped), Ordering::Release),
        drag::Options::default(),
    );
    if let Err(error) = dragged {
        log::warn!("bar: files were not dragged: {error}");
    }
    taken.load(Ordering::Acquire)
}

/// What was done to some files, and how to undo it.
pub(super) fn tell_done(batch: Batch, paths: &[String], undo: Files) {
    let name = |path: &String| {
        let name = path.rsplit(['\\', '/']).next();
        name.unwrap_or(path).to_string()
    };
    let names = paths.iter().map(name).collect();
    crate::bar::say(batch.note(names, Act::Files(undo), words(native_text::current())));
}

/// A folder is waited for no longer than this before it opens.
pub(super) const READS: Duration = Duration::from_millis(140);
/// And one that is known, for its icons: it comes whole, and not in bits.
const DRAWS: Duration = Duration::from_millis(60);
/// The second press of a double click comes no later.
const TWICE: Duration = Duration::from_millis(500);

/// What a folder has, read while the hand is over its icon.
struct Ahead {
    path: String,
    order: &'static str,
    at: Instant,
    /// And how many of each: a folder of photos is seen as one from the first.
    found: Option<(Vec<DirItem>, Summary)>,
}
static AHEAD: Mutex<Option<Ahead>> = Mutex::new(None);
/// For how long it is still what there is.
const FRESH: Duration = Duration::from_secs(3);

impl Stage {
    pub(super) fn at_pointer(&self) -> Anchor {
        let at = pointer_at().map(|at| at.map(|side| side as f32));
        at.map_or(Anchor::Open, Anchor::Point)
    }

    pub(super) fn open_flyout(&mut self, id: &str, anchor: Anchor, keys: bool) {
        self.close_panels();
        let Some(pin) = self.any_pin(id) else { return };
        let slim = self.cfg.group_opens == "list" && pin.kind == "group" && id != super::pins::HUB;
        let flyout = Flyout::new(&pin, words(native_text::current()), slim);
        let folder = flyout.folder;
        self.desk.flyout = Some(flyout);
        self.desk.fly_anchor = anchor;
        let known = folder && self.read_before();
        if folder && !known {
            self.read_whole();
        }
        self.follow_readings();
        if folder {
            // What it has is there at once, nearly always: it opens with it,
            // and not empty first. So does its own icon.
            self.pictures
                .want(&super::tiles::Picture::Of(pin.path.clone()));
            // The icons of what is known were asked for as the hand came.
            let waits = if known { DRAWS } else { READS };
            self.desk.fly_waits = Some((Instant::now() + waits, keys));
            if known {
                self.renew_flyout();
            }
            self.wake();
            return;
        }
        self.show_flyout(keys);
    }
    /// It took too long: it opens, and says that it is reading.
    pub(super) fn due_flyout(&mut self, now: Instant) {
        if let Some((_, keys)) = self.desk.fly_waits.take_if(|(at, _)| now >= *at) {
            self.show_flyout(keys);
        }
    }

    fn show_flyout(&mut self, keys: bool) {
        let Some(sheet) = self.flyout_sheet() else {
            return self.close_flyout();
        };
        let anchor = self.desk.fly_anchor;
        if let Some(flyout) = self.desk.flyout.as_mut().filter(|one| one.folder) {
            flyout.tall = sheet.size[1];
        }
        self.present(|desk| &mut desk.fly, sheet, anchor, (false, keys));
        // Back in a folder, one is where one was.
        let here = |one: &&mut Flyout| matches!(one.state, State::Here);
        let left = self.desk.flyout.as_mut().filter(here);
        if let Some(left) = left.and_then(|one| one.left.take()) {
            if let Some(fly) = &mut self.desk.fly {
                fly.stand_at(left);
            }
        }
    }

    fn flyout_sheet(&self) -> Option<Sheet> {
        let flyout = self.desk.flyout.as_ref()?;
        let pin = self.any_pin(&flyout.id)?;
        let words = words(native_text::current());
        let source = self.around.readings.media.as_ref();
        let source = source.map_or("", |media| media.source.as_str());
        let sight = Sight {
            now: self.said_at,
            words,
            seen: &self.around.readings,
            turn: self.around.turn,
            ignored: &self.cfg.ignored_updates,
            player: player(&self.cfg.pinned, source),
            pins: &self.cfg.pinned,
            week_start: self.around.week_start,
        };
        let measure = |text: &str, size: f32, weight: i32| {
            self.paint.wide(text, super::paint::Type::new(size, weight))
        };
        let on = On {
            words,
            open: &self.around.open,
            dots: self.cfg.show_indicators,
            unread: &self.around.unread,
            now: self.said_at,
            offset: self.said_at.offset(),
            measure: &measure,
            card: &|pin| card(pin, &sight),
            tallest: self.tallest(),
            usual: &self.cfg.group_look,
            mute: match self.desk.chat.talk.ready {
                Some(false) => "help.key",
                _ if !wanted(&self.cfg, Part::Files) => "help.off",
                _ => "",
            },
        };
        Some(flyout.sheet(&pin, &on))
    }

    /// What it shows may be different.
    pub(super) fn renew_flyout(&mut self) {
        let read = self.desk.flyout.as_ref();
        if read.is_some_and(|flyout| !flyout.waits()) {
            if self.desk.fly_waits.is_some() && !self.drawn() {
                return; // its icons are on their way
            }
            if let Some((_, keys)) = self.desk.fly_waits.take() {
                return self.show_flyout(keys);
            }
        }
        if self.desk.fly_waits.is_some() {
            return; // it is on its way
        }
        let shown = self.desk.fly.as_ref().is_some_and(|fly| fly.shown);
        if !shown || self.desk.flyout.is_none() || self.desk.carried.is_some() {
            return;
        }
        let sheet = self.flyout_sheet();
        let same = match (&sheet, &self.desk.fly) {
            (Some(new), Some(fly)) => fly.sheet.cells == new.cells && fly.sheet.size == new.size,
            _ => false,
        };
        if !same {
            self.show_flyout(false);
        }
    }

    /// The icons that will be seen first are here. What a photo shows takes
    /// longer, and has its place kept.
    fn drawn(&mut self) -> bool {
        let Some(sheet) = self.flyout_sheet() else {
            return true;
        };
        let mut icons = sheet.pictures(0.0);
        icons.retain(|one| matches!(one, Picture::Of(_)));
        for icon in &icons {
            self.pictures.want(icon);
        }
        self.pictures.first(&icons);
        icons.iter().all(|icon| self.pictures.has(icon))
    }

    pub(super) fn close_flyout(&mut self) {
        self.keep_group_name();
        if self.desk.flyout.take().is_none() {
            return;
        }
        self.desk.fly_waits = None;
        ASKED.fetch_add(1, Ordering::AcqRel);
        self.end_carry();
        if let Some(fly) = &mut self.desk.fly {
            fly.hide();
        }
        self.pictures.forget_thumbs();
        self.follow_readings();
        self.see_busy();
    }

    // ───────────────────────────── The files ─────────────────────────────

    /// The hand is over a folder: it will be read by when it is pressed.
    pub(super) fn read_ahead(&self, id: &str) {
        let Some(pin) = self.any_pin(id).filter(|pin| pin.kind == "folder") else {
            return;
        };
        let flyout = Flyout::new(&pin, words(native_text::current()), false);
        let (path, order) = (flyout.path().to_string(), flyout.order);
        // One of the network may have to be woken, and nobody asked for it yet.
        if path.is_empty() || path.starts_with(r"\\") {
            return;
        }
        let mut ahead = AHEAD.lock().unwrap_or_else(|e| e.into_inner());
        let known = |one: &Ahead| one.path == path && one.order == order;
        if ahead
            .as_ref()
            .is_some_and(|one| known(one) && one.at.elapsed() < FRESH)
        {
            return;
        }
        let at = Instant::now();
        *ahead = Some(Ahead {
            path: path.clone(),
            order,
            at,
            found: None,
        });
        drop(ahead);
        std::thread::spawn(move || {
            let path = Path::new(&path);
            let found = directory::whole(path, PAGE + 1, order).ok();
            if let Some((files, _)) = &found {
                tell(Tell::Known(Known::Ahead(super::flyout::icons(files))));
            }
            let mut ahead = AHEAD.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(one) = ahead.as_mut().filter(|one| one.at == at) {
                one.found = found;
            }
        });
    }

    /// It opens with what was read a moment ago, while the hand came. False
    /// when that is not known, or is of another moment.
    fn read_before(&mut self) -> bool {
        let Some(flyout) = &mut self.desk.flyout else {
            return false;
        };
        let ahead = AHEAD.lock().unwrap_or_else(|e| e.into_inner()).take();
        let ahead = ahead.filter(|one| one.path == flyout.path() && one.order == flyout.order);
        let ahead = ahead.filter(|one| one.at.elapsed() < FRESH);
        let Some((path, (found, inside))) = ahead.and_then(|one| Some((one.path, one.found?)))
        else {
            return false;
        };
        let asked = ASKED.fetch_add(1, Ordering::AcqRel) + 1;
        flyout.asked = asked;
        flyout.found(asked, 0, Ok(found));
        flyout.summed(&path, inside);
        true
    }

    fn read_folder(&mut self, from: usize) {
        let Some(flyout) = &mut self.desk.flyout else {
            return;
        };
        let asked = ASKED.fetch_add(1, Ordering::AcqRel) + 1;
        flyout.asked = asked;
        if from == 0 && flyout.files.is_empty() {
            flyout.state = State::Loading;
        }
        flyout.more = false;
        let (path, query) = (flyout.path().to_string(), flyout.query.trim().to_string());
        let order = flyout.order;
        std::thread::spawn(move || {
            if !query.is_empty() {
                // More letters are on their way.
                std::thread::sleep(Duration::from_millis(110));
            }
            if ASKED.load(Ordering::Acquire) != asked {
                return;
            }
            let found = directory::read(Path::new(&path), from, PAGE + 1, &query, order);
            tell(Tell::Known(Known::Files(asked, from, found)));
        });
    }

    fn sum_folder(&self) {
        let Some(path) = self
            .desk
            .flyout
            .as_ref()
            .map(|flyout| flyout.path().to_string())
        else {
            return;
        };
        std::thread::spawn(move || {
            if let Ok(inside) = directory::summary(Path::new(&path)) {
                tell(Tell::Known(Known::Inside(path, inside)));
            }
        });
    }

    /// The end is near and there is more.
    pub(super) fn read_on(&mut self) {
        let near = self.desk.fly.as_ref().is_some_and(Panel::at_end);
        let more = self
            .desk
            .flyout
            .as_ref()
            .filter(|one| one.more && !one.looks);
        if let Some(from) = more.filter(|_| near).map(|flyout| flyout.files.len()) {
            self.read_folder(from);
        }
    }

    // ──────────────────────────── Using it ────────────────────────────

    pub(super) fn flyout_hands(&mut self) {
        let Some(fly) = &mut self.desk.fly else {
            return;
        };
        for used in fly.hear(&self.paint) {
            match used {
                Used::Act(_, act, held) => {
                    if !self.pressed_twice() {
                        self.use_in_flyout(act, held);
                    }
                }
                Used::Menu(None) => {
                    let menu = self.desk.flyout.as_ref().map(|one| match one.folder {
                        true => Menu::Place(one.path().to_string()),
                        false => Menu::Pin(one.id.clone()),
                    });
                    if let Some(menu) = menu {
                        self.open_menu(menu, self.at_pointer(), false);
                    }
                }
                Used::Blank | Used::Nudge(..) | Used::Sized => {}
                Used::Menu(Some(menu)) => {
                    let keys = self.desk.fly.as_ref().is_some_and(Panel::by_keyboard);
                    let anchor = match self.desk.fly.as_ref().and_then(Panel::focus_place) {
                        Some(place) if keys => Anchor::Point(place),
                        _ => self.at_pointer(),
                    };
                    self.open_menu(menu, anchor, keys);
                }
                Used::Wrote(text) => self.wrote_in_flyout(text),
                Used::Entered(held) => self.entered_in_flyout(held),
                Used::Key(key, held) => self.key_in_flyout(key, held),
                Used::Take(at) => self.take_out(at),
                Used::Carry => self.carry(),
                Used::Drop => self.drop_carried(),
                Used::Lost => self.end_carry(),
                Used::Zoom(turned) => {
                    let step = if turned < 0.0 { 1 } else { -1 };
                    let kept = self.desk.flyout.as_mut().and_then(|one| one.step(step));
                    self.keep_view(kept);
                }
                Used::Close => self.back_in_flyout(),
                Used::Away => {
                    let menu = self.desk.menu.as_ref().is_some_and(|menu| menu.shown);
                    if !menu && !self.is_moving() && !self.asks_now() {
                        self.close_flyout();
                    }
                }
            }
        }
    }

    /// The same place again right after going into a folder: a double click, as
    /// in Explorer. What came under it was not meant.
    fn pressed_twice(&self) -> bool {
        let entered = self.desk.flyout.as_ref().and_then(|one| one.entered);
        let keys = self.desk.fly.as_ref().is_some_and(Panel::by_keyboard);
        entered.filter(|_| !keys).is_some_and(|(at, from)| {
            let near = |to: [i32; 2]| (0..2).all(|side| (to[side] - from[side]).abs() < 8);
            at.elapsed() < TWICE && pointer_at().is_some_and(near)
        })
    }

    pub(super) fn use_in_flyout(&mut self, act: Act, held: Held) {
        if self.run_in_flyout(&act) {
            return;
        }
        // The rest is done with it, but for what only opens a menu.
        match act {
            Act::Menu(_) => {}
            Act::Open(id) => {
                if self.go_from_group(&id) {
                    return;
                }
                self.close_flyout();
                let pin = self.any_pin(&id);
                return match pin.filter(|pin| held.shift && pin.kind == "app") {
                    Some(pin) => self.launch(pin, None),
                    None => self.open_pin(&id),
                };
            }
            _ => self.close_flyout(),
        }
        self.run(act, held);
    }

    /// What changes only how it is seen. False when it is something else.
    pub(super) fn run_in_flyout(&mut self, act: &Act) -> bool {
        if let Act::Customize(id) = act {
            let open = self.desk.flyout.as_ref().is_some_and(|one| one.id == *id);
            self.close_menu();
            if !open {
                let at = self.shown.iter().position(|shown| shown.tile.id == *id);
                self.open_flyout(id, self.beside_tile(at), false);
            }
            self.edit_group(false);
            return true;
        }
        let Some(flyout) = &mut self.desk.flyout else {
            return false;
        };
        if let Act::Files(what) = act {
            if flyout.folder {
                self.close_menu();
                self.do_files(what.clone());
                return true;
            }
            return false;
        }
        if let Act::Sort(what) = act {
            return self.sort(what.clone());
        }
        let mut kept = None;
        match act {
            Act::Rename(id) if *id == flyout.id => {
                self.close_menu();
                self.edit_group(true);
                return true;
            }
            Act::View(view) => kept = Some(flyout.see_as(view)),
            Act::Order(order) => {
                kept = Some(flyout.sort(order));
                self.read_folder(0);
            }
            Act::Look if flyout.looks => {
                self.end_edition();
                return true;
            }
            Act::Look => {
                self.edit_group(false);
                return true;
            }
            Act::Unfold(which) => flyout.unfolded.push(which),
            Act::Search => {
                let on = flyout.writing != Writing::Search;
                flyout.writing = if on {
                    Writing::Search
                } else {
                    Writing::Nothing
                };
                if !on && !std::mem::take(&mut flyout.query).is_empty() && flyout.folder {
                    self.read_folder(0);
                }
                self.show_flyout(false);
                if let Some(fly) = self.desk.fly.as_mut().filter(|_| on) {
                    fly.write_in(false);
                }
                return true;
            }
            Act::Enter(path, name) => {
                flyout.entered = pointer_at().map(|at| (Instant::now(), at));
                self.pictures.leave_thumbs();
                let down = self.desk.fly.as_ref().map_or(0.0, |fly| fly.scroll);
                flyout.enter(path.clone(), name.clone(), down);
                self.go_in_folder();
                return true;
            }
            Act::Up(at) => {
                if flyout.up(*at) {
                    self.go_in_folder();
                }
                return true;
            }
            // Out of a folder, to the group it was opened from.
            Act::Open(id) if flyout.home.as_ref().is_some_and(|(home, _)| home == id) => {
                let Some(pin) = self.any_pin(id) else {
                    return false;
                };
                self.close_menu();
                self.turn_to(&pin, None);
                self.show_flyout(false);
                return true;
            }
            Act::More => {
                flyout.state = State::Loading;
                self.read_folder(0);
            }
            Act::Style(id, ..) if flyout.looks && *id == flyout.id => {
                // Chosen where it is seen: it stays, and what was written too.
                self.keep_group_name();
                if let Act::Style(id, key, value) = act.clone() {
                    self.change(|pins| pins::style(pins, &id, key, value));
                }
                return true;
            }
            _ => return false,
        }
        self.close_menu();
        self.keep_view(kept);
        self.show_flyout(false);
        true
    }

    /// Another folder in the same panel. What there was is left as it is until
    /// this one is read, nearly always at once: it is not seen empty between.
    fn go_in_folder(&mut self) {
        self.close_menu();
        self.read_whole();
        self.desk.fly_waits = Some((Instant::now() + READS, false));
        self.wake();
    }

    /// What is in the panel is another pin from now on.
    fn turn_to(&mut self, pin: &PinnedApp, home: Option<(String, String)>) {
        let slim = self.cfg.group_opens == "list" && pin.kind == "group";
        let mut next = Flyout::new(pin, words(native_text::current()), slim);
        next.tall = self.desk.fly.as_ref().map_or(0.0, |fly| fly.sheet.size[1]);
        next.home = home;
        next.entered = pointer_at().map(|at| (Instant::now(), at));
        self.desk.flyout = Some(next);
        self.follow_readings();
    }

    /// A folder of the group that is open: further in, with a way back to it.
    fn go_from_group(&mut self, id: &str) -> bool {
        let Some(group) = self.desk.flyout.as_ref().filter(|one| !one.folder) else {
            return false;
        };
        let home = group.id.clone();
        let (Some(pin), Some(holder)) = (self.any_pin(id), self.any_pin(&home)) else {
            return false;
        };
        if pin.kind != "folder" {
            return false;
        }
        let name = name_of(&holder, words(native_text::current()));
        self.turn_to(&pin, Some((home, name)));
        self.pictures
            .want(&super::tiles::Picture::Of(pin.path.clone()));
        self.go_in_folder();
        true
    }

    /// What is in the folder and of what sort it is, which decides how it is
    /// seen: together, or it would be seen one way and then another.
    fn read_whole(&mut self) {
        let Some(flyout) = &mut self.desk.flyout else {
            return;
        };
        let asked = ASKED.fetch_add(1, Ordering::AcqRel) + 1;
        flyout.asked = asked;
        flyout.state = State::Loading;
        flyout.more = false;
        let (path, order) = (flyout.path().to_string(), flyout.order);
        std::thread::spawn(move || {
            let found = directory::whole(Path::new(&path), PAGE + 1, order);
            if ASKED.load(Ordering::Acquire) == asked {
                tell(Tell::Known(Known::Whole(asked, path, found)));
            }
        });
    }

    fn keep_view(&mut self, kept: Option<(&'static str, serde_json::Value)>) {
        let id = self.desk.flyout.as_ref().map(|flyout| flyout.id.clone());
        if let (Some((key, value)), Some(id)) = (kept, id) {
            self.change(|pins| pins::style(pins, &id, key, value));
        }
    }

    fn wrote_in_flyout(&mut self, text: String) {
        let Some(flyout) = &mut self.desk.flyout else {
            return;
        };
        if matches!(flyout.writing, Writing::Name | Writing::File) || flyout.sorts.is_some() {
            return;
        }
        // A letter with nothing to write it in: something is looked for.
        flyout.looks = false;
        flyout.writing = Writing::Search;
        flyout.query = text;
        if flyout.folder {
            self.read_folder(0);
        }
        if let Some(fly) = &mut self.desk.fly {
            fly.scroll_to(0.0);
        }
        self.show_flyout(false);
    }

    fn entered_in_flyout(&mut self, held: Held) {
        let writing = self.desk.flyout.as_ref().map(|flyout| flyout.writing);
        if writing == Some(Writing::Name) {
            return self.end_edition();
        }
        if writing == Some(Writing::File) {
            return self.call_file();
        }
        // The first of what the search left.
        let first = self.desk.fly.as_ref().and_then(|fly| {
            let at = Flyout::first(&fly.sheet)?;
            fly.sheet.cells[at].act.clone()
        });
        if let Some(act) = first {
            self.use_in_flyout(act, held);
        }
    }

    /// Its name, how it is seen, its colour and its drawing; `writes`: its
    /// name to begin with.
    fn edit_group(&mut self, writes: bool) {
        let Some(flyout) = &mut self.desk.flyout else {
            return;
        };
        (flyout.looks, flyout.writing) = (true, Writing::Name);
        self.show_flyout(false);
        if let Some(fly) = self.desk.fly.as_mut().filter(|_| writes) {
            fly.write_in(true);
        }
    }

    /// Back to what it holds, with all that was chosen.
    fn end_edition(&mut self) {
        self.keep_group_name();
        if let Some(flyout) = &mut self.desk.flyout {
            (flyout.looks, flyout.writing) = (false, Writing::Nothing);
            flyout.unfolded.clear();
        }
        self.show_flyout(false);
    }

    /// What is written of its name, while it is being edited.
    fn keep_group_name(&mut self) {
        let Some(flyout) = &self.desk.flyout else {
            return;
        };
        if flyout.writing != Writing::Name {
            return;
        }
        let id = flyout.id.clone();
        let words = words(native_text::current());
        let was = self
            .any_pin(&id)
            .map(|pin| super::tiles::name_of(&pin, words));
        let written = self.desk.fly.as_mut().and_then(Panel::field);
        let name = written.map(|field| field.text().trim().to_string());
        let name = name.filter(|name| !name.is_empty() && Some(name) != was.as_ref());
        if let Some(name) = name {
            self.change(|pins| {
                if let Some(pin) = pins::find_mut(pins, &id) {
                    pin.name = name;
                }
            });
        }
    }

    /// Escape: out of what is being written first, and then of it all.
    fn back_in_flyout(&mut self) {
        let Some(flyout) = &mut self.desk.flyout else {
            return;
        };
        if flyout.looks {
            return self.end_edition();
        }
        if flyout.sorts.is_some() {
            self.sort(Sort::Leave);
            return;
        }
        if flyout.writing == Writing::File {
            flyout.writing = Writing::Nothing;
        } else if flyout.writing == Writing::Search && !flyout.query.is_empty() {
            flyout.query.clear();
            flyout.writing = Writing::Nothing;
            if flyout.folder {
                self.read_folder(0);
            }
        } else {
            return self.close_flyout();
        }
        self.show_flyout(false);
    }

    fn key_in_flyout(&mut self, key: u16, held: Held) {
        let sorts = self
            .desk
            .flyout
            .as_ref()
            .is_some_and(|one| one.sorts.is_some());
        if sorts {
            if key == VK_BACK.0 {
                self.sort(Sort::Leave);
            }
            return;
        }
        let inside = self.desk.flyout.as_ref().map_or(0, |one| one.trail.len());
        if key == VK_F.0 && held.ctrl {
            self.run_in_flyout(&Act::Search);
        } else if key == VK_Z.0 && held.ctrl {
            self.undo();
        } else if key == VK_F5.0 {
            if self.desk.flyout.as_ref().is_some_and(|one| one.folder) {
                self.read_folder(0);
                self.sum_folder();
            }
        } else if key == VK_V.0 && held.ctrl {
            let folder = self.desk.flyout.as_ref().filter(|one| one.folder);
            if let Some(path) = folder.map(|one| one.path().to_string()) {
                self.do_files(Files::Paste(path));
            }
        } else if (key == VK_C.0 && held.ctrl) || key == VK_F2.0 {
            let Some(Menu::File(path, ..)) = self.desk.fly.as_ref().and_then(Panel::focus_menu)
            else {
                return;
            };
            self.do_files(match key == VK_F2.0 {
                true => Files::Call(path),
                false => Files::Copy(vec![path]),
            });
        } else if key == VK_BACK.0 && inside > 1 {
            self.run_in_flyout(&Act::Up(inside - 2));
        } else if let (true, Some(home)) = (
            key == VK_BACK.0,
            self.desk.flyout.as_ref().and_then(|one| one.home.clone()),
        ) {
            self.run_in_flyout(&Act::Open(home.0));
        }
    }

    // ─────────────────────────── Its files ───────────────────────────

    /// What the menu of a file, or of the folder it is in, does.
    pub(super) fn do_files(&mut self, what: Files) {
        use super::desk::fail;
        let moved = |done: Result<(), String>| {
            let wrong = done.err().map(|error| {
                log::warn!("bar: files were not moved: {error}");
                "files.failed"
            });
            tell(Tell::Known(Known::Moved(None, wrong)));
        };
        match what {
            Files::Copy(paths) => {
                if !crate::win::set_clipboard_files(&paths) {
                    fail("files.failed");
                }
            }
            Files::Paste(into) => {
                self.begins_moving();
                crate::host::spawn(async move { moved(crate::files::paste_into(into).await) });
            }
            Files::ToTable(paths) => {
                let Some(table) = dirs::desktop_dir() else {
                    return fail("files.failed");
                };
                let table = table.to_string_lossy().into_owned();
                self.begins_moving();
                crate::host::spawn(async move {
                    let (all, to) = (paths.clone(), table.clone());
                    let will = crate::util::blocking(move || crate::files::will_be(&all, &to));
                    let will = will.await.ok().flatten();
                    let done = crate::files::move_paths(paths.clone(), table).await;
                    let there = |all: &Vec<[String; 2]>| {
                        let is = |[is, was]: &[String; 2]| {
                            Path::new(is).exists() && !Path::new(was).exists()
                        };
                        all.iter().all(is)
                    };
                    if let Some(all) = will.filter(|all| done.is_ok() && there(all)) {
                        tell_done(Batch::Tabled, &paths, Files::PutBack(all));
                    }
                    moved(done);
                });
            }
            Files::Unbin(paths) => {
                self.begins_moving();
                std::thread::spawn(move || moved(crate::files::unbin(&paths)));
            }
            Files::Unsort(folder) => self.unsort(folder),
            Files::PutBack(all) => {
                self.begins_moving();
                std::thread::spawn(move || moved(crate::files::put_back(&all)));
            }
            Files::CallNear(path, written) => {
                self.begins_moving();
                std::thread::spawn(move || {
                    let done = crate::files::call_near(Path::new(&path), &written);
                    moved(done.map_err(|why| format!("{why:?}")));
                });
            }
            Files::Pin(path) => {
                std::thread::spawn(move || {
                    super::drops::pin_paths(vec![path], super::drops::Goes::Before(None));
                });
            }
            Files::NewFolder(inside) => {
                self.begins_moving();
                let name = words(native_text::current()).get("m.newFolder").to_string();
                std::thread::spawn(move || {
                    let made = crate::files::new_folder(Path::new(&inside), &name);
                    let wrong = made.as_ref().err().map(|error| {
                        log::warn!("bar: a folder was not made: {error}");
                        "files.failed"
                    });
                    let made = made.ok().map(|path| path.to_string_lossy().into_owned());
                    tell(Tell::Known(Known::Moved(made, wrong)));
                });
            }
            Files::Call(path) => self.name_file(path),
            Files::Bin(path, name) => {
                let words = words(native_text::current());
                let file = pins::name_of_file(&path);
                let looks = (Picture::Of(path.clone()), stand(&file, &path, "file"));
                let gone = Act::Trash(vec![path]);
                let gone = Button::new("", words.get("trash.delete"), gone);
                let cancel = Button::new("", words.get("trash.cancel"), Act::Close);
                let note = Note::ask("trash", words.get("files.toBin")).says(name);
                let note = note.with(gone.kind(Kind::Danger)).with(cancel);
                self.say(Note {
                    picture: Some(looks),
                    ..note
                });
            }
        }
    }

    /// Its name is written where a search would be.
    fn name_file(&mut self, path: String) {
        let Some(flyout) = self.desk.flyout.as_mut().filter(|one| one.folder) else {
            return;
        };
        if !std::mem::take(&mut flyout.query).is_empty() {
            self.read_folder(0);
        }
        if let Some(flyout) = &mut self.desk.flyout {
            (flyout.writing, flyout.called) = (Writing::File, path);
        }
        self.show_flyout(false);
        if let Some(fly) = &mut self.desk.fly {
            fly.write_in(true);
        }
    }

    /// The name that was written is the one it has.
    fn call_file(&mut self) {
        use crate::files::{call, Unnamed};
        let written = self.desk.fly.as_mut().and_then(Panel::field);
        let written = written.map(|field| field.text().to_string());
        let Some((flyout, written)) = self.desk.flyout.as_mut().zip(written) else {
            return;
        };
        let path = flyout.called.clone();
        std::thread::spawn(move || {
            let wrong = match call(Path::new(&path), &written) {
                Ok(()) => None,
                Err(Unnamed::Wrong) => Some("files.name"),
                Err(Unnamed::Taken) => {
                    // What can be done about it goes with it.
                    let words = words(native_text::current());
                    let again = Act::Files(Files::Call(path.clone()));
                    let both = Act::Files(Files::CallNear(path, written));
                    let again = Button::new("", words.get("m.callFile"), again);
                    let both = Button::new("", words.get("files.both"), both);
                    let note = Note::failed(words.get("files.exists"));
                    crate::bar::say(note.with(both).with(again));
                    None
                }
                Err(Unnamed::Failed) => Some("files.failed"),
            };
            tell(Tell::Known(Known::Moved(None, wrong)));
        });
        flyout.writing = Writing::Nothing;
        self.begins_moving();
        self.show_flyout(false);
    }

    /// Windows has windows of its own for this: what was open does not leave
    /// because of them.
    pub(super) fn begins_moving(&mut self) {
        let (many, since) = &mut self.desk.moving;
        if *many == 0 {
            *since = Some(Instant::now());
        }
        *many += 1;
    }

    /// Files are being moved, or were just now: that window can be told late.
    fn is_moving(&self) -> bool {
        const LATE: Duration = Duration::from_millis(500);
        let (many, since) = self.desk.moving;
        many > 0 || since.is_some_and(|ended| ended.elapsed() < LATE)
    }

    /// The folder that is open is read again; one that is new waits for a name.
    pub(super) fn files_moved(&mut self, new: Option<String>) {
        // Who waited for a long one may be somewhere else by now.
        const SHORT: Duration = Duration::from_secs(4);
        let (many, since) = &mut self.desk.moving;
        *many = many.saturating_sub(1);
        let short = since.is_some_and(|begun| begun.elapsed() < SHORT);
        if *many == 0 {
            *since = Some(Instant::now());
        }
        if self.desk.flyout.as_ref().is_some_and(|one| one.folder) {
            match self.desk.fly.as_ref().filter(|fly| fly.shown) {
                Some(fly) if short || fly.is_front() => fly.take_keyboard(),
                Some(_) => return self.close_flyout(),
                None => {}
            }
        }
        if self.desk.flyout.as_ref().is_none_or(|one| !one.folder) {
            return;
        }
        self.read_folder(0);
        self.sum_folder();
        if let Some(path) = new {
            self.name_file(path);
        }
    }

    // ───────────────────────── Taken out of it ─────────────────────────

    fn take_out(&mut self, at: usize) {
        let (Some(fly), Some(flyout)) = (&mut self.desk.fly, &self.desk.flyout) else {
            return;
        };
        // The list may have changed since it was taken.
        let Some(id) = fly.sheet.cells.get(at).map(|cell| cell.id.clone()) else {
            return fly.let_go();
        };
        if !flyout.folder {
            self.desk.carried = Some(id);
            return self.carry();
        }
        // A file goes into Explorer or another program: where it is let go
        // decides whether it is copied or moved.
        fly.let_go();
        let window = fly.window().0 as isize;
        drag_out(window, vec![id]);
        self.run_in_flyout(&Act::More);
    }

    /// The tile the member would go before or into, while it is on the bar.
    fn over_bar(&self) -> Option<(Option<usize>, bool)> {
        let [x, y] = self.on_bar()?;
        let [w, h] = [self.bar[2], self.bar[3]].map(|side| side / self.scale);
        if !(-12.0..w + 12.0).contains(&x) || !(-12.0..h + 12.0).contains(&y) {
            return None;
        }
        let along = self.scroll + if self.vertical() { y } else { x };
        let into = self.shown.iter().position(|shown| {
            let part = (along - shown.place.at) / shown.place.length.max(1.0);
            let group = self.any_pin(&shown.tile.id);
            (0.2..0.8).contains(&part) && group.is_some_and(|pin| pin.kind == "group")
        });
        if into.is_some() {
            return Some((into, true));
        }
        let before = self
            .shown
            .iter()
            .position(|shown| along < shown.place.at + shown.place.length / 2.0);
        Some((before, false))
    }

    /// The member follows the hand.
    fn carry(&mut self) {
        let Some(pin) = self.desk.carried.as_ref().and_then(|id| self.any_pin(id)) else {
            return;
        };
        let bar = self.over_bar();
        self.light(bar.and_then(|(at, into)| at.filter(|_| into)));
        if let Some(fly) = &mut self.desk.fly {
            let at = fly.pointer().filter(|_| fly.over_it());
            fly.mark = at.and_then(|at| mark(&fly.sheet, before(&fly.sheet, at, fly.scroll)));
            fly.touch();
        }
        let words = words(native_text::current());
        let on_fly = self.desk.fly.as_ref().is_some_and(|fly| fly.over_it());
        let name = if on_fly || bar.is_some() {
            name_of(&pin, words)
        } else {
            words.get("group.takeOut").into()
        };
        let of = self.pictures.get(&super::tiles::picture(&pin));
        self.show_name_at_pointer(&name, of.as_deref());
        self.wake();
    }

    fn drop_carried(&mut self) {
        let carried = self.desk.carried.take();
        let group = self.desk.flyout.as_ref().map(|flyout| flyout.id.clone());
        let on_fly = self.desk.fly.as_ref().and_then(|fly| {
            let at = fly.pointer().filter(|_| fly.over_it())?;
            Some(before(&fly.sheet, at, fly.scroll).map(str::to_string))
        });
        let bar = self.over_bar();
        self.end_carry();
        let (Some(id), Some(group)) = (carried, group) else {
            return;
        };
        let tile = |stage: &Self, at: Option<usize>| -> Option<String> {
            at.and_then(|at| stage.shown.get(at))
                .map(|shown| shown.tile.id.clone())
                .filter(|id| !id.is_empty())
        };
        let edit: Edit = match (on_fly, bar) {
            (Some(before), _) => Box::new(move |pins| {
                pins::place(pins, &id, Some(&group), before.as_deref());
            }),
            (None, Some((at, into))) => {
                let at = tile(self, at);
                Box::new(move |pins| {
                    match (at, into) {
                        (Some(at), true) => pins::place(pins, &id, Some(&at), None),
                        (at, _) => pins::place(pins, &id, None, at.as_deref()),
                    };
                })
            }
            (None, None) => Box::new(move |pins| {
                pins::take_out(pins, &id);
            }),
        };
        self.change(edit);
    }

    fn end_carry(&mut self) {
        self.desk.carried = None;
        self.hint.hide();
        self.light(None);
        if let Some(fly) = &mut self.desk.fly {
            fly.mark = None;
            fly.touch();
        }
    }
}
