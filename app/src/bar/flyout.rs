//! A group or a folder, open beside the bar: what is in it, how it is laid
//! out, looked through and changed. Nothing here touches the screen.
use super::cards::{Card, Style};
use super::field::Field;
use super::hunt::plain;
use super::menu::hub_size;
use super::sheet::{Act, Cell, Kind, Look, Menu, Sheet};
use super::tiles::{colour_of, glyph_of, name_of, picture, stand, Open, Picture};
use super::words::{library, Now, Words};
use crate::colour;
use crate::config::PinnedApp;
use crate::directory::{DirItem, Summary};
use serde_json::{json, Value};

pub(crate) const WIDE: f32 = 432.0;
const PAD: f32 = 12.0;
const INNER: f32 = WIDE - PAD * 2.0;
const GAP: f32 = 2.0;
/// From here on, looking for something takes longer than typing it.
const SEARCH_FROM: usize = 17;
/// How much of a folder is asked for at a time.
pub(crate) const PAGE: usize = 160;
pub(crate) const GROUP_VIEWS: [&str; 4] = ["list", "small", "medium", "large"];
pub(crate) const FOLDER_VIEWS: [&str; 3] = ["list", "icons", "gallery"];
pub(crate) const ORDERS: [&str; 3] = ["modified", "name", "name-desc"];
/// Booki's own colours, the same the pages offer first (src/palette.js).
pub(crate) const COLOURS: [(&str, &str); 12] = [
    ("Booki", "#dfaa75"),
    ("Mocha Mousse", "#a47864"),
    ("Peach Fuzz", "#ffbe98"),
    ("Living Coral", "#ff6f61"),
    ("Tangerine Tango", "#dd4124"),
    ("Viva Magenta", "#bb2649"),
    ("Radiant Orchid", "#b163a3"),
    ("Very Peri", "#6667ab"),
    ("Classic Blue", "#0f4c81"),
    ("Emerald", "#009473"),
    ("Greenery", "#88b04b"),
    ("Illuminating", "#f5df4d"),
];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum State {
    #[default]
    Loading,
    Here,
    Failed,
}

/// What is being written in it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Writing {
    #[default]
    Nothing,
    Search,
    Name,
}

#[derive(Default)]
pub(crate) struct Flyout {
    pub id: String,
    pub folder: bool,
    /// The folders gone through, as path and name; the last is on show.
    pub trail: Vec<(String, String)>,
    pub query: String,
    pub writing: Writing,
    /// Its colour and its glyph are being chosen.
    pub looks: bool,
    pub files: Vec<DirItem>,
    pub more: bool,
    pub state: State,
    pub inside: Option<Summary>,
    pub view: &'static str,
    /// The person chose the view, and not what is inside.
    chosen: bool,
    pub order: &'static str,
    /// Which question the answer that comes belongs to.
    pub asked: u32,
}

/// What it is laid out from.
pub(crate) struct On<'a> {
    pub words: &'a Words,
    pub open: &'a Open,
    /// Open apps show it, if the person wants.
    pub dots: bool,
    pub unread: &'a std::collections::BTreeMap<String, usize>,
    pub now: Now,
    /// Seconds from here to the time of the world.
    pub offset: i64,
    pub measure: &'a dyn Fn(&str, f32, i32) -> f32,
    pub card: &'a dyn Fn(&PinnedApp) -> Card,
    pub tallest: f32,
}

