//! Files and links that are let go on the bar: opened with an app, moved into
//! a folder, thrown away, kept in a group or pinned where the gap shows.
use super::desk::{fail, keep, text};
use super::hands::Held;
use super::notes::{Button, Note};
use super::pins;
use super::screen::{tell, Stage, Tell};
use super::sheet::{Act, Kind};
use super::tiles::name_of;
use super::words::words;
use crate::config::PinnedApp;
use crate::host::{block_on, spawn};
use crate::{native_text, win};
use std::time::Instant;

/// Where files would land.
#[derive(Clone, PartialEq, Debug)]
enum Spot {
    On(usize),
    /// Before this tile, or after them all.
    Gap(usize),
}

impl Stage {
    /// The middle of a tile that takes them, or a gap between two.
    fn drop_spot(&self) -> Spot {
        let end = self.shown.len();
        let Some([x, y]) = self.on_bar() else {
            return Spot::Gap(end);
        };
        let [along, across] = if self.vertical() { [y, x] } else { [x, y] };
        let along = along + self.scroll;
        for (at, shown) in self.shown.iter().enumerate() {
            let part = (along - shown.place.at) / shown.place.length.max(1.0);
            if !(0.0..1.0).contains(&part) {
                continue;
            }
            let pin = pins::find(&self.cfg.pinned, &shown.tile.id);
            let kind = pin.map_or("", |pin| pin.kind.as_str());
            let collects = pin.is_some_and(|pin| pin.widget.as_deref() == Some("collector"));
            // A group takes most of its tile, and all of it across.
            let (margin, side) = match kind {
                "group" => (0.16, 0.0),
                "app" | "folder" | "trash" => (0.24, 0.24),
                _ if collects => (0.0, 0.0),
                _ => break,
            };
            let deep = across / self.layout.depth.max(1.0);
            let inside = |part: f32, margin: f32| part > margin && part < 1.0 - margin;
            if inside(part, margin) && (side == 0.0 || inside(deep, side)) {
                return Spot::On(at);
            }
            break;
        }
        let before =
            |shown: &super::screen::Shown| along < shown.place.at + shown.place.length / 2.0;
        Spot::Gap(self.shown.iter().position(before).unwrap_or(end))
    }

    fn drop_pin(&self, spot: &Spot) -> Option<PinnedApp> {
        match spot {
            Spot::On(at) => self.any_pin(&self.shown.get(*at)?.tile.id),
            Spot::Gap(_) => None,
        }
    }

    fn is_blip(&self, pin: &PinnedApp) -> bool {
        let named = pin.name.trim().eq_ignore_ascii_case("blip")
            || pins::name_of_file(&pin.path).eq_ignore_ascii_case("blip");
        self.desk.blip && pin.kind == "app" && named
    }

    /// Let go on this app, they make a group with it.
    fn joins_with(&self, pin: &PinnedApp) -> bool {
        pin.kind == "app" && !self.is_blip(pin) && pins::goes_together(self.load, pin)
    }

    /// While they are over it: what letting go would do.
    pub(super) fn show_drop(&mut self) {
        let spot = self.drop_spot();
        let (into, gap) = match spot {
            Spot::On(at) => (Some(at), None),
            Spot::Gap(at) => (None, Some(at)),
        };
        self.light(into);
        self.drop_gap = gap;
        let words = words(native_text::current());
        let pin = self.drop_pin(&spot);
        let with = |key: &str| {
            let name = pin.as_ref().map(|pin| name_of(pin, words));
            words.with(key, "name", &name.unwrap_or_default())
        };
        let says = match pin.as_ref().map(|pin| pin.kind.as_str()) {
            Some("app") if pin.as_ref().is_some_and(|pin| self.is_blip(pin)) => {
                words.get("blip.send").into()
            }
            Some("app") if pin.as_ref().is_some_and(|pin| self.joins_with(pin)) => {
                words.get("drag.makeGroup").into()
            }
            Some("app") => with("drop.openWith"),
            Some("folder") => with("drop.moveTo"),
            Some("group") => with("drop.addTo"),
            Some("trash") => words.get("drop.trash").into(),
            Some("widget") => words.get("drop.collect").into(),
            _ => words.get("drop.pin").into(),
        };
        let at = into.or(gap).unwrap_or(0);
        self.show_hint(at.min(self.shown.len().saturating_sub(1)), &says, "");
    }

