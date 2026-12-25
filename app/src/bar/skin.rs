//! What everything is painted with: colours, inks and lines, from what was
//! chosen and from what Windows says.
use crate::colour::{contrast, luminance, mix, parse, seen, shown, Lch, Rgb};
use crate::config::Config;
use serde::Deserialize;

/// Ink that is read on a light fill, and on a dark one.
const DARK_INK: Rgb = [0x1b, 0x1b, 0x1b];
const LIGHT_INK: Rgb = [0xf2, 0xf2, 0xf2];
const WHITE: Rgb = [255; 3];
const BLACK: Rgb = [0; 3];

/// A colour and how much of it covers what is behind (0–1).
pub(crate) type Tint = (Rgb, f32);

/// The desktop picture under the dock, as `wallpaper.rs` describes it.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub(crate) struct Picture {
    pub accent: Option<String>,
    /// The colours it is made of, the most first.
    #[serde(default)]
    pub colours: Vec<String>,
    #[serde(flatten)]
    edges: std::collections::HashMap<String, serde_json::Value>,
}

/// What Windows says of itself (`look.rs`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct World {
    pub accent: Option<String>,
    pub apps_light: bool,
    pub transparency: bool,
    /// Things move: Windows lets them and the person wants them to.
    pub animations: bool,
    /// What Windows says of it, whatever the person wants here.
    #[serde(skip)]
    pub animates: bool,
    /// They fade, and nothing grows or changes its shape.
    #[serde(skip)]
    pub simple: bool,
    pub high_contrast: bool,
    pub text_scale: f32,
    pub wallpaper: Option<Picture>,
    /// The picture of the desktop, for the previews of Settings: its file and
    /// when it was written.
    pub desktop: Option<String>,
}
impl World {
    /// As the person chose in Appearance; Windows' own switch goes first.
    pub(crate) fn follow(&mut self, motion: &str) {
        self.animations = self.animates && motion != "none";
        self.simple = motion == "simple";
    }
}
impl Default for World {
    fn default() -> Self {
        Self {
            accent: None,
            apps_light: false,
            transparency: true,
            animations: true,
            animates: true,
            simple: false,
            high_contrast: false,
            text_scale: 100.0,
            wallpaper: None,
            desktop: None,
        }
    }
}

/// What Windows itself draws behind a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Back {
    Nothing,
    /// Whatever is there, blurred.
    Blur,
    /// The same, with more colour than it has.
    Vivid,
    /// Mica: only the desktop picture, very blurred, whatever is over it.
    Wallpaper,
}

/// What the surface itself is like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Finish {
    Plain,
    /// Light runs along its edge, as on a real pane.
    Polished,
    /// The fine grain of Windows' acrylic.
    Grain,
}

/// Windows 11 has Mica; before it, it is the colour of the picture alone.
pub(crate) static MICA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Skin {
    /// The theme, for what is not on the fill itself.
    pub dark: bool,
    /// Text and glyphs on the fill.
    pub ink: Rgb,
    pub accent: Rgb,
    /// The accent for thin things: a dot, a line.
    pub mark: Rgb,
    /// Text on the accent.
    pub on_accent: Rgb,
    pub fill: Tint,
    pub line: Tint,
    /// What Windows puts behind the fill.
    pub back: Back,
    /// How much of the fill goes under what has words, when the bar itself is
    /// too thin for them to be read (0: nothing).
    pub under: f32,
    pub finish: Finish,
    pub radius: f32,
    pub tile_radius: f32,
}

impl Skin {
    /// Windows' high contrast.
    pub(crate) fn strong(&self) -> bool {
        self.line == (self.ink, 1.0)
    }
}

/// The styles, as they are offered.
pub(crate) const STYLES: [&str; 6] = ["glass", "acrylic", "mica", "clear", "solid", "none"];

#[derive(Clone, Copy, PartialEq)]
enum Style {
    /// A thin, polished pane: what is behind is blurred and vivid.
    Glass,
    /// Windows' own: dense and matt, with its grain.
    Acrylic,
    /// What is behind is seen as it is.
    Clear,
    /// Opaque, with the tones of the desktop picture.
    Mica,
    Solid,
    /// No bar: the icons alone.
    Bare,
}

fn style(cfg: &Config) -> Style {
    match cfg.surface_style.to_lowercase().as_str() {
        "acrylic" => Style::Acrylic,
        "clear" => Style::Clear,
        "mica" => Style::Mica,
        "solid" | "windows" => Style::Solid,
        "none" => Style::Bare,
        _ => Style::Glass,
    }
}