fn known(all: &[&'static str], one: &str) -> Option<&'static str> {
    all.iter().find(|view| **view == one).copied()
}

/// Files that show themselves, as in Explorer, instead of their icon.
fn shows_itself(name: &str) -> bool {
    let end = name.rsplit('.').next().unwrap_or("").to_lowercase();
    crate::directory::PICTURES.contains(&end.as_str())
}

/// Puts one thing after another, from left to right and down.
struct Flow {
    top: f32,
    x: f32,
    y: f32,
    tall: f32,
}

impl Flow {
    fn new(top: f32) -> Self {
        Self {
            top,
            x: 0.0,
            y: top,
            tall: 0.0,
        }
    }
    fn put(&mut self, w: f32, h: f32) -> [f32; 4] {
        if self.x > 0.0 && self.x + w > INNER + 0.5 {
            self.down();
        }
        let at = [PAD + self.x, self.y, w, h];
        self.x += w + GAP;
        self.tall = self.tall.max(h);
        at
    }
    fn down(&mut self) {
        if self.tall > 0.0 {
            self.y += self.tall + GAP;
        }
        (self.x, self.tall) = (0.0, 0.0);
    }
    fn long(mut self) -> f32 {
        self.down();
        (self.y - self.top - GAP).max(0.0)
    }
}

fn column(count: usize) -> f32 {
    (INNER - GAP * (count as f32 - 1.0)) / count as f32
}

const fn said(size: f32, bold: bool, quiet: bool, middle: bool) -> Look {
    Look::Words {
        size,
        bold,
        quiet,
        middle,
    }
}

impl Flyout {
    pub(crate) fn new(pin: &PinnedApp, words: &Words) -> Self {
        let folder = pin.kind == "folder";
        let style = Style::of(pin);
        let downloads = pin
            .path
            .trim_end_matches(['\\', '/'])
            .to_lowercase()
            .ends_with("downloads");
        // What just arrived is what one goes to the downloads for.
        let usual = if downloads { "modified" } else { "name" };
        let order = known(&ORDERS, style.text("folderOrder")).unwrap_or(usual);
        let view = known(&FOLDER_VIEWS, style.text("folderView")).filter(|_| folder);
        let mut new = Self {
            id: pin.id.clone(),
            folder,
            trail: vec![(pin.path.clone(), name_of(pin, words))],
            order,
            chosen: view.is_some(),
            view: "medium",
            ..Default::default()
        };
        if folder {
            new.view = view.unwrap_or(new.fitting());
        } else {
            new.state = State::Here;
            if pin.children.len() >= SEARCH_FROM {
                new.writing = Writing::Search;
            }
            new.view = known(&GROUP_VIEWS, style.text("groupView")).unwrap_or("medium");
        }
        new
    }

    /// The view that suits what is on show, until one is chosen.
    fn fitting(&self) -> &'static str {
        if self.order == "modified" {
            "list"
        } else {
            "icons"
        }
    }

    pub(crate) fn path(&self) -> &str {
        self.trail.last().map_or("", |(path, _)| path)
    }

    fn begin(&mut self) {
        self.query.clear();
        self.writing = Writing::Nothing;
        self.files.clear();
        self.inside = None;
        self.state = State::Loading;
    }
    pub(crate) fn enter(&mut self, path: String, name: String) {
        self.trail.push((path, name));
        self.begin();
    }
    /// Back to one of the folders gone through.
    pub(crate) fn up(&mut self, at: usize) -> bool {
        if at + 1 >= self.trail.len() {
            return false;
        }
        self.trail.truncate(at + 1);
        self.begin();
        true
    }

    /// The answer to what was asked.
    pub(crate) fn found(&mut self, asked: u32, from: usize, found: Result<Vec<DirItem>, String>) {
        if asked != self.asked {
            return;
        }
        match found {
            Ok(mut files) => {
                self.more = files.len() > PAGE;
                files.truncate(PAGE);
                self.files.truncate(from);
                self.files.append(&mut files);
                self.state = State::Here;
            }
            Err(_) => self.state = State::Failed,
        }
    }

    pub(crate) fn summed(&mut self, path: &str, inside: Summary) {
        if path != self.path() {
            return;
        }
        if !self.chosen {
            // A folder of photos is seen as one.
            let photos = inside.pictures >= 4
                && inside.pictures * 10 >= inside.files * 6
                && inside.folders < inside.pictures;
            self.view = if photos { "gallery" } else { self.fitting() };
        }
        self.inside = Some(inside);
    }

    fn views(&self) -> &'static [&'static str] {
        if self.folder {
            &FOLDER_VIEWS
        } else {
            &GROUP_VIEWS
        }
    }
    /// What to keep of it, by its key in the pin's style.
    pub(crate) fn see_as(&mut self, view: &'static str) -> (&'static str, Value) {
        self.view = view;
        self.chosen = true;
        let key = if self.folder {
            "folderView"
        } else {
            "groupView"
        };
        (key, json!(view))
    }
    /// The next one, bigger or smaller.
    pub(crate) fn step(&mut self, by: isize) -> Option<(&'static str, Value)> {
        let all = self.views();
        let now = all.iter().position(|view| *view == self.view)? as isize;
        let next = all[(now + by).clamp(0, all.len() as isize - 1) as usize];
        (next != self.view).then(|| self.see_as(next))
    }
    pub(crate) fn sort(&mut self, order: &'static str) -> (&'static str, Value) {
        self.order = order;
        if !self.chosen && self.view != "gallery" {
            self.view = self.fitting();
        }
        ("folderOrder", json!(order))
    }

    /// The members the search leaves.
    pub(crate) fn members<'a>(&self, pin: &'a PinnedApp, words: &Words) -> Vec<&'a PinnedApp> {
        let query = plain(self.query.trim());
        pin.children
            .iter()
            .filter(|child| {
                let file = super::pins::name_of_file(&child.path);
                query.is_empty()
                    || plain(&format!("{} {file}", name_of(child, words))).contains(&query)
            })
            .collect()
    }

    /// What Return opens after a search: the first of what is left.
    pub(crate) fn first(sheet: &Sheet) -> Option<usize> {
        sheet
            .cells
            .iter()
            .position(|cell| !cell.fixed && cell.act.is_some())
    }

    pub(crate) fn sheet(&self, pin: &PinnedApp, on: &On) -> Sheet {
        let words = on.words;
        let mut cells = Vec::new();
        let mut field = None;
        let mut hint = String::new();
        let inside = self.trail.len() > 1;

        // Its face, its name and how much it holds.
        let mut x = PAD;
        if inside {
            let at = [PAD - 4.0, 16.0, 30.0, 32.0];
            let back = Cell::new(at, Look::Icon("chevron-left"), words.get("next.backFolder"));
            cells.push(back.does(Act::Up(self.trail.len() - 2)).stays());
            x += 28.0;
        }
        let face = [x + 2.0, 13.0, 38.0, 38.0];
        let look = if self.folder {
            let path = self.path();
            Look::Face(Picture::Of(path.into()), stand("", path, "folder"))
        } else {
            let minis = pin.children.iter().filter(|child| child.kind != "widget");
            let mini = |child: &PinnedApp| {
                let stand = stand(&child.name, &child.path, &child.kind);
                (picture(child), stand)
            };
            Look::Badge {
                glyph: glyph_of(pin),
                colour: colour_of(pin),
                minis: minis.take(4).map(mini).collect(),
            }
        };
        let mut badge = Cell::new(face, look, words.get("refine.customizeGroup")).stays();
        if !self.folder {
            badge = badge.does(Act::Look);
        }
        cells.push(badge);
        x += 52.0;

        let mut tools: Vec<(&'static str, &str, Act)> = Vec::new();
        let name = if self.folder {
            self.trail.last().map(|(_, name)| name.clone())
        } else {
            Some(name_of(pin, words))
        }
        .unwrap_or_default();
        let looks_for = if self.folder {
            "integral.searchFolder"
        } else {
            "refine.searchGroup"
        };
        tools.push(("search", looks_for, Act::Search));
        let views = Act::Menu(Menu::Views);
        if self.folder {
            tools.push(("sliders", "folder.look", views));
            let explorer = Act::Launch(self.path().into(), Vec::new());
            tools.push(("external", "stack.openExplorer", explorer));
        } else {
            tools.push(("grid", "refine.groupView", views));
            let several = |pin: &&PinnedApp| matches!(pin.kind.as_str(), "app" | "folder");
            if pin.children.iter().filter(several).count() > 1 {
                tools.push(("play", "group.openAll", Act::OpenAll(self.id.clone())));
            }
            tools.push((
                "plus",
                "apps.addToFolder",
                Act::Menu(Menu::Add(self.id.clone())),
            ));
        }
        if self.looks {
            // Out of choosing how it looks, and not out of the group.
            tools = vec![("x", "w.done", Act::Look)];
        } else {
            tools.push(("x", "stack.close", Act::Close));
        }
        let mut end = WIDE - 8.0;
        for (glyph, says, act) in tools.into_iter().rev() {
            end -= 34.0;
            let at = [end, 16.0, 32.0, 32.0];
            let on = matches!(act, Act::Search).then_some(self.writing == Writing::Search);
            let mut tool = Cell::new(at, Look::Icon(glyph), words.get(says));
            tool.on = on;
            cells.push(tool.does(act).stays());
        }
        let room = end - x - 6.0;
        let count = if self.folder {
            self.inside
                .as_ref()
                .map(|inside| inside.files + inside.folders)
        } else {
            Some(pin.children.len())
        };
        let count = count.map(|count| words.with("library.groupItems", "n", &count.to_string()));
        if self.writing == Writing::Name {
            let at = [x - 6.0, 16.0, room + 2.0, 32.0];
            cells.push(Cell::new(at, Look::Field, words.get("refine.name")).stays());
            field = Some(Field::new(&name, 80));
        } else {
            let mut title = Cell::new(
                [x, 11.0, room, 24.0],
                said(16.0, true, false, false),
                &*name,
            );
            if !self.folder {
                title = title.does(Act::Rename(self.id.clone()));
            }
            cells.push(title.stays());
            let below = [x, 34.0, room, 17.0];
            let count = Cell::new(
                below,
                said(12.0, false, true, false),
                count.unwrap_or_default(),
            );
            cells.push(count.stays());
        }
        let mut y = 64.0;

        // Where one is, to go back anywhere of it.
        if inside {
            let wide = |name: &str| ((on.measure)(name, 12.0, 400) + 16.0).min(160.0);
            let mut from = self.trail.len();
            let mut long = 0.0;
            while from > 0 && (long == 0.0 || long + wide(&self.trail[from - 1].1) < INNER - 14.0) {
                from -= 1;
                long += wide(&self.trail[from].1) + 14.0;
            }
            let mut x = PAD - 4.0;
            for (at, (_, name)) in self.trail.iter().enumerate().skip(from) {
                let place = [x, y - 2.0, wide(name), 26.0];
                let last = at + 1 == self.trail.len();
                let crumb = Cell::new(place, Look::Crumb(last), name.as_str()).stays();
                cells.push(if last { crumb } else { crumb.does(Act::Up(at)) });
                x += wide(name);
                if !last {
                    let mark = [x, y + 5.0, 12.0, 12.0];
                    let glyph = Look::Mark("chevron-right", Kind::Quiet);
                    cells.push(Cell::new(mark, glyph, "").stays());
                    x += 14.0;
                }
            }
            y += 30.0;
        }
        if self.writing == Writing::Search {
            let at = [PAD, y, INNER, 32.0];
            cells.push(Cell::new(at, Look::Field, words.get(looks_for)).stays());
            field = Some(Field::new(&self.query, 256));
            hint = words.get(looks_for).into();
            y += 40.0;
        }

        let top = y;
        let mut flow = Flow::new(top);
        if self.looks {
            self.look_cells(pin, words, &mut flow, &mut cells);
        } else if self.folder {
            self.file_cells(on, &mut flow, &mut cells);
        } else {
            self.member_cells(pin, on, &mut flow, &mut cells);
        }
        let long = flow.long().max(44.0);
        let tall = (top + long + PAD).min(on.tallest.min(460.0));
        let colour = (!self.folder).then(|| colour_of(pin)).flatten();
        Sheet {
            title: name,
            size: [WIDE, tall.ceil()],
            cells,
            view: [top, tall.ceil() - top - PAD + 4.0],
            long: long + 4.0,
            field,
            hint,
            tint: colour,
            letters: false,
        }
    }

    /// Nothing in it at all: she sleeps over the words.
    fn asleep(cells: &mut Vec<Cell>, flow: &mut Flow) {
        let [x, y, wide, _] = flow.put(INNER, 54.0);
        let bed = [x + (wide - 64.0) / 2.0, y, 64.0, 64.0];
        cells.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
    }

    fn says(cells: &mut Vec<Cell>, flow: &mut Flow, text: &str) {
        let at = flow.put(INNER, 44.0);
        cells.push(Cell::new(at, said(12.5, false, true, true), text));
    }

    fn member_cells(&self, pin: &PinnedApp, on: &On, flow: &mut Flow, cells: &mut Vec<Cell>) {
        let words = on.words;
        let members = self.members(pin, words);
        if members.is_empty() {
            let empty = pin.children.is_empty();
            let says = if empty {
                "stack.emptyGroup"
            } else {
                "refine.noMatches"
            };
            if empty {
                Self::asleep(cells, flow);
            }
            return Self::says(cells, flow, words.get(says));
        }
        let (columns, icon, tall) = match self.view {
            "small" => (5, 32.0, 90.0),
            "large" => (3, 64.0, 122.0),
            "list" => (1, 26.0, 40.0),
            _ => (4, 48.0, 106.0),
        };
        for child in members {
            let name = name_of(child, words);
            let menu = Menu::Pin(child.id.clone());
            let cell = if child.kind == "widget" {
                let wide = match hub_size(child) {
                    "wide" => INNER,
                    "small" => column(4),
                    _ => column(2),
                };
                let mut at = flow.put(wide, 92.0);
                at[3] -= 4.0;
                let card = Box::new((on.card)(child));
                let label = if child.name.is_empty() {
                    name.clone()
                } else {
                    child.name.clone()
                };
                Cell::new(at, Look::Widget(card), name).says(label)
            } else {
                let look = Look::Tile {
                    picture: picture(child),
                    stand: stand(&name, &child.path, &child.kind),
                    icon,
                    beside: self.view == "list",
                    dots: on.dots && !on.open.of(child).is_empty(),
                    count: super::tiles::count_of(child, on.unread),
                };
                Cell::new(flow.put(column(columns), tall), look, name)
            };
            cells.push(
                cell.does(Act::Open(child.id.clone()))
                    .menu(menu)
                    .of(&*child.id),
            );
        }
    }

    fn file_cells(&self, on: &On, flow: &mut Flow, cells: &mut Vec<Cell>) {
        let words = on.words;
        match self.state {
            State::Loading if self.files.is_empty() => {
                return Self::says(cells, flow, words.get("overhaul.loading"));
            }
            State::Failed => {
                Self::says(cells, flow, words.get("overhaul.failed"));
                let at = flow.put(INNER, 32.0);
                let look = Look::Button {
                    glyph: "refresh",
                    kind: Kind::Plain,
                };
                let again = Cell::new([INNER / 2.0 - 70.0, at[1], 164.0, 32.0], look, "");
                let again = Cell {
                    name: words.get("apps.refresh").into(),
                    ..again
                };
                cells.push(again.does(Act::More));
                return;
            }
            _ if self.files.is_empty() => {
                let says = if self.query.trim().is_empty() {
                    "stack.empty"
                } else {
                    "integral.noFolderMatches"
                };
                if says == "stack.empty" {
                    Self::asleep(cells, flow);
                }
                return Self::says(cells, flow, words.get(says));
            }
            _ => {}
        }
        let now = on.now.ms / 1000 + on.offset;
        let mut section = "";
        for file in &self.files {
            let itself = !file.is_dir && shows_itself(&file.name);
            let modified = file.modified.map_or(0, |at| at as i64 + on.offset);
            let picture = if itself {
                Picture::Thumb(file.path.clone(), self.view == "gallery")
            } else {
                Picture::Of(file.path.clone())
            };
            let kind = if file.is_dir { "folder" } else { "file" };
            let stand = stand(&file.name, &file.path, kind);
            let tile = |icon: f32, beside: bool| Look::Tile {
                picture: picture.clone(),
                stand: stand.clone(),
                icon,
                beside,
                dots: false,
                count: 0,
            };
            let mut detail = String::new();
            let (at, look) = match self.view {
                "gallery" if itself => {
                    let side = (INNER - 12.0) / 3.0;
                    let mut at = flow.put(side, 104.0);
                    // More air between photos than between icons.
                    at[0] += (at[0] - PAD) / (side + GAP) * 4.0;
                    at[3] -= 4.0;
                    (at, Look::Photo(picture.clone(), stand.clone()))
                }
                "gallery" => {
                    let side = (INNER - 12.0) / 3.0;
                    let mut at = flow.put(side, 104.0);
                    at[0] += (at[0] - PAD) / (side + GAP) * 4.0;
                    (at, tile(48.0, false))
                }
                "list" => {
                    let when = when(modified, now);
                    if self.order == "modified" && modified > 0 && when != section {
                        flow.down();
                        let at = flow.put(INNER, 26.0);
                        let name = words.get(&format!("folder.when.{when}"));
                        cells.push(Cell::new(at, Look::Label, name));
                        flow.down();
                        section = when;
                    }
                    let size = file.size.filter(|_| !file.is_dir);
                    let size = size.map(|size| words.size(size)).unwrap_or_default();
                    let date = words.moment(modified, now);
                    let parts = [date, size];
                    let parts: Vec<_> = parts.into_iter().filter(|one| !one.is_empty()).collect();
                    detail = parts.join(" · ");
                    (flow.put(INNER, 40.0), tile(26.0, true))
                }
                _ => (flow.put(column(4), 106.0), tile(48.0, false)),
            };
            let act = if file.is_dir {
                Act::Enter(file.path.clone(), file.name.clone())
            } else {
                Act::Launch(file.path.clone(), Vec::new())
            };
            let menu = Menu::File(file.path.clone(), file.name.clone(), file.is_dir);
            let cell = Cell::new(at, look, file.name.as_str()).says(detail);
            cells.push(cell.does(act).menu(menu).of(file.path.as_str()));
        }
    }

    /// The colour and the glyph of a group, chosen where they are seen.
    fn look_cells(&self, pin: &PinnedApp, words: &Words, flow: &mut Flow, cells: &mut Vec<Cell>) {
        let style = Style::of(pin);
        let set = |key: &'static str, value: Value| Act::Style(self.id.clone(), key, value);
        let label = |flow: &mut Flow, cells: &mut Vec<Cell>, key: &str| {
            flow.down();
            let at = flow.put(INNER, 24.0);
            cells.push(Cell::new(at, Look::Label, words.get(key)));
            flow.down();
        };
        label(flow, cells, "group.color");
        let now = style.text("color").to_lowercase();
        let auto = Cell::new(
            flow.put(30.0, 30.0),
            Look::Icon("x"),
            words.get("group.auto"),
        );
        let auto = auto.does(set("color", Value::Null));
        cells.push(auto.chosen(now.is_empty()));
        for (name, hex) in COLOURS {
            let colour = colour::parse(hex).unwrap_or_default();
            // Thirteen in a row: they fit with less air than the rest.
            let at = flow.put(27.0, 30.0);
            let one = Cell::new(at, Look::Swatch(colour), name).does(set("color", json!(hex)));
            cells.push(one.chosen(now == hex));
        }
        label(flow, cells, "group.icon");
        let now = style.text("glyph");
        let side = column(9);
        let auto = Cell::new(
            flow.put(side, 40.0),
            Look::Icon("grid"),
            words.get("group.auto"),
        );
        let auto = auto.does(set("glyph", Value::Null));
        cells.push(auto.chosen(now.is_empty()));
        for glyph in library() {
            let name = glyph.trim_start_matches("lib:");
            let one = Cell::new(flow.put(side, 40.0), Look::Icon(glyph), name);
            let one = one.does(set("glyph", json!(name)));
            cells.push(one.chosen(now == name));
        }
        flow.down();
        let done = Look::Button {
            glyph: "check",
            kind: Kind::Primary,
        };
        let at = flow.put(INNER, 34.0);
        let done = Cell::new(
            [at[0] + INNER - 110.0, at[1], 110.0, 32.0],
            done,
            words.get("w.done"),
        );
        cells.push(done.does(Act::Look));
    }
}