    /// Files or a link came over the bar, or went.
    pub(super) fn files(&mut self, over: Option<Vec<String>>) {
        self.dropping = over.is_some();
        if let Some(paths) = over {
            self.load = pins::load_of(&paths, is_folder);
            self.close_panels();
            self.look_for_partners();
            let next = self.comings.summon(Instant::now());
            self.follow(next);
            self.wake();
        } else {
            self.drop_gap = None;
            self.light(None);
            self.hint.hide();
            self.comings.done(Instant::now());
        }
        self.see_busy();
    }

    pub(super) fn dropped(&mut self, paths: Vec<String>) {
        self.load = pins::load_of(&paths, is_folder);
        let spot = self.drop_spot();
        let pin = self.drop_pin(&spot);
        self.files(None);
        if paths.is_empty() {
            return;
        }
        let words = words(native_text::current());
        let first = pins::name_of_file(&paths[0]);
        let count = paths.len().to_string();
        let cancel = Button::new("", words.get("trash.cancel"), Act::Close);
        match pin {
            Some(pin) if self.is_blip(&pin) => self.run(Act::Blip(paths, None), Held::default()),
            Some(pin) if self.joins_with(&pin) => {
                std::thread::spawn(move || pin_paths(paths, Goes::With(pin.id)));
            }
            Some(pin) if pin.kind == "app" => {
                self.change(|all| {
                    if let Some(pin) = pins::find_mut(all, &pin.id) {
                        pin.recents.retain(|path| !paths.contains(path));
                        pin.recents.splice(0..0, paths.iter().cloned());
                        pin.recents.truncate(8);
                    }
                });
                for path in paths {
                    // With what it is always opened with.
                    let mut with = pin.clone();
                    with.args.push(path);
                    self.launch(with, None);
                }
            }
            Some(pin) if pin.kind == "folder" => {
                let what = if paths.len() == 1 {
                    format!("«{first}»")
                } else {
                    words.with("move.n", "n", &count)
                };
                let asks = words.with("move.ask", "what", &what);
                let asks = asks.replace("{dest}", &name_of(&pin, words));
                let moves = Button::new("", words.get("move.ok"), Act::Move(paths, pin.path));
                let note = Note::ask("folder", asks).says(words.get("move.sub"));
                self.say(note.with(moves.kind(Kind::Primary)).with(cancel));
            }
            Some(pin) if pin.kind == "trash" => {
                let asks = if paths.len() == 1 {
                    words.with("trash.askOne", "name", &first)
                } else {
                    words.with("trash.ask", "n", &count)
                };
                let gone = Button::new("trash", words.get("trash.delete"), Act::Trash(paths));
                let note = Note::ask("trash", asks).with(gone.kind(Kind::Danger));
                self.say(note.with(cancel));
            }
            Some(pin) if pin.kind == "group" => {
                std::thread::spawn(move || pin_paths(paths, Goes::Into(pin.id)));
            }
            _ => {
                let before = match spot {
                    Spot::Gap(at) => self.shown.get(at).map(|shown| shown.tile.id.clone()),
                    Spot::On(_) => None,
                };
                std::thread::spawn(move || pin_paths(paths, Goes::Before(before)));
            }
        }
    }

    /// A link: the downloads' panel asks what is wanted of it, or it begins at
    /// once when it was let go right on their card.
    pub(super) fn linked(&mut self, url: String) {
        let on = self.drop_pin(&self.drop_spot());
        self.files(None);
        let card = on.filter(|pin| pin.kind == "widget").map(|pin| pin.id);
        self.take_link(&url, card);
    }

    /// What a question about files was answered.
    pub(super) fn move_files(&mut self, act: Act) {
        self.begins_moving();
        spawn(async move {
            match act {
                Act::Move(paths, to) => {
                    if crate::files::move_paths(paths, to).await.is_err() {
                        fail("move.failed");
                    }
                }
                Act::Trash(paths) => {
                    let gone = crate::files::trash_paths(paths.clone()).await;
                    let away = !paths.iter().any(|path| std::path::Path::new(path).exists());
                    if gone.is_ok() && away {
                        let undo = super::sheet::Files::Unbin(paths.clone());
                        super::folders::tell_done(super::notes::Batch::Binned, &paths, undo);
                    } else if gone.is_err() {
                        // Usually Windows' own protection of its folders.
                        let opens = Act::Launch("ms-settings:windowsdefender".into(), Vec::new());
                        let note = Note::failed(text("trash.blocked"));
                        let opens = Button::new("shield", text("trash.blockedOpen"), opens);
                        crate::bar::say(note.with(opens));
                    }
                }
                _ => {}
            }
            tell(Tell::Known(super::desk::Known::Moved(None, None)));
        });
    }
}