/// The style's own neutral with a touch of a colour.
fn tinted(colour: Rgb, dark: bool) -> Rgb {
    let Lch { vivid, hue, .. } = seen(colour);
    let vivid = (vivid / 0.12).min(1.0);
    shown(if dark {
        Lch {
            light: 0.235,
            vivid: 0.05 * vivid,
            hue,
        }
    } else {
        Lch {
            light: 0.955,
            vivid: 0.03 * vivid,
            hue,
        }
    })
}

/// White wins a near tie: it is what people expect on a strong colour.
pub(crate) fn text_on(colour: Rgb) -> Rgb {
    const WARM: Rgb = [0x24, 0x1a, 0x10];
    let white = contrast(WHITE, colour);
    if white >= 4.5 || white >= contrast(WARM, colour) {
        WHITE
    } else {
        WARM
    }
}

/// The accent, or the nearest shade of it that shows as a thin line.
fn mark(accent: Rgb, dark: bool) -> Rgb {
    let (surface, toward) = if dark {
        ([0x2c; 3], WHITE)
    } else {
        ([0xf3; 3], BLACK)
    };
    (0..25)
        .map(|step| mix(accent, toward, step as f32 * 0.04))
        .find(|shade| contrast(*shade, surface) >= 3.0)
        .unwrap_or(toward)
}

fn dark_now(theme: &str, system_dark: bool, hour: u32) -> bool {
    match theme {
        "light" => false,
        "dark" => true,
        "auto" => !(7..19).contains(&hour),
        _ => system_dark,
    }
}

/// The thinnest fill the ink can be read on, whatever is behind the glass.
fn legible(fill: Rgb, ink: Rgb, behind: [f32; 2]) -> f32 {
    let light = ink == LIGHT_INK;
    // Light ink fears a light backdrop, dark ink a dark one.
    let back = [behind[usize::from(light)].round() as u8; 3];
    // A widget's text sits on a plate of the ink itself.
    let plate = if light { 0.07 } else { 0.0 };
    (0..100)
        .map(|step| step as f32 / 100.0)
        .find(|alpha| contrast(ink, mix(mix(back, fill, *alpha), ink, plate)) >= 4.5)
        .unwrap_or(1.0)
}

/// The darkest and the lightest grey that can be behind the bar. One that
/// steps aside for windows only ever has the desktop picture there.
fn behind(cfg: &Config, picture: Option<&Picture>) -> [f32; 2] {
    let tones = (cfg.auto_hide_mode == "smart")
        .then(|| picture?.edges.get(cfg.edge.as_str()))
        .flatten();
    let tone = |name: &str| Some(tones?.get(name)?.as_f64()? as f32);
    match (tone("dark"), tone("light")) {
        (Some(dark), Some(light)) => [dark, light],
        _ => [0.0, 255.0],
    }
}

