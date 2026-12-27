//! A group or a folder, open beside the bar: what is in it, how it is laid
//! out, looked through and changed. Nothing here touches the screen.
use super::cards::{Card, Style};
use super::field::Field;
use super::hunt::plain;
use super::menu::hub_size;
use super::sheet::{Act, Cell, Kind, Look, Menu, Sheet};
use super::tiles::{colour_of, name_of, picture, shows, stand, Open, Picture, Shows};
use super::words::{library, Now, Words};
use crate::colour;
use crate::config::PinnedApp;
use crate::directory::{age, DirItem, Summary};
use serde_json::{json, Value};

pub(crate) const WIDE: f32 = 432.0;
const PAD: f32 = 12.0;
const INNER: f32 = WIDE - PAD * 2.0;
/// A list to slide on is no wider than its names need.
const SLIM: f32 = 236.0;
/// How many colours are seen before asking for all of them; of drawings, one
/// more fits.
const FEW: usize = 7;
/// Drawings that are of use to most, after the one that suits what it holds.
const USUAL: [&str; 8] = [
    "star", "heart", "folder", "music", "gamepad", "chat", "code", "home",
];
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
    /// The name of one of the files of the folder.
    File,
}

#[derive(Default)]
pub(crate) struct Flyout {
    pub id: String,
    pub folder: bool,
    /// The folders gone through, as path and name; the last is on show.
    pub trail: Vec<(String, String)>,
    pub query: String,
    pub writing: Writing,
    /// The file whose name is being written.
    pub called: String,
    /// Its name and how it is seen are being chosen.
    pub looks: bool,
    /// All the colours, or all the drawings, were asked for.
    pub unfolded: Vec<&'static str>,
    /// It is a list, to press the group and let go on an app.
    pub slim: bool,
    pub files: Vec<DirItem>,
    pub more: bool,
    pub state: State,
    pub inside: Option<Summary>,
    pub view: &'static str,
    /// The person chose the view, and not what is inside.
    chosen: bool,
    pub order: &'static str,
    /// The order of the folder it hangs from, and whether the person chose it.
    usual: &'static str,
    ordered: bool,
    /// Whose icon each sort of file wears: a hundred of the same sort have the
    /// same one, which is asked for once.
    faces: std::collections::HashMap<String, String>,
    /// When and where it was gone into: the second press of a double click is
    /// not for what came under it.
    pub entered: Option<(std::time::Instant, [i32; 2])>,
    /// Which question the answer that comes belongs to.
    pub asked: u32,
    /// The group it was opened from, by its pin and its name: the way back.
    pub home: Option<(String, String)>,
    /// How tall it has been: while one goes through it, it does not shrink.
    pub tall: f32,
    /// How far down each of the folders before this one was, and where one is
    /// to be left on coming back to one of them.
    downs: Vec<f32>,
    pub left: Option<f32>,
    /// It is being put in order.
    pub sorts: Option<Box<super::sorting::Sorting>>,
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
    /// How groups are seen, unless one says otherwise.
    pub usual: &'a str,
    /// Why OpenCode cannot be asked about a folder, by its word; empty when it
    /// can.
    pub mute: &'static str,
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
    inner: f32,
    top: f32,
    x: f32,
    y: f32,
    tall: f32,
}

