//! The page of how the dock looks: itself over a piece of desktop, and under
//! it its colour, what it is made of, its shape and how it moves.
use super::super::layout::{layout, Layout, Measures};
use super::super::sheet::{Act, Box4, Cell, Kind, Look};
use super::super::shows::Show;
use super::super::skin::{skin, Skin, STYLES};
use super::super::tiles::{pictures_of, tiles, Face, Picture, Tile};
use super::super::words::Words;
use super::build::{put, words, Build, IN};
use super::{themes, Eyes, Pref};
use crate::colour::{hex, parse, seen};
use crate::config::Config;
use serde_json::{json, Value};

/// How many looks of one's own are kept.
pub(crate) const MOST: usize = 12;

/// The bar, to be painted as it is, smaller when it has to be.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Sample {
    pub tiles: Vec<Tile>,
    pub pictures: Vec<Picture>,
    /// Where each one begins and how long it is.
    pub places: Vec<[f32; 2]>,
    /// The icon, the bar's depth and length, and what is around the icons.
    pub size: f32,
    pub depth: f32,
    pub long: f32,
    pub pad: [f32; 2],
    pub skin: Skin,
    pub edge: String,
    pub dots: bool,
    /// What the pointer does to its icons.
    pub under: Under,
    /// It keeps how big it is whatever the size of its icons, to see it.
    pub steady: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Under {
    pub zoom: f32,
    pub springy: bool,
    pub calm: bool,
    pub names: bool,
}

/// The depth of the bar with its biggest icons, for one that keeps its size.
const DEEPEST: f32 = 100.0;

impl Sample {
    pub(crate) fn upright(&self) -> bool {
        matches!(self.edge.as_str(), "left" | "right")
    }
    /// How big it is seen in this room.
    pub(crate) fn fits(&self, [w, h]: [f32; 2]) -> f32 {
        let (long, deep) = if self.upright() { (h, w) } else { (w, h) };
        let depth = if self.steady { DEEPEST } else { self.depth };
        ((long - 24.0) / self.long.max(1.0))
            .min(deep / depth / 1.25)
            .min(1.0)
    }
}

fn laid(cfg: &Config, all: &[Tile]) -> Layout {
    let lengths: Vec<_> = all.iter().map(|tile| tile.length).collect();
    let how = Measures {
        size: cfg.icon_size as f32,
        gap: cfg.spacing as f32,
        compact: cfg.compact,
        vertical: matches!(cfg.edge.as_str(), "left" | "right"),
        scrolls: true,
    };
    layout(&lengths, how, 1.0e6, "center")
}

/// As many tiles as there is room for, whole: those of the middle are left out,
/// and never two lines together. Smaller ones would hide what a size does.
fn shortened(cfg: &Config, mut all: Vec<Tile>, room: f32) -> Vec<Tile> {
    while all.len() > 3 && laid(cfg, &all).length > room {
        all.remove(all.len() / 2);
        let line = |tile: &Tile| matches!(tile.face, Face::Line);
        all.dedup_by(|one, last| line(one) && line(last));
    }
    all
}

/// What was changed last in Appearance, and what it was before.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Changed {
    pub key: String,
    pub before: Value,
    /// The name of what was put on, when it is a colour or a whole look.
    pub name: String,
}

/// What a change is seen by in the viewer, when it is something that moves.
pub(crate) fn show_of(key: &str, now: &Value, animates: bool) -> Option<Show> {
    match key {
        "animations" if animates && now[key] != false => Some(Show::Flows),
        "animations" => Some(Show::Cuts),
        "springs" if animates && now["animations"] != false => Some(Show::Flows),
        "magnification" | "zoom" | "magnifyStyle" | "showLabels" => Some(Show::Passes),
        _ => None,
    }
}

/// What it does, told in a line with what it is now.
fn told(changed: &Changed, now: &Value, words: &Words) -> String {
    let key = changed.key.as_str();
    let value = &now[key];
    let says = |one: &str| words.get(&format!("says.{one}")).to_string();
    match key {
        "colour" | "whole" => words.with(&format!("says.{key}"), "name", &changed.name),
        "surfaceStyle" => {
            let style = value.as_str().unwrap_or("ink");
            let name = words.of("finish", style, "ink");
            format!("{name}. {}.", words.get(&format!("finish.{style}Hint")))
        }
        "theme" | "surfaceColor" | "magnifyStyle" => {
            says(&format!("{key}.{}", value.as_str().unwrap_or("auto")))
        }
        "iconSize" | "spacing" | "cornerRadius" | "materialStrength" | "zoom" => {
            let now = value.as_f64().unwrap_or(0.0);
            let more = now >= changed.before.as_f64().unwrap_or(0.0);
            let many = match key {
                "zoom" => format!("{:.0}%", now * 100.0),
                "materialStrength" => format!("{now:.0}%"),
                _ => format!("{now:.0} px"),
            };
            let way = if more { "more" } else { "less" };
            words.with(&format!("says.{key}.{way}"), "n", &many)
        }
        "animations" | "springs" | "appTiles" | "magnification" | "showLabels"
        | "showIndicators" => {
            let on = value
                .as_bool()
                .unwrap_or(!changed.before.as_bool().unwrap_or(false));
            says(&format!("{key}.{}", if on { "on" } else { "off" }))
        }
        "own" => says("own"),
        _ => says("other"),
    }
}

