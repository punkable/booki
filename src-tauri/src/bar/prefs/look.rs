//! The page of how the dock looks: itself over a piece of desktop, and under
//! it its colour, what it is made of, its shape and how it moves.
use super::super::layout::{layout, Measures};
use super::super::sheet::{Act, Box4, Cell, Kind, Look};
use super::super::skin::{skin, Skin, STYLES};
use super::super::tiles::{pictures_of, tiles, Picture, Tile};
use super::build::{put, words, Build};
use super::{themes, Pref};
use crate::colour::{hex, parse, seen};
use crate::config::Config;
use serde_json::{json, Value};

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
}

impl Sample {
    pub(crate) fn upright(&self) -> bool {
        matches!(self.edge.as_str(), "left" | "right")
    }
    /// How big it is seen in this room.
    pub(crate) fn fits(&self, [w, h]: [f32; 2]) -> f32 {
        let (long, deep) = if self.upright() { (h, w) } else { (w, h) };
        ((long - 24.0) / self.long.max(1.0))
            .min(deep / self.depth / 1.25)
            .min(1.0)
    }
}

impl Build<'_> {
    /// The dock these settings make.
    pub(crate) fn sample(&self, now: &Value) -> Option<Box<Sample>> {
        let cfg: Config = serde_json::from_value(now.clone()).ok()?;
        let all = tiles(&cfg, self.eyes.around, self.eyes.now, self.words);
        let lengths: Vec<_> = all.iter().map(|tile| tile.length).collect();
        let upright = matches!(cfg.edge.as_str(), "left" | "right");
        let how = Measures {
            size: cfg.icon_size as f32,
            gap: cfg.spacing as f32,
            compact: cfg.compact,
            vertical: upright,
            scrolls: true,
        };
        let made = layout(&lengths, how, 1.0e6, "center");
        Some(Box::new(Sample {
            places: made.places.iter().map(|one| [one.at, one.length]).collect(),
            size: made.size,
            depth: made.depth,
            long: made.length,
            pad: made.pad,
            skin: skin(&cfg, self.eyes.world, self.eyes.now.hour.into()),
            edge: cfg.edge,
            dots: cfg.show_indicators,
            pictures: all.iter().flat_map(pictures_of).collect(),
            tiles: all,
        }))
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

pub(super) fn page(to: &mut Build) {
    to.title("palette", to.t("tab.appearance"), to.t("lookPage.hint"));
    let picture = to.eyes.world.wallpaper.as_ref();
    let accent = picture.and_then(|one| one.accent.as_deref());
    let colours = picture.map_or(&[][..], |one| one.colours.as_slice());
    let all = themes::all(accent, colours);
    let worn = themes::worn(to.now, &all);
    let making = to.state.making || worn.is_none();
    let style = to.text("surfaceStyle", "glass").to_string();

    // It wears what is being tried.
    let tried = to.state.trying.as_ref();
    let shown = tried.map_or_else(|| to.now.clone(), |(patch, _)| to.with(patch));
    let upright = matches!(to.text("edge", "bottom"), "left" | "right");
    let [x, y, wide, tall] = to.stage(&shown, if upright { 300.0 } else { 210.0 });
    let name = match tried {
        Some((_, name)) => to.words.with("themes.trying", "name", name),
        None => {
            let theme = worn.filter(|_| !making).map(|at| &all[at]);
            let stuff = to.words.get(&format!("finish.{style}"));
            format!("{} · {stuff}", themes::name(theme, to.words))
        }
    };
    let mut end = x + wide;
    let mut button = |to: &mut Build, glyph, key, act| {
        let says = to.t(key);
        let long = (to.measure)(says, 13.0, 600) + 46.0;
        end -= long;
        let look = Look::Button {
            glyph,
            kind: Kind::Plain,
        };
        let act = Act::Pref(Pref::Do(act, String::new()));
        to.push(Cell::new([end, y + tall + 10.0, long, 32.0], look, says).does(act));
        end -= 8.0;
    };
    button(to, "sparkles", "themes.surprise", "surprise");
    if to.state.before.is_some() {
        button(to, "undo", "themes.back", "look-back");
    }
    let place = [x + 2.0, y + tall + 10.0, (end - x).max(60.0), 32.0];
    to.push(Cell::new(place, words(13.0, true, false), name));
    to.y += 60.0;

    let hint = if all[0].desk {
        "themes.hintDesk"
    } else {
        "themes.hint"
    };
    to.section_that("palette", to.t("themes.title"), to.t(hint));
    let many = ((to.wide - 20.0) / 108.0).floor().clamp(3.0, 6.0);
    let side = (to.wide - 32.0 - 10.0 * (many - 1.0)) / many;
    let rows = (12.0 / many).ceil();
    let [x, y, ..] = to.row(rows * 92.0 + 18.0);
    for at in 0..12 {
        let theme = all.get(at);
        let place = [
            x + 16.0 + (at as f32 % many) * (side + 10.0),
            y + 14.0 + (at as f32 / many).floor() * 92.0,
            side,
            82.0,
        ];
        let name = themes::name(theme, to.words);
        let cell = match theme {
            Some(theme) => {
                let mut cfg = to.with(&theme.patch);
                cfg["surfaceStyle"] = "acrylic".into();
                cfg["reduceTransparency"] = false.into();
                let cfg: Config = serde_json::from_value(cfg).unwrap_or_default();
                let skin = skin(&cfg, to.eyes.world, 12);
                let look = Look::Theme(skin.fill.0, skin.accent, theme.desk);
                let act = Act::Pref(Pref::Wear(theme.patch.clone(), name.into()));
                let on = worn == Some(at) && !making;
                Cell::new(place, look, name).does(act).chosen(on)
            }
            None => {
                let mine = if making {
                    parse(to.text("accent", ""))
                } else {
                    parse(&to.state.mine)
                };
                let act = Act::Pref(Pref::Do("own", String::new()));
                let cell = Cell::new(place, Look::Mine(mine), name);
                cell.does(act).chosen(making)
            }
        };
        to.push(cell);
    }
    if making {
        own(to);
    }

    to.section_that("material", to.t("finish.title"), to.t("finish.desc"));
    materials(to, &style);
    let reduced = to.on("reduceTransparency", false) || !to.eyes.world.transparency;
    if style == "mica" && !to.eyes.mica {
        to.notice(0, to.t("finish.micaOld"), None);
    }
    if reduced && style != "solid" {
        to.notice(0, to.t("finish.reduced"), None);
    }
    if ["glass", "acrylic", "clear"].contains(&style.as_str()) {
        let now = to.number("materialStrength", 60.0);
        let says = format!("{now:.0}%");
        let texts = (to.t("dock.intensity"), to.t("finish.densityHint"), says);
        to.slider("materialStrength", (now, [0.0, 100.0, 1.0]), texts);
    }
    if style != "none" {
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
    let now = to.text("theme", "system");
    let options = [
        ("system", to.t("theme.system")),
        ("light", to.t("theme.light")),
        ("dark", to.t("theme.dark")),
        ("auto", to.t("theme.auto")),
    ];
    to.segments("theme", now, (to.t("ap.theme"), ""), &options);

    to.section("grid", to.t("look.shape"));
    for (path, key, usual, range) in [
        ("iconSize", "ap.iconSize", 48.0, [28.0, 80.0, 4.0]),
        ("spacing", "ap.spacing", 6.0, [0.0, 20.0, 1.0]),
        ("cornerRadius", "ap.radius", 12.0, [0.0, 24.0, 1.0]),
    ] {
        let now = to.number(path, usual);
        to.slider(path, (now, range), (to.t(key), "", format!("{now:.0} px")));
    }

    to.section("sliders", to.t("look.moves"));
    to.toggle("magnification", true, to.t("be.magnify"), "");
    if to.on("magnification", true) {
        let now = (to.number("zoom", 1.25) * 100.0)
            .round()
            .clamp(110.0, 150.0);
        let texts = (to.t("be.zoom"), "", format!("{now:.0}%"));
        to.slider("zoom", (now / 100.0, [1.1, 1.5, 0.05]), texts);
        let now = to.text("magnifyStyle", "smooth");
        let options = [
            ("spring", to.t("anim.springShort")),
            ("smooth", to.t("anim.smoothShort")),
            ("off", to.t("anim.offShort")),
        ];
        to.segments("magnifyStyle", now, (to.t("be.anim"), ""), &options);
    }
    to.toggle("showLabels", true, to.t("be.showLabels"), "");
    to.toggle("showIndicators", true, to.t("be.showIndicators"), "");
    // Only for who changed them before, so it can be undone.
    if to.on("compact", false) {
        to.toggle("compact", false, to.t("ap.compact"), to.t("ap.compactHint"));
    }
    if to.on("reduceTransparency", false) {
        let texts = (
            to.t("overhaul.reduceTransparency"),
            to.t("overhaul.reduceTransparencyHint"),
        );
        to.toggle("reduceTransparency", false, texts.0, texts.1);
    }
    if ["glass", "acrylic"].contains(&style.as_str()) && !to.on("nativeMaterial", true) {
        let texts = (to.t("ap.nativeMaterial"), to.t("ap.nativeMaterialHint"));
        to.toggle("nativeMaterial", true, texts.0, texts.1);
    }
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

fn materials(to: &mut Build, now: &str) {
    let many = if to.wide < 480.0 { 2 } else { 3 };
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
        let patch = json!({ "surfaceStyle": style, "reduceTransparency": false });
        let cfg: Config = serde_json::from_value(to.with(&patch)).unwrap_or_default();
        let look = skin(&cfg, to.eyes.world, 12);
        let place = [
            x + 16.0 + (at % many) as f32 * (side + 10.0),
            y + 14.0 + (at / many) as f32 * (tall + 10.0),
            side,
            tall,
        ];
        let name = to.words.get(&format!("finish.{style}"));
        let shown = Look::Stuff {
            style,
            fill: look.fill,
            line: look.line,
        };
        let act = Act::Pref(Pref::Set("surfaceStyle", style.into()));
        let cell = Cell::new(place, shown, name);
        let cell = cell.says(to.words.get(&format!("finish.{style}Hint")));
        to.push(cell.chosen(style == now).does(act));
    }
}