pub(crate) fn skin(cfg: &Config, world: &World, hour: u32) -> Skin {
    if world.high_contrast {
        // Windows' own rule: no glass, no soft greys, and every edge drawn.
        let dark = !world.apps_light;
        let (fill, ink, accent) = if dark {
            (BLACK, WHITE, [0x1a, 0xeb, 0xff])
        } else {
            (WHITE, BLACK, [0x00, 0x37, 0xda])
        };
        return Skin {
            dark,
            ink,
            accent,
            mark: accent,
            on_accent: text_on(accent),
            fill: (fill, 1.0),
            line: (ink, 1.0),
            back: Back::Nothing,
            under: 0.0,
            finish: Finish::Plain,
            radius: cfg.corner_radius as f32 + 8.0,
            tile_radius: cfg.corner_radius as f32,
        };
    }
    let windows = world.accent.as_deref().and_then(parse);
    let picture = world.wallpaper.as_ref();
    let wall = picture.and_then(|p| parse(p.accent.as_deref()?));
    let own = parse(&cfg.accent).unwrap_or([0xdf, 0xaa, 0x75]);
    let accent = match cfg.color_source.as_str() {
        "windows" => windows.or(wall),
        "wallpaper" => wall.or(windows),
        _ => None,
    }
    .unwrap_or(own);

    let style = style(cfg);
    let reduced = cfg.reduce_transparency || !world.transparency;
    let choice = [&cfg.surface_color, &cfg.surface_tint]
        .into_iter()
        .map(|value| value.trim().to_lowercase())
        .find(|value| {
            parse(value).is_some() || ["auto", "accent", "wallpaper"].contains(&value.as_str())
        })
        .unwrap_or_else(|| "auto".into());
    let picked = parse(&choice);
    // A fill picked by hand needs an ink that is read on it.
    let dark = match picked {
        Some(fill) => luminance(fill) <= 0.179,
        None => dark_now(&cfg.theme, !world.apps_light, hour),
    };
    let fill = match (picked, choice.as_str(), wall) {
        (Some(fill), ..) => fill,
        (_, "accent", _) => tinted(accent, dark),
        (_, "wallpaper", Some(wall)) if dark => mix(wall, [0x20; 3], 0.72),
        (_, "wallpaper", Some(wall)) => mix(wall, WHITE, 0.72),
        (_, _, Some(wall)) if style == Style::Mica && dark => mix(wall, [0x20; 3], 0.84),
        (_, _, Some(wall)) if style == Style::Mica => mix(wall, [0xf3; 3], 0.84),
        // The plain surfaces of the theme (tokens.css).
        _ if dark => [0x2c; 3],
        _ if matches!(style, Style::Solid | Style::Mica) => [0xf3; 3],
        _ => [0xfc; 3],
    };
    let ink = if luminance(fill) > 0.179 {
        DARK_INK
    } else {
        LIGHT_INK
    };
    let strength = cfg.material_strength.min(100) as f32 / 100.0;
    let read = legible(fill, ink, behind(cfg, picture));
    let alpha = match style {
        _ if reduced => 1.0,
        Style::Solid => 1.0,
        Style::Mica if MICA.load(std::sync::atomic::Ordering::Relaxed) => read.max(0.8),
        Style::Mica => 1.0,
        Style::Glass => 0.14 + strength * 0.42,
        Style::Acrylic => (0.42 + strength * 0.4).max(read),
        Style::Clear => 0.06 + strength * 0.4,
        Style::Bare => 0.0,
    };
    let under = match style {
        _ if reduced => 0.0,
        Style::Clear | Style::Bare => read.max(0.62),
        // With the fill over it, as much as its words need.
        Style::Glass => (1.0 - (1.0 - read) / (1.0 - alpha)).max(0.0),
        _ => 0.0,
    };
    let line = match style {
        Style::Bare if !reduced => (ink, 0.0),
        _ if reduced || matches!(style, Style::Solid | Style::Mica) => {
            if dark {
                (WHITE, 0.059)
            } else {
                (BLACK, 0.049)
            }
        }
        // The edge is most of what there is to see.
        Style::Clear => (WHITE, if dark { 0.22 } else { 0.5 }),
        _ if dark => (WHITE, 0.066),
        _ => (WHITE, 0.385),
    };
    Skin {
        dark,
        ink,
        accent,
        mark: mark(accent, dark),
        on_accent: text_on(accent),
        fill: (fill, alpha),
        line,
        back: match style {
            _ if alpha >= 1.0 => Back::Nothing,
            Style::Glass if cfg.native_material => Back::Vivid,
            Style::Acrylic if cfg.native_material => Back::Blur,
            Style::Mica => Back::Wallpaper,
            _ => Back::Nothing,
        },
        under,
        finish: match style {
            _ if reduced => Finish::Plain,
            Style::Glass => Finish::Polished,
            Style::Acrylic => Finish::Grain,
            _ => Finish::Plain,
        },
        radius: cfg.corner_radius as f32 + 8.0,
        tile_radius: cfg.corner_radius as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(change: impl FnOnce(&mut Config)) -> Config {
        let mut cfg = Config {
            surface_style: "glass".into(),
            surface_color: "auto".into(),
            surface_tint: String::new(),
            color_source: "custom".into(),
            accent: "#dfaa75".into(),
            theme: "dark".into(),
            auto_hide_mode: "off".into(),
            native_material: true,
            ..Default::default()
        };
        change(&mut cfg);
        cfg
    }
    fn look(change: impl FnOnce(&mut Config)) -> Skin {
        skin(&cfg(change), &World::default(), 12)
    }

    #[test]
    fn high_contrast_has_no_glass_and_no_soft_edges() {
        for apps_light in [false, true] {
            let world = World {
                high_contrast: true,
                apps_light,
                ..World::default()
            };
            let skin = skin(&Config::default(), &world, 12);
            assert_eq!(
                (skin.fill.1, skin.line, skin.back),
                (1.0, (skin.ink, 1.0), Back::Nothing)
            );
            assert!(contrast(skin.fill.0, skin.ink) > 20.0);
            assert!(contrast(skin.fill.0, skin.accent) > 4.5);
        }
    }

    #[test]
    fn the_ink_is_read_on_every_fill() {
        for theme in ["light", "dark"] {
            for colour in [
                "auto",
                "accent",
                "wallpaper",
                "#ffffff",
                "#101418",
                "#c02020",
            ] {
                for style in STYLES {
                    let look = look(|c| {
                        c.theme = theme.into();
                        c.surface_color = colour.into();
                        c.surface_style = style.into();
                        c.material_strength = 0;
                    });
                    let (fill, alpha) = look.fill;
                    // What has words has more of it under them.
                    let alpha = 1.0 - (1.0 - alpha) * (1.0 - look.under);
                    // Over the worst thing that can be behind.
                    let worst =
                        [BLACK, WHITE].map(|back| contrast(look.ink, mix(back, fill, alpha)));
                    let least = worst[0].min(worst[1]);
                    assert!(least >= 4.4, "{theme} {colour} {style}: {least}");
                }
            }
        }
    }

    #[test]
    fn the_accent_comes_from_where_it_was_asked() {
        let world = World {
            accent: Some("#0078D4".into()),
            wallpaper: Some(Picture {
                accent: Some("#c8a27c".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let from = |source: &str| skin(&cfg(|c| c.color_source = source.into()), &world, 12).accent;
        assert_eq!(from("windows"), [0x00, 0x78, 0xd4]);
        assert_eq!(from("wallpaper"), [0xc8, 0xa2, 0x7c]);
        assert_eq!(from("custom"), [0xdf, 0xaa, 0x75]);
        // Windows has not said yet: the picture, then the person's own.
        assert_eq!(
            skin(
                &cfg(|c| c.color_source = "windows".into()),
                &World::default(),
                12
            )
            .accent,
            [0xdf, 0xaa, 0x75]
        );
    }

    #[test]
    fn the_theme_follows_the_hour_the_system_or_the_fill() {
        let dark = |theme: &str, hour| {
            skin(&cfg(|c| c.theme = theme.into()), &World::default(), hour).dark
        };
        assert!(!dark("auto", 12) && dark("auto", 23) && dark("system", 12));
        assert!(
            !look(|c| c.surface_color = "#ffffff".into()).dark,
            "a white fill"
        );
        let windows = World {
            apps_light: true,
            ..Default::default()
        };
        let system = |c: &mut Config| c.theme = "system".into();
        assert!(!skin(&cfg(system), &windows, 23).dark);
    }

    #[test]
    fn each_style_is_a_different_thing() {
        let of = |style: &str| look(|c| c.surface_style = style.into());
        let [glass, acrylic, mica, clear, solid, none] = STYLES.map(of);
        assert_eq!((glass.back, glass.finish), (Back::Vivid, Finish::Polished));
        assert_eq!((acrylic.back, acrylic.finish), (Back::Blur, Finish::Grain));
        assert!(glass.fill.1 + 0.2 < acrylic.fill.1, "glass is thinner");
        assert!(clear.back == Back::Nothing && clear.fill.1 < 0.5 && clear.under > 0.6);
        assert!(solid.back == Back::Nothing && solid.fill.1 == 1.0);
        assert!(none.fill.1 == 0.0 && none.line.1 == 0.0 && none.under > 0.6);
        // Without Windows 11 it is the picture's colour, and nothing is seen through.
        assert_eq!(mica.fill.1, 1.0);
        let world = World {
            wallpaper: Some(Picture {
                accent: Some("#336699".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let tinted = skin(&cfg(|c| c.surface_style = "mica".into()), &world, 12);
        assert_ne!(
            tinted.fill.0, mica.fill.0,
            "it takes the tones of the picture"
        );
    }

    #[test]
    fn without_transparency_it_is_solid_and_nothing_is_blurred() {
        for style in STYLES {
            let plain = look(|c| {
                c.surface_style = style.into();
                c.reduce_transparency = true;
            });
            assert_eq!(
                (plain.back, plain.fill.1, plain.under),
                (Back::Nothing, 1.0, 0.0)
            );
        }
    }
}