/// The bar these settings make, with these tiles.
pub(crate) fn sample_of(cfg: &Config, all: Vec<Tile>, eyes: &Eyes) -> Box<Sample> {
    let made = laid(cfg, &all);
    Box::new(Sample {
        places: made.places.iter().map(|one| [one.at, one.length]).collect(),
        size: made.size,
        depth: made.depth,
        long: made.length,
        pad: made.pad,
        skin: skin(cfg, eyes.world, eyes.now.hour.into()),
        edge: cfg.edge.clone(),
        dots: cfg.show_indicators,
        under: Under {
            zoom: if cfg.magnification { cfg.zoom } else { 1.0 },
            springy: cfg.magnify_style == "spring",
            calm: !(eyes.world.animates && cfg.animations),
            names: cfg.show_labels,
        },
        steady: false,
        pictures: all.iter().flat_map(pictures_of).collect(),
        tiles: all,
    })
}

/// The first few of what is pinned, for a bar that is seen small.
fn few(now: &Value) -> Config {
    let mut cfg: Config = serde_json::from_value(now.clone()).unwrap_or_default();
    cfg.pinned
        .retain(|pin| matches!(pin.kind.as_str(), "app" | "folder" | "group" | "file"));
    cfg.pinned.truncate(4);
    if cfg.pinned.is_empty() {
        // Nothing yet: what it could have.
        let bin = json!([{ "id": "bin", "name": "", "path": "", "kind": "trash" }]);
        cfg.pinned = serde_json::from_value(bin).unwrap_or_default();
    }
    cfg.edge = "bottom".into();
    cfg.show_indicators = false;
    cfg
}

impl Build<'_> {
    /// The dock these settings make.
    pub(crate) fn sample(&self, now: &Value) -> Option<Box<Sample>> {
        let cfg: Config = serde_json::from_value(now.clone()).ok()?;
        let all = tiles(&cfg, self.eyes.around, self.eyes.now, self.words);
        Some(sample_of(&cfg, all, &self.eyes))
    }

    /// A few of its tiles in this look. `base` is what they are without it.
    fn worn(&self, base: &(Config, Vec<Tile>), patch: &Value) -> Box<Sample> {
        let mut cfg = serde_json::to_value(&base.0).unwrap_or_default();
        for (key, value) in patch.as_object().into_iter().flatten() {
            put(&mut cfg, key, value.clone());
        }
        let cfg: Config = serde_json::from_value(cfg).unwrap_or_else(|_| base.0.clone());
        sample_of(&cfg, base.1.clone(), &self.eyes)
    }

    /// The settings with something else in them.
    pub(crate) fn with(&self, patch: &Value) -> Value {
        let mut now = self.now.clone();
        for (key, value) in patch.as_object().into_iter().flatten() {
            put(&mut now, key, value.clone());
        }
        now
    }

    /// The dock on its desktop, in a box of its own.
    pub(crate) fn stage(&mut self, now: &Value, tall: f32) -> Box4 {
        let at = [self.x, self.y, self.wide, tall];
        if let Some(sample) = self.sample(now) {
            self.push(Cell::new(at, Look::Stage(sample), ""));
        }
        self.y += tall;
        at
    }
}

/// What a whole look is made of.
pub(crate) const LOOK: [&str; 15] = [
    "surfaceStyle",
    "materialStrength",
    "surfaceColor",
    "surfaceTint",
    "colorSource",
    "accent",
    "theme",
    "iconSize",
    "spacing",
    "cornerRadius",
    "magnification",
    "zoom",
    "magnifyStyle",
    "springs",
    "appTiles",
];
/// How it looks now, to come back to it or to keep it.
pub(crate) fn look_of(now: &Value) -> Value {
    let all = LOOK.map(|key| (key.to_string(), now[key].clone()));
    Value::Object(
        all.into_iter()
            .filter(|(_, value)| !value.is_null())
            .collect(),
    )
}
fn alike(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() < 0.001,
        _ => a == b,
    }
}
/// Whether the dock wears all of a look.
pub(crate) fn wears(now: &Value, patch: &Value) -> bool {
    let mut all = patch.as_object().into_iter().flatten();
    // A colour of one's own is only told when it is used.
    let own = now["colorSource"] == "custom";
    all.all(|(key, value)| (key == "accent" && !own) || alike(&now[key], value))
}