impl Flow {
    fn new(top: f32, inner: f32) -> Self {
        Self {
            inner,
            top,
            x: 0.0,
            y: top,
            tall: 0.0,
        }
    }
    fn put(&mut self, w: f32, h: f32) -> [f32; 4] {
        if self.x > 0.0 && self.x + w > self.inner + 0.5 {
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

fn column(inner: f32, count: usize) -> f32 {
    (inner - GAP * (count as f32 - 1.0)) / count as f32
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
    pub(crate) fn new(pin: &PinnedApp, words: &Words, slim: bool) -> Self {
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
            usual: order,
            ordered: known(&ORDERS, style.text("folderOrder")).is_some(),
            chosen: view.is_some(),
            view: "medium",
            ..Default::default()
        };
        if folder {
            new.view = view.unwrap_or(new.fitting());
        } else {
            new.state = State::Here;
            new.slim = slim;
            if pin.children.len() >= SEARCH_FROM {
                new.writing = Writing::Search;
            }
            new.view = known(&GROUP_VIEWS, style.text("groupView")).unwrap_or("medium");
        }
        new
    }

    /// The view that suits what is on show, until one is chosen. Those inside
    /// are seen as the one they are in.
    fn fitting(&self) -> &'static str {
        if self.usual == "modified" {
            "list"
        } else {
            "icons"
        }
    }

    /// The pin of the dock it hangs from.
    pub(crate) fn root(&self) -> &str {
        self.home.as_ref().map_or(&self.id, |(id, _)| id)
    }
    /// Which page it is: in a folder, each one it was gone into; in a group,
    /// a folder of it, or its edition.
    fn place(&self) -> super::walks::Place {
        let deep = self.trail.len().saturating_sub(1);
        let deep = deep + usize::from(self.home.is_some());
        let deep = deep + usize::from(self.looks) + usize::from(self.sorts.is_some());
        super::walks::Place::new(format!("flyout {}", self.root()), deep as i32)
    }

    /// What it is to show is not known yet.
    pub(crate) fn waits(&self) -> bool {
        match &self.sorts {
            Some(sorting) => sorting.seen.is_none(),
            None => matches!(self.state, State::Loading),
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
        self.sorts = None;
        self.state = State::Loading;
        if !self.ordered {
            // What just arrived is in the downloads, and not in what is in them.
            let first = self.trail.len() == 1;
            self.order = if first { self.usual } else { "name" };
        }
    }
    /// `down`: how far down this one is, to be found so on the way back.
    pub(crate) fn enter(&mut self, path: String, name: String, down: f32) {
        self.trail.push((path, name));
        self.downs.push(down);
        self.left = None;
        self.begin();
    }
    /// Back to one of the folders gone through.
    pub(crate) fn up(&mut self, at: usize) -> bool {
        if at + 1 >= self.trail.len() {
            return false;
        }
        self.trail.truncate(at + 1);
        self.left = self.downs.get(at).copied();
        self.downs.truncate(at);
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
                if from == 0 && self.query.trim().is_empty() {
                    // Whose icon was worn may have gone.
                    let here = self.trail.last().map_or("", |(path, _)| path);
                    self.faces.retain(|_, face| {
                        face.rsplit_once(['\\', '/']).map(|(on, _)| on) != Some(here)
                            || files.iter().any(|one| one.path == *face)
                    });
                }
                for file in &files {
                    if let Some(sort) = sort_of(file) {
                        let face = self.faces.entry(sort);
                        face.or_insert_with(|| file.path.clone());
                    }
                }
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
        self.ordered = true;
        self.usual = order;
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
        let inside = self.trail.len() > 1 || self.home.is_some();

        if !self.folder {
            return self.group_sheet(pin, on);
        }
        if let Some(sorting) = &self.sorts {
            let name = self.trail.last().map_or("", |(_, name)| name);
            let mut sheet = sorting.sheet((self.path(), name), on);
            sheet.place = self.place();
            return sheet;
        }
        // Its face, its name and how much it holds.
        let mut x = PAD;
        if inside {
            let at = [PAD - 4.0, 16.0, 30.0, 32.0];
            let back = Cell::new(at, Look::Icon("chevron-left"), words.get("next.backFolder"));
            let goes = match (self.trail.len(), &self.home) {
                (0 | 1, Some((group, _))) => Act::Open(group.clone()),
                (many, _) => Act::Up(many.saturating_sub(2)),
            };
            cells.push(back.does(goes).stays());
            x += 28.0;
        }
        let face = [x + 2.0, 13.0, 38.0, 38.0];
        let path = self.path();
        let look = Look::Face(Picture::Of(path.into()), stand("", path, "folder"));
        cells.push(Cell::new(face, look, "").stays());
        x += 52.0;

        let name = self.trail.last().map(|(_, name)| name.clone());
        let name = name.unwrap_or_default();
        let looks_for = "integral.searchFolder";
        let explorer = Act::Launch(self.path().into(), Vec::new());
        let sorts = Act::Sort(super::sorting::Sort::Open);
        let holds = self.inside.as_ref();
        let messy = holds.is_some_and(|inside| inside.files >= super::sorting::MESSY);
        let tools = [
            Some(("search", looks_for, Act::Search)),
            messy.then_some(("sort", "sort.open", sorts)),
            Some(("sliders", "folder.look", Act::Menu(Menu::Views))),
            Some(("external", "stack.openExplorer", explorer)),
            Some(("x", "stack.close", Act::Close)),
        ];
        let tools = tools.into_iter().flatten().collect::<Vec<_>>();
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
        let count = self.inside.as_ref();
        let count = count.map(|inside| inside.files + inside.folders);
        let count = count.map(|count| match count {
            1 => words.get("library.groupItem").to_string(),
            _ => words.with("library.groupItems", "n", &count.to_string()),
        });
        let title = [x, 11.0, room, 24.0];
        cells.push(Cell::new(title, said(16.0, true, false, false), &*name).stays());
        let below = [x, 34.0, room, 17.0];
        let look = said(12.0, false, true, false);
        cells.push(Cell::new(below, look, count.unwrap_or_default()).stays());
        let mut y = 64.0;

        // Where one is, to go back anywhere of it.
        if inside {
            let wide = |name: &str| ((on.measure)(name, 12.0, 400) + 16.0).min(160.0);
            let home = self.home.iter();
            let home = home.map(|(group, name)| (name, Act::Open(group.clone())));
            let trail = self.trail.iter().enumerate();
            let trail = trail.map(|(at, (_, name))| (name, Act::Up(at)));
            let all: Vec<(&String, Act)> = home.chain(trail).collect();
            let mut from = all.len();
            let mut long = 0.0;
            while from > 0 && (long == 0.0 || long + wide(all[from - 1].0) < INNER - 14.0) {
                from -= 1;
                long += wide(all[from].0) + 14.0;
            }
            let mut x = PAD - 4.0;
            let many = all.len();
            for (at, (name, goes)) in all.into_iter().enumerate().skip(from) {
                let place = [x, y - 2.0, wide(name), 26.0];
                let last = at + 1 == many;
                let crumb = Cell::new(place, Look::Crumb(last), name.as_str()).stays();
                cells.push(if last { crumb } else { crumb.does(goes) });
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
        } else if self.writing == Writing::File {
            let name = self.called.rsplit(['\\', '/']).next().unwrap_or("");
            let folder = self
                .files
                .iter()
                .any(|one| one.is_dir && one.path == self.called);
            let (name, kind) = crate::files::split_name(name, folder);
            let at = [PAD, y, INNER, 32.0];
            cells.push(Cell::new(at, Look::Field, words.get("m.callFile")).stays());
            field = Some(Field::new(name, 240));
            hint = format!("{}{kind}", words.get("m.callFile"));
            y += 40.0;
        }

        let top = y;
        let mut flow = Flow::new(top, INNER);
        self.file_cells(on, &mut flow, &mut cells);
        let long = flow.long().max(44.0);
        let tall = (top + long + PAD).max(self.tall);
        let tall = tall.min(on.tallest.min(460.0));
        Sheet {
            title: name,
            size: [WIDE, tall.ceil()],
            cells,
            view: [top, tall.ceil() - top - PAD + 4.0],
            long: long + 4.0,
            field,
            hint,
            tint: None,
            letters: false,
            tone: None,
            joint: Default::default(),
            comes: super::sheet::Comes::Unfolds,
            place: self.place(),
        }
    }

    /// A group: what it is called and what can be done with it, in words, and
    /// then its apps. While it is edited, that and nothing else.
    fn group_sheet(&self, pin: &PinnedApp, on: &On) -> Sheet {
        let words = on.words;
        let slim = self.slim && !self.looks;
        let wide = if slim { SLIM } else { WIDE };
        let inner = wide - PAD * 2.0;
        let mut cells = Vec::new();
        let mut field = None;
        let mut hint = String::new();
        let name = name_of(pin, words);
        // All the widgets together are not a group of the person's.
        let own = pin.id != super::pins::HUB;

        let mut end = wide - 8.0;
        let mut corner = |cells: &mut Vec<Cell>, glyph: &'static str, key: &str, act: Act| {
            end -= 34.0;
            let at = [end, 10.0, 32.0, 32.0];
            cells.push(
                Cell::new(at, Look::Icon(glyph), words.get(key))
                    .does(act)
                    .stays(),
            );
            end
        };
        let mut free = wide - 8.0;
        if self.looks {
            // Out of the edition, and not out of the group.
            free = corner(&mut cells, "x", "w.done", Act::Look);
        } else {
            if !slim {
                free = corner(&mut cells, "x", "stack.close", Act::Close);
            }
            if own {
                let menu = Act::Menu(Menu::Pin(self.id.clone()));
                free = corner(&mut cells, "more", "library.more", menu);
            }
        }
        if own && !slim && !self.looks {
            let several = |pin: &&PinnedApp| matches!(pin.kind.as_str(), "app" | "folder");
            let several = pin.children.iter().filter(several).count() > 1;
            let add = ("plus", "group.add", Act::Menu(Menu::Add(self.id.clone())));
            let all = ("play", "group.openAll", Act::OpenAll(self.id.clone()));
            // What does not fit is in the menu: the name goes first.
            for (glyph, key, act) in [Some(add), several.then_some(all)].into_iter().flatten() {
                let says = words.get(key);
                let long = (on.measure)(says, 13.0, 600) + 42.0;
                let title = (on.measure)(&name, 16.0, 600).min(150.0) + PAD + 14.0;
                if free - long < title {
                    break;
                }
                free -= long + 2.0;
                let kind = Kind::Quiet;
                let look = Look::Button { glyph, kind };
                let at = [free, 10.0, long, 32.0];
                cells.push(Cell::new(at, look, says).does(act).stays());
            }
        }
        let title = match self.looks {
            true => words.get("group.edit"),
            false => &name,
        };
        let at = [PAD + 4.0, 13.0, free - PAD - 10.0, 26.0];
        let mut title = Cell::new(at, said(16.0, true, false, false), title);
        if own && !self.looks {
            title = title.does(Act::Rename(self.id.clone()));
        }
        cells.push(title.stays());
        let mut y = 50.0;
        if self.writing == Writing::Search && !self.looks {
            let at = [PAD, y, inner, 32.0];
            let says = words.get("refine.searchGroup");
            cells.push(Cell::new(at, Look::Field, says).stays());
            field = Some(Field::new(&self.query, 256));
            hint = says.into();
            y += 40.0;
        }
        if self.looks {
            let face = [PAD + 4.0, y + 2.0, 56.0, 56.0];
            let look = super::tiles::badge(pin, on.usual);
            cells.push(Cell::new(face, look, "").stays());
            let at = [PAD + 76.0, y + 12.0, inner - 76.0, 36.0];
            cells.push(Cell::new(at, Look::Field, words.get("refine.name")).stays());
            field = Some(Field::new(&name, 80));
            y += 68.0;
        }
        let top = y;
        let mut flow = Flow::new(top, inner);
        if self.looks {
            self.look_cells(pin, on, &mut flow, &mut cells);
        } else {
            self.member_cells(pin, on, &mut flow, &mut cells);
        }
        let long = flow.long().max(44.0);
        let tall = (top + long + PAD).min(on.tallest.min(460.0));
        Sheet {
            title: name,
            size: [wide, tall.ceil()],
            cells,
            view: [top, tall.ceil() - top - PAD + 4.0],
            long: long + 4.0,
            field,
            hint,
            tint: colour_of(pin),
            letters: false,
            tone: None,
            joint: Default::default(),
            comes: super::sheet::Comes::Unfolds,
            place: self.place(),
        }
    }

    /// Nothing in it at all: she sleeps over the words.
    fn asleep(cells: &mut Vec<Cell>, flow: &mut Flow) {
        let [x, y, wide, _] = flow.put(flow.inner, 54.0);
        let bed = [x + (wide - 64.0) / 2.0, y, 64.0, 64.0];
        cells.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
    }

    fn says(cells: &mut Vec<Cell>, flow: &mut Flow, text: &str) {
        let at = flow.put(flow.inner, 44.0);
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
            _ if self.slim => (1, 28.0, 42.0),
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
                    _ if self.slim => flow.inner,
                    "wide" => INNER,
                    "small" => column(INNER, 4),
                    _ => column(INNER, 2),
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
                    beside: self.slim || self.view == "list",
                    dots: on.dots && !on.open.of(child).is_empty(),
                    count: super::tiles::count_of(child, on.unread),
                };
                Cell::new(flow.put(column(flow.inner, columns), tall), look, name)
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
            let when = age(file.modified.map_or(0, |at| at as i64 + on.offset), now);
            // The newest first are parted by days, however they are seen: one
            // knows why each is where it is.
            if self.order == "modified" && when != section {
                flow.down();
                let at = flow.put(INNER, 26.0);
                let name = words.get(&format!("folder.when.{when}"));
                cells.push(Cell::new(at, Look::Label, name));
                flow.down();
                section = when;
            }
            let itself = !file.is_dir && shows_itself(&file.name);
            let modified = file.modified.map_or(0, |at| at as i64 + on.offset);
            let picture = if itself {
                Picture::Thumb(file.path.clone(), self.view == "gallery")
            } else {
                let sort = sort_of(file);
                let face = sort.and_then(|sort| self.faces.get(&sort));
                Picture::Of(face.unwrap_or(&file.path).clone())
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
                    let size = file.size.filter(|_| !file.is_dir);
                    let size = size.map(|size| words.size(size)).unwrap_or_default();
                    let date = words.moment(modified, now);
                    let parts = [date, size];
                    let parts: Vec<_> = parts.into_iter().filter(|one| !one.is_empty()).collect();
                    detail = parts.join(" · ");
                    (flow.put(INNER, 40.0), tile(26.0, true))
                }
                _ => (flow.put(column(INNER, 4), 106.0), tile(48.0, false)),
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

    /// How a group is seen, chosen where it is seen: a few of each, and the
    /// rest for who asks for them.
    fn look_cells(&self, pin: &PinnedApp, on: &On, flow: &mut Flow, cells: &mut Vec<Cell>) {
        let words = on.words;
        let style = Style::of(pin);
        let set = |key: &'static str, value: Value| Act::Style(self.id.clone(), key, value);
        let label = |flow: &mut Flow, cells: &mut Vec<Cell>, key: &str| {
            flow.down();
            let at = flow.put(INNER, 24.0);
            cells.push(Cell::new(at, Look::Label, words.get(key)));
            flow.down();
        };
        let all = |flow: &mut Flow, cells: &mut Vec<Cell>, which: &'static str, high: f32| {
            let says = words.get("group.more");
            let long = (on.measure)(says, 13.0, 600) + 24.0;
            let kind = Kind::Quiet;
            let look = Look::Button { glyph: "", kind };
            let [x, y, w, h] = flow.put(long, high);
            let at = [x, y + (h - 32.0) / 2.0, w, 32.0];
            cells.push(Cell::new(at, look, says).does(Act::Unfold(which)));
        };
        let now = shows(pin, on.usual);
        label(flow, cells, "group.look");
        let side = (INNER - 16.0) / 3.0;
        for (nth, (one, key, value)) in [
            (Shows::Mosaic, "group.mosaic", "mosaic"),
            (Shows::Lead, "group.lead", "lead"),
            (Shows::Own, "group.own", "icon"),
        ]
        .into_iter()
        .enumerate()
        {
            let [_, y, ..] = flow.put(side, 88.0);
            let x = PAD + nth as f32 * (side + 8.0);
            let way = Cell::new([x, y, side, 84.0], Look::Way, words.get(key));
            cells.push(way.does(set("groupLook", json!(value))).chosen(now == one));
            let place = [x + (side - 44.0) / 2.0, y + 10.0, 44.0, 44.0];
            cells.push(Cell::new(place, super::tiles::badge_as(pin, one), ""));
        }

        label(flow, cells, "group.color");
        let chosen = style.text("color").to_lowercase();
        let auto = Cell::new(
            flow.put(34.0, 34.0),
            Look::Icon("x"),
            words.get("group.auto"),
        );
        let auto = auto.does(set("color", Value::Null));
        cells.push(auto.chosen(chosen.is_empty()));
        let unfolded = self.unfolded.contains(&"color");
        for (nth, (name, hex)) in COLOURS.into_iter().enumerate() {
            // The one it has is always there, to be seen.
            if !unfolded && nth >= FEW && chosen != hex {
                continue;
            }
            let colour = colour::parse(hex).unwrap_or_default();
            let at = flow.put(34.0, 34.0);
            let one = Cell::new(at, Look::Swatch(colour), name).does(set("color", json!(hex)));
            cells.push(one.chosen(chosen == hex));
        }
        if !unfolded {
            all(flow, cells, "color", 34.0);
        }
        if now != Shows::Own {
            return;
        }
        label(flow, cells, "group.icon");
        let has = super::tiles::drawing_of(pin);
        let has = has.trim_start_matches("lib:");
        let apt = crate::assistant::drawing_of(pin);
        let few = std::iter::once(apt).chain(USUAL);
        let mut few: Vec<&str> = few.collect();
        few.dedup();
        let mut seen = std::collections::HashSet::new();
        few.retain(|one| seen.insert(*one));
        few.truncate(FEW);
        if !few.contains(&has) {
            few.push(has);
        }
        let unfolded = self.unfolded.contains(&"icon");
        let rest = library()
            .iter()
            .map(|glyph| glyph.trim_start_matches("lib:"));
        let rest: Vec<&str> = match unfolded {
            true => rest.collect(),
            false => few,
        };
        let side = column(INNER, 9);
        for name in rest {
            let Some(glyph) = library()
                .iter()
                .find(|one| one.strip_prefix("lib:") == Some(name))
            else {
                continue;
            };
            let one = Cell::new(flow.put(side, 40.0), Look::Icon(glyph), name);
            let one = one.does(set("glyph", json!(name)));
            cells.push(one.chosen(has == name));
        }
        if !unfolded {
            all(flow, cells, "icon", 40.0);
        }
    }
}

/// The sort of a file, by which Windows gives it its icon. None: it may have
/// one of its own.
fn sort_of(file: &DirItem) -> Option<String> {
    const OWN: [&str; 13] = [
        "exe",
        "lnk",
        "url",
        "appref-ms",
        "ico",
        "cur",
        "ani",
        "scr",
        "cpl",
        "msc",
        "website",
        "library-ms",
        "search-ms",
    ];
    if file.is_dir {
        return (!file.own).then(|| "/".into());
    }
    let end = match file.name.rsplit_once('.') {
        Some((_, end)) => end.to_lowercase(),
        None => String::new(),
    };
    (!OWN.contains(&end.as_str())).then_some(end)
}

/// The icons of the first that are seen of a folder, to have them read before
/// it opens.
pub(crate) fn icons(files: &[DirItem]) -> Vec<Picture> {
    const SEEN: usize = 24;
    let mut sorts = std::collections::HashSet::new();
    let first = files.iter().take(SEEN).filter(|file| {
        let sort = sort_of(file);
        sort.is_none_or(|sort| sorts.insert(sort))
    });
    first.map(|file| Picture::Of(file.path.clone())).collect()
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
    // In a list each one takes the whole line.
    let list = |w: f32| w > sheet.size[0] - PAD * 2.0 - 1.0;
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
pub(crate) mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;

    fn pin(value: Value) -> PinnedApp {
        serde_json::from_value(value).unwrap()
    }
    fn sheet(flyout: &Flyout, pin: &PinnedApp) -> Sheet {
        drawn_with(|on| flyout.sheet(pin, on))
    }
    pub(crate) fn drawn_with(draw: impl FnOnce(&On) -> Sheet) -> Sheet {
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
            pins: &[],
            week_start: 1,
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
            usual: "mosaic",
            mute: "",
        };
        draw(&on)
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
        let mut flyout = Flyout::new(&group, words("en"), false);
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
        let mut flyout = Flyout::new(&group, words("en"), false);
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
        let mut flyout = Flyout::new(&folder, words("en"), false);
        assert_eq!((flyout.view, flyout.order), ("icons", "name"));
        let file = |name: &str, dir: bool, modified: u64| DirItem {
            name: name.into(),
            path: format!("C:\\Docs\\{name}"),
            is_dir: dir,
            modified: Some(modified),
            size: Some(2_400_000),
            ..Default::default()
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
        flyout.enter("C:\\Docs\\New".into(), "New".into(), 120.0);
        assert_eq!(flyout.state, State::Loading);
        assert!(sheet(&flyout, &folder)
            .cells
            .iter()
            .any(|cell| cell.act == Some(Act::Up(0))));
        assert!(flyout.up(0) && !flyout.up(0));
        assert_eq!(flyout.left, Some(120.0), "where one was");
        assert_eq!(flyout.path(), "C:\\Docs");
    }

    #[test]
    fn what_is_in_the_downloads_is_by_name_and_each_sort_has_one_icon() {
        let folder = pin(json!({ "id": "f", "kind": "folder", "path": "C:\\Users\\a\\Downloads" }));
        let mut flyout = Flyout::new(&folder, words("en"), false);
        assert_eq!((flyout.view, flyout.order), ("list", "modified"));
        flyout.enter("C:\\Users\\a\\Downloads\\Set".into(), "Set".into(), 0.0);
        assert_eq!((flyout.view, flyout.order), ("list", "name"));
        let file = |name: &str| DirItem {
            name: name.into(),
            path: format!("C:\\Users\\a\\Downloads\\Set\\{name}"),
            is_dir: !name.contains('.'),
            ..Default::default()
        };
        let mut marked = file("Marked");
        marked.own = true;
        let files = vec![
            file("One"),
            file("Two"),
            marked,
            file("a.pdf"),
            file("b.PDF"),
            file("a.exe"),
            file("b.exe"),
        ];
        flyout.found(0, 0, Ok(files.clone()));
        let faces = |flyout: &Flyout| -> Vec<String> {
            let sheet = sheet(flyout, &folder);
            let tiles = sheet.cells.iter().filter_map(|cell| match &cell.look {
                Look::Tile {
                    picture: Picture::Of(path),
                    ..
                } => path.rsplit('\\').next().map(String::from),
                _ => None,
            });
            tiles.collect()
        };
        let each = ["One", "One", "Marked", "a.pdf", "a.pdf", "a.exe", "b.exe"];
        assert_eq!(faces(&flyout), each);
        assert_eq!(icons(&files).len(), 5);
        // The one whose icon was worn is gone: another lends it.
        flyout.found(0, 0, Ok(files[4..].to_vec()));
        assert_eq!(faces(&flyout), ["b.PDF", "a.exe", "b.exe"]);
        assert!(flyout.up(0));
        assert_eq!(flyout.order, "modified");
    }

    #[test]
    fn photos_are_a_gallery_unless_something_else_was_chosen() {
        let folder = pin(json!({ "id": "f", "kind": "folder", "path": "C:\\Pics" }));
        let mut flyout = Flyout::new(&folder, words("en"), false);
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
    fn a_group_says_what_can_be_done_in_words() {
        let group = group();
        let mut flyout = Flyout::new(&group, words("en"), false);
        let all = sheet(&flyout, &group);
        let named = |sheet: &Sheet, name: &str| sheet.cells.iter().any(|cell| cell.name == name);
        assert!(named(&all, "Tools") && named(&all, "Add") && named(&all, "Open all"));
        let glyphs = all
            .cells
            .iter()
            .filter(|cell| matches!(cell.look, Look::Icon(_)));
        assert_eq!(glyphs.count(), 2, "what else there is, and out of it");
        flyout.slim = true;
        let list = sheet(&flyout, &group);
        assert!(list.size[0] < all.size[0] && !named(&list, "Add"));
        let members: Vec<_> = list
            .cells
            .iter()
            .filter(|cell| !cell.id.is_empty())
            .collect();
        assert!(
            members.windows(2).all(|two| two[1].at[1] > two[0].at[1]),
            "one under another"
        );
        // None goes out of it.
        for cell in &list.cells {
            assert!(
                cell.at[0] >= 0.0 && cell.at[0] + cell.at[2] <= list.size[0],
                "{cell:?}"
            );
        }
    }

    #[test]
    fn a_group_is_edited_with_a_few_of_each_and_all_if_asked() {
        let mut group = group();
        let mut flyout = Flyout::new(&group, words("en"), false);
        flyout.looks = true;
        let look = sheet(&flyout, &group);
        let ways = |sheet: &Sheet| -> Vec<Option<bool>> {
            let ways = sheet.cells.iter().filter(|cell| cell.look == Look::Way);
            ways.map(|cell| cell.on).collect()
        };
        assert_eq!(ways(&look), [Some(true), Some(false), Some(false)]);
        let colours = |sheet: &Sheet| {
            let all = sheet.cells.iter();
            all.filter(|cell| matches!(cell.look, Look::Swatch(_)))
                .count()
        };
        let glyphs = |sheet: &Sheet| {
            let all = sheet.cells.iter();
            let is =
                |cell: &&Cell| matches!(cell.look, Look::Icon(name) if name.starts_with("lib:"));
            all.filter(is).count()
        };
        assert_eq!(
            (colours(&look), glyphs(&look)),
            (FEW, 0),
            "no drawing is seen"
        );
        // Its cross leaves this, and not the group.
        assert!(look.cells.iter().all(|cell| cell.act != Some(Act::Close)));
        assert!(look.cells.iter().any(|cell| cell.act == Some(Act::Look)));
        group.style = Some(json!({ "groupLook": "icon", "color": "#f5df4d" }));
        let look = sheet(&flyout, &group);
        assert_eq!(ways(&look)[2], Some(true));
        assert_eq!(colours(&look), FEW + 1, "the one it has is there too");
        assert_eq!(glyphs(&look), FEW);
        flyout.unfolded = vec!["color", "icon"];
        let look = sheet(&flyout, &group);
        assert_eq!((colours(&look), glyphs(&look)), (COLOURS.len(), 36));
    }
}