fn is_folder(path: &str) -> bool {
    // One on another computer that is off would hold the bar.
    if crate::win::on_network(path) {
        return std::path::Path::new(path).extension().is_none();
    }
    std::path::Path::new(path).is_dir()
}

fn is_bin(path: &str) -> bool {
    let path = path.to_lowercase();
    [
        "645ff040-5081-101b-9f08-00aa002f954e",
        "recyclebinfolder",
        "$recycle.bin",
    ]
    .iter()
    .any(|sign| path.contains(sign))
}

/// Where they are pinned.
pub(crate) enum Goes {
    /// Before this one, or after them all.
    Before(Option<String>),
    Into(String),
    /// In a new group with it.
    With(String),
    /// At the end; one that is there already stays where it is.
    Added(Option<String>),
}

/// Pin them. One that is pinned already is moved there, however it is opened:
/// a shortcut and its program are the same app.
pub(crate) fn pin_paths(paths: Vec<String>, goes: Goes) {
    fn all_paths(pins: &[PinnedApp], into: &mut Vec<String>) {
        for pin in pins {
            into.push(pin.path.clone());
            all_paths(&pin.children, into);
        }
    }
    let mut known = paths.clone();
    all_paths(&crate::config::snapshot().pinned, &mut known);
    known.retain(|path| !path.is_empty());
    let same = block_on(crate::launch::app_identities(known));
    let new: Vec<(String, String, bool)> = paths
        .into_iter()
        .map(|path| {
            // An app of the Start menu has its name apart from its path.
            let named = crate::programs::package_id(&path).and_then(|_| win::shell_name(&path));
            let name = named.unwrap_or_else(|| pins::name_of_file(&path));
            let folder = is_folder(&path);
            (path, name, folder)
        })
        .collect();
    let (bin, unnamed) = (text("trash.name"), text("group.new"));
    let mut before = Vec::new();
    let mut said = None;
    let kept = keep(|all| {
        before.clone_from(all);
        let mut with = match &goes {
            Goes::With(other) => Some(other.clone()),
            _ => None,
        };
        let row = match &goes {
            Goes::Before(before) => before.as_deref(),
            _ => None,
        };
        for (path, name, folder) in new {
            if is_bin(&path) {
                if !all.iter().any(|pin| pin.kind == "trash") {
                    let id = pins::add(all, None, bin, "", "trash");
                    pins::place(all, &id, None, row);
                }
                continue;
            }
            let there = pins::same(all, &path, &same);
            let known = there.is_some();
            let id = there.unwrap_or_else(|| {
                let kind = if folder { "folder" } else { "app" };
                pins::add(all, None, &name, &path, kind)
            });
            match &goes {
                Goes::Before(before) => {
                    pins::place(all, &id, None, before.as_deref());
                }
                Goes::Into(group) => {
                    pins::place(all, &id, Some(group), None);
                }
                Goes::With(_) => {
                    let Some(other) = with.clone().filter(|other| *other != id) else {
                        continue;
                    };
                    if pins::group_of(all, &id).is_some() {
                        pins::take_out(all, &id);
                    }
                    if pins::merge(all, &id, &other, unnamed) {
                        let group = pins::group_of(all, &id);
                        with = group.map(|group| group.id.clone());
                        let name = group.map(|group| group.name.clone()).unwrap_or_default();
                        said = Some(("notice.grouped", name));
                    }
                }
                Goes::Added(group) => {
                    if !known || group.is_some() {
                        pins::place(all, &id, group.as_deref(), None);
                    }
                    let name = pins::find(all, &id).map(|pin| pin.name.clone());
                    said = Some(("notice.added", name.unwrap_or_default()));
                }
            }
        }
    });
    if let (true, Some((key, name))) = (kept, said) {
        let words = words(native_text::current());
        tell(Tell::Changed(words.with(key, "name", &name), before));
    }
}