/// Looks that are whole: a colour, a material, a shape and a way to move.
fn styles() -> [(&'static str, Value); 7] {
    let of = |[style, fill, source, accent, theme]: [&str; 5],
              [icon, gap, round]: [u32; 3],
              zoom: f64| {
        json!({
            "surfaceStyle": style, "materialStrength": 60, "surfaceColor": fill, "surfaceTint": "",
            "colorSource": source, "accent": accent, "theme": theme, "iconSize": icon,
            "spacing": gap, "cornerRadius": round, "magnification": zoom > 1.0,
            "zoom": if zoom > 1.0 { zoom } else { 1.25 }, "magnifyStyle": "smooth",
            "appTiles": false, "springs": false,
        })
    };
    let mut dew = of(
        ["dew", "auto", "wallpaper", "#dfaa75", "system"],
        [48, 9, 18],
        1.0,
    );
    dew["springs"] = true.into();
    [
        (
            "booki",
            of(
                ["ink", "auto", "custom", "#dfaa75", "system"],
                [48, 8, 17],
                1.0,
            ),
        ),
        ("dew", dew),
        (
            "windows",
            of(
                ["ink", "accent", "windows", "#dfaa75", "system"],
                [40, 4, 8],
                1.0,
            ),
        ),
        (
            "desk",
            of(
                ["solid", "wallpaper", "wallpaper", "#dfaa75", "system"],
                [48, 8, 18],
                1.0,
            ),
        ),
        (
            "air",
            of(
                ["none", "auto", "custom", "#dfaa75", "system"],
                [56, 10, 12],
                1.4,
            ),
        ),
        (
            "ink",
            of(
                ["solid", "auto", "custom", "#8d96a3", "dark"],
                [44, 6, 22],
                1.0,
            ),
        ),
        (
            "candy",
            of(
                ["glass", "accent", "custom", "#e8639b", "light"],
                [52, 8, 24],
                1.35,
            ),
        ),
    ]
}

/// The whole looks by themselves, for who has only begun.
pub(super) fn whole_looks(to: &mut Build) {
    let base = few(to.now);
    let faces = tiles(&base, to.eyes.around, to.eyes.now, to.words);
    let base = (base, faces);
    // Two whole rows of them.
    let presets = || styles().into_iter().take(6);
    let many = if to.wide < 600.0 { 2 } else { 3 };
    let side = (to.wide - 12.0 * (many as f32 - 1.0)) / many as f32;
    let count = presets().count();
    for (nth, (id, patch)) in presets().enumerate() {
        let name = to.words.get(&format!("styles.{id}"));
        let place = [
            to.x + (nth % many) as f32 * (side + 12.0),
            to.y + (nth / many) as f32 * 128.0,
            side,
            118.0,
        ];
        let look = Look::Theme(to.worn(&base, &patch), false);
        let on = wears(to.now, &patch);
        let act = Act::Pref(Pref::Wear(patch, name.into()));
        to.push(Cell::new(place, look, name).does(act).chosen(on));
    }
    to.y += count.div_ceil(many) as f32 * 128.0 + 12.0;
}

/// As many cards in a row as there is room for: their side and how many.
fn cards(to: &Build) -> (f32, usize) {
    let wide = to.part();
    let many = ((wide - 22.0) / 150.0).floor().clamp(2.0, 6.0);
    // Twelve of them: no row is left with one.
    let many = if many == 5.0 { 4.0 } else { many };
    ((wide - 32.0 - 10.0 * (many - 1.0)) / many, many as usize)
}

pub(super) fn page(to: &mut Build) {
    let picture = to.eyes.world.wallpaper.as_ref();
    let accent = picture.and_then(|one| one.accent.as_deref());
    let colours = picture.map_or(&[][..], |one| one.colours.as_slice());
    let all = themes::all(accent, colours);
    let worn = themes::worn(to.now, &all);
    let making = to.state.making || worn.is_none();
    let style = to.text("surfaceStyle", "glass").to_string();
    let mine = super::build::at(to.now, "looks").as_array().cloned();
    let mine = mine.unwrap_or_default();

    // Beside the title: what is done to all of it.
    let (x, y, wide) = (to.x, to.y, to.wide);
    let mut end = x + wide;
    let changed = to.state.before.as_ref();
    let changed = changed.is_some_and(|before| !wears(to.now, before));
    // The way back has its room from the beginning: when it comes, nothing of
    // the page moves.
    let buttons = [
        ("sparkles", "themes.surprise", "surprise", true),
        ("undo", "themes.back", "look-back", changed),
    ];
    for (glyph, key, act, there) in buttons {
        let says = to.t(key);
        let long = (to.measure)(says, 13.0, 600) + 46.0;
        end -= long;
        let look = Look::Button {
            glyph,
            kind: Kind::Plain,
        };
        let act = Act::Pref(Pref::Do(act, String::new()));
        if there {
            to.push(Cell::new([end, y + 6.0, long, 32.0], look, says).does(act));
        }
        end -= 8.0;
    }
    to.wide = (end - x).max(200.0);
    to.title("palette", to.t("tab.appearance"), to.t("lookPage.hint"));
    to.wide = wide;
    to.y -= 8.0;

    // It wears what is being tried, and stays while the rest scrolls.
    let tried = to.state.trying.as_ref();
    let shown = tried.map_or_else(|| to.now.clone(), |(patch, _)| to.with(patch));
    let tall = (to.high * 0.27).clamp(104.0, 210.0);
    let at = [to.x, to.y, to.wide, tall];
    let [x, y, ..] = at;
    if let Ok(cfg) = serde_json::from_value::<Config>(shown.clone()) {
        let mut all = tiles(&cfg, to.eyes.around, to.eyes.now, to.words);
        let empty = sample_of(&cfg, Vec::new(), &to.eyes);
        let room = if empty.upright() { tall } else { to.wide };
        let part = (if empty.upright() { to.wide } else { tall } / DEEPEST / 1.25).min(1.0);
        all = shortened(&cfg, all, (room - 24.0) / part);
        // The dots are under what is open: there has to be something.
        let dots = to
            .state
            .changed
            .as_ref()
            .is_some_and(|one| one.key == "showIndicators");
        if dots && all.iter().all(|tile| tile.running == 0) {
            let some = all.iter_mut().filter(|tile| tile.grows()).take(3);
            some.enumerate()
                .for_each(|(nth, tile)| tile.running = 1 + nth as u8 % 2);
        }
        let mut sample = sample_of(&cfg, all, &to.eyes);
        sample.steady = true;
        to.push(Cell::new(at, Look::Stage(sample), ""));
    }
    to.y += tall;
    let name = match tried {
        Some((_, name)) => to.words.with("themes.trying", "name", name),
        None => {
            let theme = worn.filter(|_| !making).map(|at| &all[at]);
            let stuff = to.words.of("finish", &style, "glass");
            format!("{} · {stuff}", themes::name(theme, to.words))
        }
    };
    let long = ((to.measure)(&name, 12.0, 600) + 24.0).min(wide - 20.0);
    to.push(Cell::new(
        [x + 10.0, y + 10.0, long, 24.0],
        Look::Caption,
        name,
    ));
    // What it is that was just changed, in words, and to see it again.
    let changed = to.state.changed.as_ref();
    let says = match (tried, changed) {
        (Some(_), _) => to.t("says.trying").to_string(),
        (_, Some(changed)) => told(changed, to.now, to.words),
        _ => to.t("says.nothing").to_string(),
    };
    let animates = to.eyes.world.animates;
    let again = changed.is_some_and(|one| show_of(&one.key, to.now, animates).is_some());
    let mut end = x + wide;
    if again && tried.is_none() {
        let says = to.t("says.again");
        let long = (to.measure)(says, 13.0, 600) + 44.0;
        end -= long;
        let look = Look::Button {
            glyph: "play",
            kind: Kind::Plain,
        };
        let does = Act::Pref(Pref::Do("look-again", String::new()));
        to.push(Cell::new([end, to.y + 8.0, long, 32.0], look, says).does(does));
        end -= 8.0;
    }
    let mark = [x + 4.0, to.y + 16.0, 16.0, 16.0];
    to.push(Cell::new(mark, Look::Mark("sparkles", Kind::Primary), ""));
    let room = end - x - 28.0;
    let high = to.tall(&says, 13.0, room).min(34.0);
    let place = [x + 28.0, to.y + 7.0 + (34.0 - high) / 2.0, room, high + 1.0];
    to.push(Cell::new(place, words(13.0, false, false), says));
    to.y += 48.0;
    to.pin();
    to.y += 10.0;

    let base = few(to.now);
    let faces = tiles(&base, to.eyes.around, to.eyes.now, to.words);
    let base = (base, faces);
    let (side, many) = cards(to);
    let grid = |nth: usize, [x, y]: [f32; 2], tall: f32| {
        [
            x + 16.0 + (nth % many) as f32 * (side + 10.0),
            y + 14.0 + (nth / many) as f32 * (tall + 10.0),
            side,
            tall,
        ]
    };

    to.section_that("sparkles", to.t("styles.title"), to.t("styles.hint"));
    let presets = styles();
    let room = mine.len() < MOST;
    let count = presets.len() + mine.len() + usize::from(room);
    let [x, y, ..] = to.row(count.div_ceil(many) as f32 * 108.0 + 18.0);
    let mut nth = 0;
    let mut next = || {
        nth += 1;
        grid(nth - 1, [x, y], 98.0)
    };
    for (id, patch) in presets {
        let name = to.words.get(&format!("styles.{id}"));
        let look = Look::Theme(to.worn(&base, &patch), false);
        let on = wears(to.now, &patch);
        let act = Act::Pref(Pref::Wear(patch, name.into()));
        to.push(Cell::new(next(), look, name).does(act).chosen(on));
    }
    for (at, one) in mine.iter().enumerate() {
        let name = one["name"].as_str().unwrap_or("");
        let patch = look_of(&one["look"]);
        let look = Look::Theme(to.worn(&base, &patch), false);
        let place = next();
        let on = wears(to.now, &patch);
        let act = Act::Pref(Pref::Wear(patch, name.into()));
        to.push(Cell::new(place, look, name).does(act).chosen(on));
        let gone = [place[0] + side - 26.0, place[1] + 6.0, 20.0, 20.0];
        let act = Act::Pref(Pref::Do("look-gone", at.to_string()));
        let says = to.words.with("styles.forget", "name", name);
        to.push(Cell::new(gone, Look::Off, says).does(act));
    }
    if room {
        let act = Act::Pref(Pref::Do("look-keep", String::new()));
        let name = to.t("styles.keep");
        to.push(Cell::new(next(), Look::New, name).does(act).chosen(false));
    }

    let hint = if all[0].desk {
        "themes.hintDesk"
    } else {
        "themes.hint"
    };
    to.section_that("palette", to.t("themes.title"), to.t(hint));
    colours_row(to, &all, worn.filter(|_| !making));
    if making {
        own(to);
    }
    let now = to.text("theme", "system").to_string();
    let options = [
        ("system", to.t("theme.system")),
        ("light", to.t("theme.light")),
        ("dark", to.t("theme.dark")),
        ("auto", to.t("theme.auto")),
    ];
    to.segments("theme", &now, (to.t("ap.theme"), ""), &options);
    if style != "none" {
        fill(to);
    }

    to.section_that("material", to.t("finish.title"), to.t("finish.desc"));
    materials(to, &style, &base);
    let world = to.eyes.world;
    let reduced = to.on("reduceTransparency", false);
    if style != "solid" || reduced {
        if world.high_contrast {
            to.notice(0, to.t("finish.contrast"), None);
        } else if !world.transparency {
            to.notice(0, to.t("finish.reduced"), None);
        } else {
            to.toggle(
                "reduceTransparency",
                false,
                to.t("overhaul.reduceTransparency"),
                to.t("overhaul.reduceTransparencyHint"),
            );
        }
    }
    if !world.high_contrast
        && world.transparency
        && !reduced
        && ["ink", "dew", "glass"].contains(&style.as_str())
    {
        if world.host_blur {
            to.toggle(
                "nativeMaterial",
                true,
                to.t("ap.nativeMaterial"),
                to.t("ap.nativeMaterialHint"),
            );
        } else {
            to.notice(0, to.t("finish.noBlur"), None);
        }
        let now = to.number("materialStrength", 60.0);
        let says = format!("{now:.0}%");
        let texts = (to.t("dock.intensity"), to.t("finish.densityHint"), says);
        to.slider("materialStrength", (now, [0.0, 100.0, 1.0]), texts);
    }

    to.section("grid", to.t("look.shape"));
    for (path, key, usual, range) in [
        ("iconSize", "ap.iconSize", 48.0, [28.0, 80.0, 4.0]),
        ("spacing", "ap.spacing", 6.0, [0.0, 20.0, 1.0]),
        ("cornerRadius", "ap.radius", 12.0, [0.0, 24.0, 1.0]),
    ] {
        let now = to.number(path, usual);
        to.slider(path, (now, range), (to.t(key), "", format!("{now:.0} px")));
    }

    // Windows' own switch goes first: then there is nothing to choose.
    let animates = to.eyes.world.animates;
    let hint = to.t(if animates {
        "motion.hint"
    } else {
        "motion.windows"
    });
    if animates {
        to.toggle("animations", true, to.t("motion.title"), hint);
        if to.on("animations", true) {
            let texts = (to.t("motion.springs"), to.t("motion.springsHint"));
            to.toggle("springs", false, texts.0, texts.1);
        }
    } else {
        to.line(to.t("motion.title"), hint, [0.0; 2]);
    }
    to.toggle(
        "appTiles",
        false,
        to.t("look.tiles"),
        to.t("look.tilesHint"),
    );
    to.toggle("magnification", false, to.t("be.magnify"), "");
    if to.on("magnification", false) {
        let now = (to.number("zoom", 1.25) * 100.0)
            .round()
            .clamp(110.0, 150.0);
        let texts = (to.t("be.zoom"), "", format!("{now:.0}%"));
        to.slider("zoom", (now / 100.0, [1.1, 1.5, 0.05]), texts);
        let bounces = to.text("magnifyStyle", "smooth") == "spring";
        let next = if bounces { "smooth" } else { "spring" };
        let act = Act::Pref(Pref::Set("magnifyStyle", next.into()));
        to.switch(bounces, act, to.t("be.bounce"), "");
    }
    to.toggle("showLabels", true, to.t("be.showLabels"), "");
    to.toggle("showIndicators", true, to.t("be.showIndicators"), "");
    // Only for who changed them before, so it can be undone.
    if to.on("compact", false) {
        to.toggle("compact", false, to.t("ap.compact"), to.t("ap.compactHint"));
    }
}

/// How much of the colour the bar takes.
fn fill(to: &mut Build) {
    let now = to.text("surfaceColor", "auto").to_string();
    let mut options = vec![
        ("auto", to.t("surface.auto")),
        ("accent", to.t("surface.accent")),
        ("wallpaper", to.t("surface.wallpaper")),
    ];
    // One that was written by hand in an older build.
    let upper = now.to_uppercase();
    let mut chosen = now.as_str();
    if now.starts_with('#') {
        options.push(("#", &upper));
        chosen = "#";
    }
    to.segments(
        "surfaceColor",
        chosen,
        (to.t("surface.color"), ""),
        &options,
    );
}

/// The colours, one beside another, and one's own at the end. The one that is
/// worn says its name.
fn colours_row(to: &mut Build, all: &[themes::Theme], worn: Option<usize>) {
    const SIDE: f32 = 34.0;
    let step = SIDE + 10.0;
    let many = ((to.wide - 32.0 + 10.0) / step).floor().max(4.0) as usize;
    let rows = (all.len() + 1).div_ceil(many) as f32;
    let [x, y, wide, _] = to.row(rows * step + 44.0);
    let place = |nth: usize| {
        let (column, row) = ((nth % many) as f32, (nth / many) as f32);
        [x + 16.0 + column * step, y + 14.0 + row * step, SIDE, SIDE]
    };
    let world = to.eyes.world;
    let picture = world.wallpaper.as_ref();
    let picture = picture.and_then(|one| parse(one.accent.as_deref()?));
    let windows = world.accent.as_deref().and_then(parse);
    for (nth, theme) in all.iter().enumerate() {
        let colour = match theme.patch["colorSource"].as_str() {
            Some("wallpaper") => picture,
            Some("windows") => windows,
            _ => theme.patch["accent"].as_str().and_then(parse),
        };
        let name = themes::name(Some(theme), to.words);
        let look = Look::Swatch(colour.unwrap_or([0x80; 3]));
        let act = Act::Pref(Pref::Wear(theme.patch.clone(), name.into()));
        let cell = Cell::new(place(nth), look, name).does(act);
        to.push(cell.chosen(worn == Some(nth)));
    }
    // One's own, as it is or to be made.
    let last = place(all.len());
    let act = Act::Pref(Pref::Do("own", String::new()));
    let says = to.t("themes.own");
    let mine = match worn {
        None => parse(to.text("accent", "")),
        Some(_) => parse(&to.state.mine),
    };
    let look = mine.map_or(Look::Icon("dropper"), Look::Swatch);
    to.push(Cell::new(last, look, says).does(act).chosen(worn.is_none()));
    let name = themes::name(worn.map(|at| &all[at]), to.words);
    let under = [x + IN, y + 14.0 + rows * step - 2.0, wide - IN * 2.0, 20.0];
    to.push(Cell::new(under, words(12.5, false, true), name));
}

/// What the controls of a colour are called, for each colour there is to make.
pub(super) struct Hand {
    hue: &'static str,
    light: &'static str,
    code: &'static str,
    dropper: &'static str,
}
pub(super) const OWN: Hand = Hand {
    hue: "own.hue",
    light: "own.light",
    code: "own.code",
    dropper: "dropper",
};
/// The colour of one widget or group.
pub(super) const TINT: Hand = Hand {
    hue: "tint.hue",
    light: "tint.light",
    code: "tint.code",
    dropper: "dropper-tint",
};

fn own(to: &mut Build) {
    let now = parse(to.text("accent", "#dfaa75")).unwrap_or([223, 170, 117]);
    to.line(to.t("themes.own"), to.t("themes.ownHint"), [0.0, 0.0]);
    colour(to, &OWN, now);
}

/// A colour by eye: a strip of hues, one of light, any point of the screen
/// and its exact code.
pub(super) fn colour(to: &mut Build, hand: &Hand, now: crate::colour::Rgb) {
    let light = themes::light_of(now);
    let lch = seen(now);
    // A grey has no hue: the last one stays, so the strip does not jump.
    let hue = if lch.vivid > 0.012 {
        lch.hue
    } else {
        to.state.hue
    };
    let (x, wide) = (to.x + 16.0, to.wide - 32.0);
    let hues = (0..13).map(|at| themes::colour_at(at as f32 * 30.0, light));
    let lights = (0..9).map(|at| themes::colour_at(hue, at as f32 / 8.0));
    let strips = [
        ("pick.hue", hand.hue, hue / 360.0, hues.collect::<Vec<_>>()),
        ("pick.light", hand.light, light, lights.collect()),
    ];
    for (key, path, part, stops) in strips {
        let place = [x + 80.0, to.y, wide - 80.0, 28.0];
        let name = [x, to.y, 76.0, 28.0];
        to.push(Cell::new(name, words(12.5, false, true), to.t(key)));
        let look = Look::Strip(part, stops, now);
        let act = Act::Pref(Pref::Slide(path, [0.0, 1.0, 0.002]));
        let says = format!("{:.0}%", part * 100.0);
        to.push(Cell::new(place, look, to.t(key)).says(says).does(act));
        to.y += 36.0;
    }
    let field = [x, to.y + 2.0, 110.0, 32.0];
    let code = hex(now).to_uppercase();
    to.field(hand.code, field, to.t("ap.hex"), &code);
    let says = to.t("pick.screen");
    let long = ((to.measure)(says, 13.0, 600) + 46.0).min(wide - 120.0);
    let look = Look::Button {
        glyph: "dropper",
        kind: Kind::Plain,
    };
    let act = Act::Pref(Pref::Do(hand.dropper, String::new()));
    let place = [x + 120.0, to.y + 2.0, long, 32.0];
    to.push(Cell::new(place, look, says).does(act));
    to.y += 50.0;
}

fn materials(to: &mut Build, now: &str, base: &(Config, Vec<Tile>)) {
    let many = match to.wide {
        wide if wide < 640.0 => 2,
        wide if wide < 800.0 => 3,
        _ => 5,
    };
    let side = (to.wide - 32.0 - 10.0 * (many as f32 - 1.0)) / many as f32;
    let hints = STYLES.map(|style| {
        let hint = to.words.get(&format!("finish.{style}Hint"));
        to.tall(hint, 11.5, side - 24.0)
    });
    let hint = hints.into_iter().fold(0.0, f32::max);
    let tall = 104.0 + hint + 12.0;
    let rows = STYLES.len().div_ceil(many) as f32;
    let [x, y, ..] = to.row(rows * (tall + 10.0) + 18.0);
    for (at, style) in STYLES.into_iter().enumerate() {
        let patch = json!({ "surfaceStyle": style });
        let place = [
            x + 16.0 + (at % many) as f32 * (side + 10.0),
            y + 14.0 + (at / many) as f32 * (tall + 10.0),
            side,
            tall,
        ];
        let name = to.words.get(&format!("finish.{style}"));
        let shown = Look::Stuff(to.worn(base, &patch));
        let act = Act::Pref(Pref::Set("surfaceStyle", style.into()));
        let cell = Cell::new(place, shown, name);
        let cell = cell.says(to.words.get(&format!("finish.{style}Hint")));
        to.push(cell.chosen(style == now).does(act));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usual() -> Value {
        serde_json::to_value(Config::default()).unwrap()
    }
    fn wearing(patch: &Value) -> Value {
        let mut now = usual();
        for (key, value) in patch.as_object().unwrap() {
            put(&mut now, key, value.clone());
        }
        now
    }

    #[test]
    fn a_style_can_be_kept_and_each_is_its_own() {
        let all = styles();
        for (at, (id, patch)) in all.iter().enumerate() {
            let now = wearing(patch);
            // The settings take it as it is: nothing in it is of another kind.
            let cfg: Config = serde_json::from_value(now.clone()).expect(id);
            let back = serde_json::to_value(cfg).unwrap();
            assert!(wears(&back, patch), "{id}");
            for (other, (_, patch)) in all.iter().enumerate() {
                assert_eq!(wears(&back, patch), other == at, "{id}, {other}");
            }
            // What is kept of it is all of it.
            let kept = look_of(&back);
            assert!(wears(&wearing(&kept), patch), "{id}");
            assert_eq!(kept.as_object().unwrap().len(), LOOK.len(), "{id}");
        }
        assert!(wears(&usual(), &look_of(&usual())));
    }

    #[test]
    fn a_small_bar_shows_a_few_things_or_the_bin() {
        assert_eq!(few(&json!({})).pinned[0].kind, "trash");
        let pin = |id: &str, kind: &str| json!({ "id": id, "name": id, "path": "", "kind": kind });
        let mut now = usual();
        now["pinned"] = json!([
            pin("w", "widget"),
            pin("a", "app"),
            pin("b", "folder"),
            pin("c", "separator"),
            pin("d", "group"),
            pin("e", "app"),
            pin("f", "app")
        ]);
        let ids = few(&now).pinned.into_iter().map(|pin| pin.id);
        assert_eq!(ids.collect::<Vec<_>>(), ["a", "b", "d", "e"]);
    }

    #[test]
    fn each_change_says_what_it_does() {
        let changes = [
            ("theme", json!("light")),
            ("theme", json!("system")),
            ("theme", json!("dark")),
            ("theme", json!("auto")),
            ("surfaceColor", json!("auto")),
            ("surfaceColor", json!("accent")),
            ("surfaceColor", json!("wallpaper")),
            ("magnifyStyle", json!("spring")),
            ("magnifyStyle", json!("smooth")),
            ("surfaceStyle", json!("glass")),
            ("iconSize", json!(64)),
            ("iconSize", json!(28)),
            ("spacing", json!(20)),
            ("spacing", json!(0)),
            ("cornerRadius", json!(24)),
            ("cornerRadius", json!(0)),
            ("materialStrength", json!(100)),
            ("materialStrength", json!(0)),
            ("zoom", json!(1.5)),
            ("zoom", json!(1.1)),
            ("animations", json!(false)),
            ("animations", json!(true)),
            ("appTiles", json!(true)),
            ("appTiles", json!(false)),
            ("magnification", json!(true)),
            ("magnification", json!(false)),
            ("showLabels", json!(true)),
            ("showLabels", json!(false)),
            ("showIndicators", json!(true)),
            ("showIndicators", json!(false)),
            ("compact", json!(true)),
        ];
        for lang in ["en", "es", "pt", "fr", "de"] {
            let words = crate::bar::words::words(lang);
            let mut said = std::collections::HashSet::new();
            for (key, value) in &changes {
                let changed = Changed {
                    key: (*key).into(),
                    before: usual()[*key].clone(),
                    name: String::new(),
                };
                let mut now = usual();
                put(&mut now, key, value.clone());
                let says = told(&changed, &now, words);
                assert!(
                    !says.contains("says.") && !says.contains('{'),
                    "{lang}: {says}"
                );
                assert!(said.insert(says.clone()), "{lang}: twice {says}");
            }
        }
    }

    #[test]
    fn a_long_dock_shows_its_size_and_not_that_it_is_smaller() {
        let mut now = usual();
        let some =
            |n: usize| json!({ "id": n.to_string(), "kind": "app", "name": "A", "path": "a.exe" });
        now["pinned"] = (0..40).map(some).collect();
        let of = |size: u32| {
            let mut now = now.clone();
            now["iconSize"] = json!(size);
            let cfg: Config = serde_json::from_value(now).unwrap();
            let one = Tile {
                id: String::new(),
                length: super::super::super::layout::Length::Icon,
                face: Face::Welcome,
                name: String::new(),
                detail: String::new(),
                running: 0,
                waiting: false,
                count: 0,
            };
            let all = shortened(&cfg, vec![one; 40], 700.0);
            assert!(laid(&cfg, &all).length <= 700.0);
            all.len()
        };
        assert!(of(28) > of(48) && of(48) > of(80) && of(80) >= 3);
    }
}