/// The heading a file goes under when the newest come first. Both are in the
/// PC's own time.
fn when(modified: i64, now: i64) -> &'static str {
    const DAY: i64 = 86_400;
    let today = now - now.rem_euclid(DAY);
    match modified {
        at if at >= today => "today",
        at if at >= today - DAY => "yesterday",
        at if at >= today - 6 * DAY => "week",
        at if at >= today - 30 * DAY => "month",
        _ => "older",
    }
}

/// Where a member is let go inside its group: the one it goes before, or None
/// for the end.
pub(crate) fn before(sheet: &Sheet, [px, py]: [f32; 2], scroll: f32) -> Option<&str> {
    let py = py + scroll;
    sheet
        .cells
        .iter()
        .filter(|cell| !cell.id.is_empty())
        .find(|cell| {
            let [x, y, w, h] = cell.at;
            py < y + h && (py < y || px < x + w / 2.0)
        })
        .map(|cell| cell.id.as_str())
}

/// The line that shows where it would go.
pub(crate) fn mark(sheet: &Sheet, before: Option<&str>) -> Option<[f32; 4]> {
    let all = || sheet.cells.iter().filter(|cell| !cell.id.is_empty());
    let list = |w: f32| w > INNER - 1.0;
    Some(match before {
        Some(id) => {
            let [x, y, w, h] = all().find(|cell| cell.id == id)?.at;
            if list(w) {
                [x, y - 3.0, w, 2.0]
            } else {
                [x - 3.0, y, 2.0, h]
            }
        }
        None => {
            let [x, y, w, h] = all().next_back()?.at;
            if list(w) {
                [x, y + h + 1.0, w, 2.0]
            } else {
                [x + w + 1.0, y, 2.0, h]
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;

    fn pin(value: Value) -> PinnedApp {
        serde_json::from_value(value).unwrap()
    }
    fn sheet(flyout: &Flyout, pin: &PinnedApp) -> Sheet {
        let open = Open::default();
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.5;
        let seen = super::super::cards::Readings::default();
        let sight = super::super::cards::Sight {
            now: NOW,
            words: words("en"),
            seen: &seen,
            turn: 0,
            ignored: &[],
            player: None,
        };
        let on = On {
            words: words("en"),
            open: &open,
            dots: true,
            unread: &[("b".to_string(), 3)].into(),
            now: NOW,
            offset: 0,
            measure: &measure,
            card: &|pin| super::super::cards::card(pin, &sight),
            tallest: 600.0,
        };
        flyout.sheet(pin, &on)
    }
    fn group() -> PinnedApp {
        pin(
            json!({ "id": "g", "kind": "group", "name": "Tools", "children": [
            { "id": "a", "name": "Música", "path": "C:\\a.exe" }, { "id": "b", "name": "Notes", "path": "C:\\b.exe" },
            { "id": "w", "kind": "widget", "widget": "clock" }, { "id": "c", "name": "Paint", "path": "C:\\mspaint.exe" } ] }),
        )
    }
    fn ids(sheet: &Sheet) -> Vec<&str> {
        let ids = sheet.cells.iter().map(|cell| cell.id.as_str());
        ids.filter(|id| !id.is_empty()).collect()
    }

    #[test]
    fn a_group_is_laid_out_and_looked_through() {
        let group = group();
        let mut flyout = Flyout::new(&group, words("en"));
        let all = sheet(&flyout, &group);
        assert_eq!(ids(&all), ["a", "b", "w", "c"]);
        let waits = |id: &str| {
            let cell = all.cells.iter().find(|cell| cell.id == id).unwrap();
            matches!(cell.look, Look::Tile { count: 3, .. })
        };
        assert!(waits("b") && !waits("a"));
        assert_eq!(all.size[0], WIDE);
        for (at, cell) in all.cells.iter().enumerate() {
            let [x, _, w, _] = cell.at;
            assert!(x >= 0.0 && x + w <= WIDE, "{at}: {cell:?}");
        }
        flyout.writing = Writing::Search;
        flyout.query = "MUSICA".into();
        assert_eq!(ids(&sheet(&flyout, &group)), ["a"], "marks do not matter");
        flyout.query = "mspaint".into();
        let found = sheet(&flyout, &group);
        assert_eq!(ids(&found), ["c"], "nor the name it was given");
        assert_eq!(found.cells[Flyout::first(&found).unwrap()].id, "c");
        flyout.query = "zzz".into();
        assert!(Flyout::first(&sheet(&flyout, &group)).is_none());
    }

    #[test]
    fn a_member_is_let_go_before_another() {
        let group = group();
        let mut flyout = Flyout::new(&group, words("en"));
        flyout.view = "list";
        let list = sheet(&flyout, &group);
        let place = |id: &str| list.cells.iter().find(|cell| cell.id == id).unwrap().at;
        let [x, y, ..] = place("b");
        assert_eq!(before(&list, [x + 10.0, y + 10.0], 0.0), Some("b"));
        assert_eq!(before(&list, [x + 10.0, 5000.0], 0.0), None);
        assert_eq!(mark(&list, Some("b")).unwrap()[1], y - 3.0);
        assert!(mark(&list, None).unwrap()[1] > place("c")[1]);
    }

    #[test]
    fn a_folder_is_gone_through_and_shown_as_it_suits() {
        let folder =
            pin(json!({ "id": "f", "kind": "folder", "name": "Docs", "path": "C:\\Docs" }));
        let mut flyout = Flyout::new(&folder, words("en"));
        assert_eq!((flyout.view, flyout.order), ("icons", "name"));
        let file = |name: &str, dir: bool, modified: u64| DirItem {
            name: name.into(),
            path: format!("C:\\Docs\\{name}"),
            is_dir: dir,
            modified: Some(modified),
            size: Some(2_400_000),
            came: None,
        };
        let now = NOW.ms as u64 / 1000;
        let files = vec![
            file("New", true, now),
            file("a.jpg", false, now - 90 * 86_400),
        ];
        flyout.found(7, 0, Ok(files.clone()));
        assert!(flyout.files.is_empty(), "it was not asked for");
        flyout.found(0, 0, Ok(files));
        flyout.see_as("list");
        flyout.sort("modified");
        let list = sheet(&flyout, &folder);
        let labels: Vec<_> = list
            .cells
            .iter()
            .filter(|cell| cell.look == Look::Label)
            .map(|cell| cell.name.as_str())
            .collect();
        assert_eq!(labels, ["Today", "Earlier"]);
        let photo = list
            .cells
            .iter()
            .find(|cell| cell.id.ends_with("a.jpg"))
            .unwrap();
        assert!(photo.detail.ends_with("2.3 MB"), "{}", photo.detail);
        assert!(matches!(
            &photo.look,
            Look::Tile {
                picture: Picture::Thumb(..),
                ..
            }
        ));
        flyout.enter("C:\\Docs\\New".into(), "New".into());
        assert_eq!(flyout.state, State::Loading);
        assert!(sheet(&flyout, &folder)
            .cells
            .iter()
            .any(|cell| cell.act == Some(Act::Up(0))));
        assert!(flyout.up(0) && !flyout.up(0));
        assert_eq!(flyout.path(), "C:\\Docs");
    }

    #[test]
    fn photos_are_a_gallery_unless_something_else_was_chosen() {
        let folder = pin(json!({ "id": "f", "kind": "folder", "path": "C:\\Pics" }));
        let mut flyout = Flyout::new(&folder, words("en"));
        let photos = || Summary {
            folders: 1,
            files: 10,
            pictures: 8,
        };
        flyout.summed("C:\\Other", photos());
        assert_eq!(flyout.view, "icons");
        flyout.summed("C:\\Pics", photos());
        assert_eq!(flyout.view, "gallery");
        assert_eq!(flyout.step(1), None);
        assert_eq!(flyout.step(-1), Some(("folderView", json!("icons"))));
        flyout.summed("C:\\Pics", photos());
        assert_eq!(flyout.view, "icons");
    }

    #[test]
    fn its_colour_and_its_glyph_are_chosen_in_it() {
        let group = group();
        let mut flyout = Flyout::new(&group, words("en"));
        flyout.looks = true;
        let look = sheet(&flyout, &group);
        let on = look
            .cells
            .iter()
            .filter(|cell| cell.on == Some(true))
            .count();
        assert_eq!(on, 2, "both by themselves");
        // Its cross leaves this, and not the group.
        assert!(look.cells.iter().all(|cell| cell.act != Some(Act::Close)));
        let ways = look.cells.iter().filter(|cell| cell.act == Some(Act::Look));
        assert!(ways.count() >= 2, "the cross, and what says it is done");
        let glyphs = look
            .cells
            .iter()
            .filter(|cell| matches!(cell.look, Look::Icon(name) if name.starts_with("lib:")));
        assert_eq!(glyphs.count(), 36);
        let rows: Vec<_> = look
            .cells
            .iter()
            .filter(|cell| matches!(cell.look, Look::Swatch(_)))
            .map(|cell| cell.at[1])
            .collect();
        assert!(rows.iter().all(|y| *y == rows[0]), "one row of colours");
    }
}
