//! What a menu, a notice or a panel is made of: cells in their places, what
//! each one does and what a screen reader says of it. How they are painted is
//! in `parts.rs`; the window that shows them, in `panel.rs`.
use super::cards::Card;
use super::chores::Chore;
use super::clips::{Clip, Which};
use super::fetches::Fetch;
use super::field::Field;
use super::fresh::New;
use super::links::Link;
use super::minds::Mind;
use super::prefs::build::Choice;
use super::prefs::look::Sample;
use super::prefs::Pref;
use super::scribbles::Scribble;
use super::skin::Tint;
use super::sky::Air;
use super::sorting::Sort;
use super::tiles::{Picture, Shows, Stand};
use super::writes::Write;
use crate::colour::Rgb;
use serde_json::Value;

pub(crate) type Box4 = [f32; 4];

/// The update of Booki: looked for, brought, stopped, put in place now or once
/// nobody uses the PC, and not told again.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Renew {
    Look,
    Get,
    Stop,
    Put,
    Calm(bool),
    Skip(bool),
}

/// What using a cell does.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Act {
    /// Windows of an app.
    Focus(isize),
    CloseWindows(Vec<isize>),
    /// A pin, as if its tile was used.
    Open(String),
    NewWindow(String),
    Admin(String),
    OpenAll(String),
    /// Something that is not a pin.
    Launch(String, Vec<String>),
    Location(String),
    Copy(String),
    /// The same, and no list of what was copied keeps it.
    CopySecret(String),
    OpenWith(String),
    Blip(Vec<String>, Option<String>),
    RecordScreen,
    RecordWindow,
    RecordSilent,
    OpenTakes,
    ChooseTakes,
    Dictate,
    /// Something to do with the update of Booki itself.
    Renew(Renew),
    OpenPartner(&'static str),
    /// Settings, at one of its pages.
    Settings(Option<String>),
    /// The panel of a widget; none, what sounds now.
    Panel(Option<String>),
    /// All the widgets, to look at them or add one.
    Widgets,
    /// Another menu in place of this one.
    Menu(Menu),
    Remove(String),
    TakeOut(String),
    Separator(String),
    Ungroup(String),
    Style(String, &'static str, Value),
    /// One of the things the Assistant does by itself.
    Deed(&'static str),
    Rename(String),
    Named,
    ChangeIcon(String),
    ClearIcon(String),
    Shortcut(String, bool),
    /// It was taken off: have its file on the desktop again instead.
    BackToDesktop(String),
    /// Something new in a group; a folder, or a program.
    AddTo(String, bool),
    /// What Booki guesses comes next.
    PinGuess(String, String),
    NeverGuess(String),
    /// A task whose time came: done, or later.
    Task(String, String, bool),
    /// What another app said.
    OpenNotice(String, u32),
    /// A rule is not for this time.
    RuleStop(String),
    AskEmptyBin,
    /// More colours, or more drawings, to choose from.
    Unfold(&'static str),
    /// Before the rest of its group.
    First(String),
    EmptyBin,
    /// What is done with the files of a folder, from it.
    Files(Files),
    /// A messy folder is put in order.
    Sort(Sort),
    /// What is written is one more thing of the day; or several, put apart by
    /// OpenCode.
    DayAdd(bool),
    /// These tasks were not wanted.
    NoTasks(Vec<String>),
    /// The gallery of widgets, at one of the dock or at the first; one of its
    /// subjects; whether what is pressed is one more; and a shape of a widget.
    Gallery(Option<String>),
    Shelf(&'static str),
    Another(bool),
    Shape(&'static str, &'static str),
    /// How loud an app is by itself: its session, how much and if it is mute.
    Loud(String, u32, bool),
    /// A setting takes this value, right where it was found.
    Tune(&'static str, Value),
    /// What was asked for at an hour is not wanted any more.
    NotLater(u64),
    /// The next of the messages that wait.
    NextNote,
    /// Files: into a folder, or thrown away.
    Move(Vec<String>, String),
    Trash(Vec<String>),
    Profile(String),
    Finish(&'static str),
    Undo,
    /// Of the folder and the group that is open.
    View(&'static str),
    Order(&'static str),
    Look,
    /// The colour and the glyph of a group.
    Customize(String),
    Search,
    Enter(String, String),
    Up(usize),
    More,
    /// Of the song that is on.
    Song(&'static str),
    Seek,
    /// The volume of an app, by its place, or of it all; and its silence.
    Volume(Option<usize>),
    Mute(Option<usize>),
    /// Another month: back, on, or this one.
    Month(i32),
    /// The app that plays.
    Player,
    /// A device gets a card of its own beside this one: its name and kind.
    OwnCard(String, String, String),
    CancelDownload(String),
    Untray(Option<String>),
    /// What was copied.
    Clip(Clip),
    /// The mail, and the messages.
    Post(super::mail::Post),
    Talks(super::chats::Talk),
    Meet(super::meets::Meet),
    /// Of the panels: what this PC is connected to, the weather, updates and
    /// the time to focus.
    Link(Link),
    Sky(Air),
    New(New),
    Chore(Chore),
    Scribble(Scribble),
    Mind(Mind),
    /// Turn the sensors on.
    Warm,
    Fetch(Fetch),
    /// The panel of the Assistant by the dock, and what is asked there.
    Talk(String),
    /// Of Settings.
    Pref(Pref),
    /// A result of the launcher.
    Result(usize),
    /// What was written for them there: another way, or copied.
    Write(Write),
    Close,
}

impl Act {
    /// It is dragged along, not pressed.
    pub(crate) fn slides(&self) -> bool {
        matches!(
            self,
            Self::Seek | Self::Volume(_) | Self::Pref(Pref::Slide(..))
        )
    }
}

/// Which menu.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Side {
    Left,
    Top,
    Right,
    Bottom,
}
/// What a sheet is one with.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Joint {
    #[default]
    Free,
    /// It goes on under what is open, whose corners are this round.
    Under(Side, f32),
    /// It comes out of the edge of the screen.
    Edge(Side),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Files {
    Copy(Vec<String>),
    /// What was copied, into this folder.
    Paste(String),
    ToTable(Vec<String>),
    Pin(String),
    NewFolder(String),
    /// Its name is written again.
    Call(String),
    /// Called that, or as near as there is room for.
    CallNear(String, String),
    Bin(String, String),
    /// Out of the bin, to where they were.
    Unbin(Vec<String>),
    /// Where each of them is, and where it was.
    PutBack(Vec<[String; 2]>),
    /// All that was put in order in this folder, as it was.
    Unsort(String),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Menu {
    Pin(String),
    /// What is done to an app on the dock, and not with it.
    More(String),
    Windows(String),
    Recents(String),
    Customize(String),
    Organize(String),
    Dock,
    Pulso,
    DockOrganize,
    DockStyle,
    Profiles,
    Guess,
    File(String, String, bool),
    /// The folder that is open itself, where it has nothing.
    Place(String),
    /// How what is open is seen, and in which order.
    Views,
    /// What to put in a group.
    Add(String),
    /// One that was copied.
    Clip(Which),
    /// Of the page of the apps: "sort", or what "also" can be added.
    Library(&'static str),
    /// What can be done with a profile.
    Profile(String),
    /// The options of a setting.
    Choices(Choice),
    /// Whom Blip can send to.
    People(Vec<String>, Vec<String>),
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Kind {
    #[default]
    Plain,
    Primary,
    Danger,
    Quiet,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Look {
    /// A line of a menu. `next`: it leads to another one.
    Row {
        glyph: &'static str,
        kind: Kind,
        next: bool,
    },
    Head,
    Label,
    Line,
    Button {
        glyph: &'static str,
        kind: Kind,
    },
    /// Only its glyph.
    Icon(&'static str),
    /// A glyph or a picture that does nothing.
    Mark(&'static str, Kind),
    /// A glyph in the colour of what is said; on a little plate, or alone.
    Inked(&'static str, Rgb, bool),
    Face(Picture, Stand),
    /// Words that do nothing.
    Words {
        size: f32,
        bold: bool,
        quiet: bool,
        middle: bool,
    },
    /// The face of a group: its glyph, or its first few.
    Badge {
        glyph: Option<String>,
        colour: Option<Rgb>,
        minis: Vec<(Picture, Stand)>,
        shows: Shows,
        many: usize,
    },
    /// A way to be seen, to choose it: what is over it shows it.
    Way,
    /// The same, with its name among what is written on it.
    Pane,
    /// One of the folders gone through; the last, where one is.
    Crumb(bool),
    Swatch(Rgb),
    /// An icon over its name, or beside it in a list.
    Tile {
        picture: Picture,
        stand: Stand,
        icon: f32,
        beside: bool,
        dots: bool,
        /// Notices that wait for it.
        count: u32,
    },
    Photo(Picture, Stand),
    /// Something that was copied, seen as what it is.
    Copied(Box<super::clips::Face>),
    /// A folder that is to be, with what goes in it; `on`: it is open.
    Sorted,
    /// A file that goes there, dim when it does not.
    Sorts(Picture, Stand),
    Widget(Box<Card>),
    Field,
    /// A style of the dock, painted as it is.
    Sample {
        style: &'static str,
        fill: Tint,
        line: Tint,
    },
    /// How far something is; `Act::Seek` takes it elsewhere.
    Bar(f32, Option<Rgb>),
    /// Its words at the far side, quietly.
    Side,
    /// A glyph on a little plate.
    Chip(&'static str),
    /// A glyph in its colour, on a veil: a widget where the dock is arranged.
    Tinted(&'static str, Rgb),
    /// Something here was not seen yet.
    Dot,
    /// A small button over a picture or a colour.
    Veiled(&'static str),
    /// A round button; a quiet one has no plate.
    Round(&'static str, bool),
    /// An agent and how it is: at work, waiting or in trouble.
    Agent {
        glyph: &'static str,
        colour: Option<Rgb>,
        state: u8,
    },
    /// All the files at once, and how many.
    Grip(String),
    /// A file or a folder without its name.
    Small(Picture, Stand),
    /// Something the launcher found.
    Hit {
        face: Option<(Picture, Stand)>,
        glyph: Option<&'static str>,
        kind: String,
    },
    /// What a sum came to: what was asked, and what Return does.
    Answer(String, String),
    /// How loud something is; `true` when it is muted.
    Slide(f32, bool),
    /// The last while of a reading, from 0 to 1.
    Trace(Vec<f32>, Rgb),
    /// How much of each, from 0 to 1, side by side; the last one is now.
    Columns(Vec<f32>),
    /// What holds a few things together.
    Plate,
    /// The button that plays.
    Play(&'static str),
    /// A day of the month.
    Day {
        today: bool,
        rings: bool,
    },
    /// Somewhere to let files go.
    Place(&'static str),
    Cover(Option<Picture>),
    /// On or off, by `on`.
    Switch,
    /// Done or not, by `on`.
    Tick,
    /// What is left of a while, around its time; `true` while it runs.
    Dial(f32, bool),
    /// A glyph over its name, to go somewhere.
    Door(&'static str),
    /// A name over a line about it.
    Two,
    /// One of the things that are done in their order: its number, and whether
    /// it is the one at work. `on`: it is done.
    Step(u8, bool),
    /// Of Settings: the glyph of its page on its colour, a page to go to, and
    /// what holds rows together.
    Emblem(&'static str, Rgb),
    Nav(&'static str, Rgb),
    Card,
    /// A row that is turned on and off; how tall its name is.
    Toggle(f32),
    /// Something of a kind, on or off.
    Flag(&'static str),
    /// What holds a few options, and one of them.
    Tray,
    Segment,
    /// The one that is chosen, of a list that opens.
    Drop,
    /// An option told by a small picture of the desktop.
    Scene(Scene),
    /// What folds away; `true` while it is open.
    Fold(bool),
    /// A row that goes somewhere else.
    Leads,
    /// One to be added.
    Pick,
    /// Something to know: 0 plainly, 1 it went well, 2 beware, 3 it failed.
    Told(u8),
    /// A field that is not being written in, with what it has.
    Shut(String),
    /// A shortcut; it listens while it is chosen.
    Keys,
    /// The desktop, small, and a place in it for the dock; along or upright.
    Screen,
    Spot(bool),
    /// The capybara, in one of her shapes.
    Logo(&'static str),
    /// Her pond, behind some words.
    Pond,
    /// What a group holds lies on this.
    Held,
    /// Something that is not there any more, under its icon.
    Lost,
    /// The dock itself, over a piece of desktop.
    Stage(Box<Sample>),
    /// The bar alone, this much smaller: where it would go.
    Carried(Box<Sample>, f32),
    /// A few words over a picture.
    Caption,
    /// A whole look, worn by a few of the pins; `true` from the desktop picture.
    Theme(Box<Sample>, bool),
    /// A place for one more, and what takes one away.
    New,
    Off,
    /// What the dock can be made of.
    Stuff(Box<Sample>),
    /// A pin in a list, and an app that could be one; `true` while it is open.
    Line2,
    Offer(bool),
    /// What the dock does with a window in front: none, one or all the screen.
    Happens(u8, Stands),
    /// A sky in colour, by its kind.
    Sky(&'static str),
    /// From how cold to how warm, in the range of all the days.
    Range([f32; 2]),
    /// The colour of a thing, before it.
    Hued(Rgb),
    /// The notch, as it says something; or as it is with nothing to say.
    Says(Option<super::pill::Said>, Scene),
    /// One that could be, with where it would go and the place of that. It is told from the corner
    /// of the cell, as all that is inside one: the page moves under them.
    Goes(Box4, String),
    /// A piece of desktop with the bar on it, there.
    Bench(Box4),
    /// A pin on that bar: a line, or one whose program is not there.
    Pin(bool, bool),
    /// How something is set, with its glyph; and what someone said, `true`
    /// when it was the person.
    Quick(&'static str),
    Bubble(bool),
    /// Booki herself, doing something.
    Capy(super::capy::State),
    /// Three points that wait for an answer.
    Dots,
    /// The round button that sends what was written, or stops the answer.
    Send(bool),
    /// Something that could be asked: its mark and its words, which may take
    /// two lines.
    Idea(&'static str),
    /// A plate that stands on a page, lighter than it.
    Leaf,
    /// Where a note is written, in as many lines as it takes.
    Paper,
    /// Words about something that is wrong.
    Bad,
    /// Colours to slide along, and the one that is chosen.
    Strip(f32, Vec<Rgb>, Rgb),
}

/// What is in front of the desktop, and what of Booki is seen then.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stands {
    Dock,
    /// The way the notch is: a tab, a capsule or a dot.
    Notch(Scene),
    Nothing,
}

/// What a small picture of the desktop shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Scene {
    /// A window, and the dock under it.
    Dock,
    /// A window over all, and the notch.
    Covered,
    Attached,
    Floating,
    Dot,
}

/// What a screen reader calls it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Role {
    #[default]
    None,
    Button,
    MenuItem,
    Item,
    Text,
    Edit,
    Slider,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Cell {
    pub at: Box4,
    pub look: Look,
    pub name: String,
    pub detail: String,
    pub act: Option<Act>,
    /// Its own menu, with the other button.
    pub menu: Option<Menu>,
    /// The pin or the file it stands for: it can be taken elsewhere.
    pub id: String,
    /// Chosen, among others; None when it cannot be.
    pub on: Option<bool>,
    /// It stays while the rest scrolls.
    pub fixed: bool,
}

impl Cell {
    pub(crate) fn new(at: Box4, look: Look, name: impl Into<String>) -> Self {
        Self {
            at,
            look,
            name: name.into(),
            detail: String::new(),
            act: None,
            menu: None,
            id: String::new(),
            on: None,
            fixed: false,
        }
    }
    pub(crate) fn does(mut self, act: Act) -> Self {
        self.act = Some(act);
        self
    }
    pub(crate) fn says(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
    pub(crate) fn chosen(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }
    pub(crate) fn stays(mut self) -> Self {
        self.fixed = true;
        self
    }
    pub(crate) fn of(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }
    pub(crate) fn menu(mut self, menu: Menu) -> Self {
        self.menu = Some(menu);
        self
    }

    pub(crate) fn pictures(&self) -> Vec<&Picture> {
        match &self.look {
            Look::Stage(sample)
            | Look::Carried(sample, _)
            | Look::Theme(sample, _)
            | Look::Stuff(sample) => sample.pictures.iter().collect(),
            Look::Face(picture, _)
            | Look::Small(picture, _)
            | Look::Photo(picture, _)
            | Look::Sorts(picture, _)
            | Look::Tile { picture, .. } => {
                vec![picture]
            }
            Look::Badge { minis, .. } => minis.iter().map(|(picture, _)| picture).collect(),
            Look::Cover(picture) => picture.iter().collect(),
            Look::Copied(face) => face.photo.iter().map(|(picture, _)| picture).collect(),
            Look::Hit { face, .. } => face.iter().map(|(picture, _)| picture).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the pointer and the keyboard stop at it.
    pub(crate) fn stops(&self) -> bool {
        self.act.is_some() || self.writes()
    }
    /// It is only a glyph or a colour: its name has to be told.
    pub(crate) fn nameless(&self) -> bool {
        let drawn = matches!(
            self.look,
            Look::Icon(_)
                | Look::Veiled(_)
                | Look::Tick
                | Look::Round(..)
                | Look::Play(_)
                | Look::Swatch(_)
                | Look::Small(..)
                | Look::Pin(..)
                | Look::Off
        );
        drawn && self.act.is_some()
    }
    /// It is where something is written.
    pub(crate) fn writes(&self) -> bool {
        matches!(self.look, Look::Field | Look::Paper)
    }
    pub(crate) fn role(&self) -> Role {
        match &self.look {
            Look::Field | Look::Paper => Role::Edit,
            Look::Slide(..) | Look::Strip(..) => Role::Slider,
            Look::Bar(..) if self.act.is_some() => Role::Slider,
            Look::Row { .. } => Role::MenuItem,
            Look::Tile { .. }
            | Look::Photo(..)
            | Look::Copied(_)
            | Look::Hit { .. }
            | Look::Widget(_) => Role::Item,
            _ if self.act.is_some() => Role::Button,
            Look::Head
            | Look::Label
            | Look::Words { .. }
            | Look::Agent { .. }
            | Look::Side
            | Look::Dial(..)
            | Look::Columns(..)
            | Look::Day { .. } => Role::Text,
            _ => Role::None,
        }
    }
}

/// Which way a key goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Way {
    Up,
    Down,
    Left,
    Right,
    First,
    Last,
    /// Tab, and with Shift.
    Next,
    Before,
}

/// How it is seen to open, and to go: each by what it is.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) enum Comes {
    /// Out of the side it is called from: a notice, the card of the notch.
    #[default]
    Rises,
    /// It unfolds from the icon that was touched, and folds back into it: a
    /// folder, a group, what a widget has.
    Unfolds,
    /// Out of the point that was touched: a menu.
    Points,
    /// Right where it is: what is called with the keyboard.
    Settles,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Sheet {
    /// What a screen reader calls it all.
    pub title: String,
    pub size: [f32; 2],
    pub cells: Vec<Cell>,
    /// The part that scrolls: where it is and how much there is in it.
    pub view: [f32; 2],
    pub long: f32,
    pub field: Option<Field>,
    /// Said in the empty field.
    pub hint: String,
    /// A colour of its own, for a group.
    pub tint: Option<Rgb>,
    /// All of it is of this colour, quietly: what is said, by what it is.
    pub tone: Option<Rgb>,
    pub joint: Joint,
    /// A letter goes to the next one that begins with it: a menu.
    pub letters: bool,
    pub comes: Comes,
    /// Which page of what thing it is.
    pub place: super::walks::Place,
}

impl Sheet {
    pub(crate) fn beyond(&self) -> f32 {
        (self.long - self.view[1]).max(0.0)
    }

    /// The pictures in sight, and those that are about to be.
    pub(crate) fn pictures(&self, scroll: f32) -> Vec<Picture> {
        let [top, tall] = self.view;
        let seen = |cell: &&Cell| {
            let [_, y, _, h] = self.seen(cell, scroll);
            cell.fixed || tall <= 0.0 || (y + h > top - 200.0 && y < top + tall + 200.0)
        };
        let seen = self.cells.iter().filter(seen);
        seen.flat_map(|cell| cell.pictures().into_iter().cloned())
            .collect()
    }

    /// Where a cell is seen.
    pub(crate) fn seen(&self, cell: &Cell, scroll: f32) -> Box4 {
        let [x, y, w, h] = cell.at;
        [x, if cell.fixed { y } else { y - scroll }, w, h]
    }

    pub(crate) fn at(&self, [px, py]: [f32; 2], scroll: f32) -> Option<usize> {
        let inside = |cell: &Cell| {
            let [x, y, w, h] = self.seen(cell, scroll);
            let here = px >= x && px < x + w && py >= y && py < y + h;
            let [top, tall] = self.view;
            here && (cell.fixed || tall <= 0.0 || (py >= top && py < top + tall))
        };
        // The last one is on top.
        self.cells
            .iter()
            .rposition(|cell| (cell.stops() || cell.menu.is_some()) && inside(cell))
    }

    /// The next one after `from` whose name begins with that letter, with or
    /// without its accent.
    pub(crate) fn begins(&self, from: Option<usize>, letter: char) -> Option<usize> {
        let first = |text: &str| super::prefs::plain(text).chars().next();
        let letter = first(&letter.to_string())?;
        let many = self.cells.len();
        let after = from.map_or(0, |at| at + 1);
        let mut all = (0..many).map(|step| (after + step) % many.max(1));
        all.find(|&at| {
            let cell = &self.cells[at];
            cell.stops() && first(&cell.name) == Some(letter)
        })
    }

    /// Where the keyboard goes from a cell.
    pub(crate) fn go(&self, from: Option<usize>, way: Way) -> Option<usize> {
        let stops: Vec<usize> = (0..self.cells.len())
            .filter(|&at| self.cells[at].stops())
            .collect();
        let (first, last) = (*stops.first()?, *stops.last()?);
        let Some(here) = from.filter(|at| stops.contains(at)) else {
            return Some(match way {
                Way::Up | Way::Last | Way::Before => last,
                _ => first,
            });
        };
        let around = |by: isize| {
            let at = stops.iter().position(|&at| at == here).unwrap_or(0) as isize;
            stops[(at + by).rem_euclid(stops.len() as isize) as usize]
        };
        let [x, y, w, h] = self.cells[here].at;
        let near = |across: bool, sign: f32| {
            let score = |&at: &usize| {
                let [ox, oy, ow, oh] = self.cells[at].at;
                let (dx, dy) = (ox + ow / 2.0 - x - w / 2.0, oy + oh / 2.0 - y - h / 2.0);
                let (along, aside) = if across { (dx, dy) } else { (dy, dx) };
                // On the same row or column, or the nearest beyond it.
                let level = if across {
                    oy < y + h && y < oy + oh
                } else {
                    true
                };
                let ahead = along * sign;
                // The menu at the side is not below what is beside it, however
                // close its next row is.
                let apart = if !across && (self.cells[here].fixed || self.cells[at].fixed) {
                    (ox - x - w).max(x - ox - ow).max(0.0)
                } else {
                    0.0
                };
                (ahead > 1.0 && level).then_some(ahead * 4.0 + aside.abs() + apart * 6.0)
            };
            stops
                .iter()
                .filter_map(|at| Some((*at, score(at)?)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(at, _)| at)
        };
        Some(match way {
            Way::First => first,
            Way::Last => last,
            Way::Next => around(1),
            Way::Before => around(-1),
            Way::Down => near(false, 1.0).unwrap_or(first),
            Way::Up => near(false, -1.0).unwrap_or(last),
            Way::Right => near(true, 1.0).unwrap_or_else(|| around(1)),
            Way::Left => near(true, -1.0).unwrap_or_else(|| around(-1)),
        })
    }

    /// The scroll that brings a cell into sight.
    pub(crate) fn show(&self, at: usize, scroll: f32) -> f32 {
        let Some(cell) = self.cells.get(at).filter(|cell| !cell.fixed) else {
            return scroll;
        };
        let [top, tall] = self.view;
        if tall <= 0.0 {
            return scroll;
        }
        let (from, to) = (cell.at[1] - top - 4.0, cell.at[1] + cell.at[3] - top + 4.0);
        let scroll = if from < scroll {
            from
        } else if to > scroll + tall {
            to - tall
        } else {
            scroll
        };
        scroll.clamp(0.0, self.beyond())
    }
}

/// Where a panel of this size goes: beside the bar, in line with what opened
/// it, and inside the screen. All in the same units.
pub(crate) fn beside(
    bar: Box4,
    along: f32,
    size: [f32; 2],
    edge: &str,
    area: Box4,
    gap: f32,
) -> [f32; 2] {
    let [w, h] = size;
    let [bx, by, bw, bh] = bar;
    let air = gap;
    let within = |at: f32, from: f32, room: f32, side: f32, start: f32, long: f32| {
        // In line with the bar's own ends while it is longer than the panel.
        let (low, high) = if long > side {
            (start.max(from + air), (start + long).min(from + room - air))
        } else {
            (from + air, from + room - air)
        };
        at.min(high - side)
            .max(low)
            .min(from + room - air - side)
            .max(from + air)
    };
    let x = within(along - w / 2.0, area[0], area[2], w, bx, bw);
    let y = within(along - h / 2.0, area[1], area[3], h, by, bh);
    match edge {
        "top" => [x, by + bh + gap],
        "left" => [bx + bw + gap, y],
        "right" => [bx - w - gap, y],
        _ => [x, by - h - gap],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Sheet {
        // Three by three, and a header button over them.
        let mut cells = vec![
            Cell::new([250.0, 0.0, 30.0, 30.0], Look::Icon("x"), "Close")
                .does(Act::Close)
                .stays(),
        ];
        for at in 0..9 {
            let (x, y) = ((at % 3) as f32 * 100.0, 40.0 + (at / 3) as f32 * 100.0);
            let cell = Cell::new([x, y, 90.0, 90.0], Look::Label, format!("{at}"));
            cells.push(cell.does(Act::More));
        }
        Sheet {
            cells,
            view: [40.0, 150.0],
            long: 300.0,
            ..Default::default()
        }
    }

    #[test]
    fn the_arrows_go_where_the_eye_expects() {
        let sheet = grid();
        let go = |from, way| sheet.go(Some(from), way);
        assert_eq!(go(1, Way::Right), Some(2));
        assert_eq!(go(1, Way::Down), Some(4));
        assert_eq!(go(5, Way::Up), Some(2));
        assert_eq!(go(3, Way::Right), Some(4), "on to the next row");
        assert_eq!(go(3, Way::Up), Some(0), "to the header");
        assert_eq!(go(8, Way::Down), Some(0), "around");
        assert_eq!(go(9, Way::Next), Some(0));
        assert_eq!(sheet.go(None, Way::Down), Some(0));
        assert_eq!(sheet.go(None, Way::Up), Some(9));
    }

    #[test]
    fn down_a_board_does_not_lead_to_the_menu_beside_it() {
        let mut sheet = grid();
        sheet.cells.clear();
        for row in 0..6 {
            let mut cell = Cell::new([0.0, row as f32 * 30.0, 180.0, 28.0], Look::Card, "menu");
            cell.fixed = true;
            sheet.cells.push(cell.does(Act::Close));
        }
        for at in 0..6 {
            let place = [
                200.0 + (at % 3) as f32 * 100.0,
                15.0 + (at / 3) as f32 * 84.0,
            ];
            let cell = Cell::new([place[0], place[1], 96.0, 80.0], Look::Card, "tile");
            sheet.cells.push(cell.does(Act::Close));
        }
        let go = |from, way| sheet.go(Some(from), way);
        assert_eq!(go(6, Way::Down), Some(9), "the tile below");
        assert_eq!(go(10, Way::Up), Some(7));
        assert_eq!(go(0, Way::Down), Some(1), "and the menu goes on");
        assert_eq!(go(2, Way::Right), Some(6));
    }

    #[test]
    fn what_is_scrolled_away_is_not_under_the_pointer() {
        let sheet = grid();
        assert_eq!(sheet.at([10.0, 50.0], 0.0), Some(1));
        assert_eq!(sheet.at([10.0, 50.0], 100.0), Some(4));
        assert_eq!(sheet.at([255.0, 10.0], 100.0), Some(0), "the header stays");
        assert_eq!(sheet.at([10.0, 20.0], 100.0), None);
        assert_eq!(sheet.at([10.0, 195.0], 0.0), None, "below the view");
        assert_eq!(sheet.show(9, 0.0), 144.0);
        assert_eq!(sheet.show(1, 144.0), 0.0);
        assert_eq!(sheet.show(0, 50.0), 50.0);
    }

    #[test]
    fn a_panel_stands_beside_the_bar_and_inside_the_screen() {
        let area = [0.0, 0.0, 1000.0, 700.0];
        let bar = [100.0, 620.0, 800.0, 60.0];
        let size = [300.0, 200.0];
        assert_eq!(
            beside(bar, 500.0, size, "bottom", area, 6.0),
            [350.0, 414.0]
        );
        assert_eq!(beside(bar, 110.0, size, "bottom", area, 6.0)[0], 100.0);
        assert_eq!(beside(bar, 890.0, size, "bottom", area, 6.0)[0], 600.0);
        let small = [470.0, 620.0, 60.0, 60.0];
        assert_eq!(beside(small, 500.0, size, "bottom", area, 6.0)[0], 350.0);
        let left = [10.0, 100.0, 60.0, 500.0];
        assert_eq!(beside(left, 120.0, size, "left", area, 6.0), [76.0, 100.0]);
    }
}
