//! What each thing on the bar looks like: everything in parts of an icon's side.
use super::cards::{self, Body, Card, Lay, Ring};
use super::paint::{Align, Box4, Corner, Pen, Pixels, Type};
use super::skin::{Skin, Tint};
use super::tiles::{seats, Face, Mini, Picture, Shows, Stand, Tile};
use crate::colour::{hex, mix, Rgb};
use std::rc::Rc;
use windows::core::Result;

const WHITE: Rgb = [255; 3];
pub(super) const RED: Rgb = [0xc4, 0x2b, 0x1c];
const AMBER: Rgb = [0xf5, 0x9e, 0x0b];
/// Room around a tile for what sticks out of it: dots, counts, shadows.
pub(super) const ROOM: f32 = 8.0;

/// Finds the pixels of a picture, or nothing while they are on their way.
pub(super) type Find<'a> = &'a dyn Fn(&Picture) -> Option<Rc<Pixels>>;

pub(super) struct Look<'a> {
    pub skin: &'a Skin,
    pub size: f32,
    pub gap: f32,
    pub edge: &'a str,
    pub over: bool,
    pub pressed: bool,
    /// The keyboard is on it.
    pub focus: bool,
    /// Whether the open apps have their dots.
    pub dots: bool,
    pub launching: bool,
    /// The pointer is on its end, that can be pulled.
    pub end: bool,
    /// It can be taken off with the button at its corner.
    pub goes: bool,
    pub find: Find<'a>,
}

impl Look<'_> {
    fn vertical(&self) -> bool {
        matches!(self.edge, "left" | "right")
    }
    fn ink(&self, alpha: f32) -> Tint {
        (self.skin.ink, alpha)
    }
    /// The faint light edge of what is raised.
    fn rim(&self) -> Tint {
        (WHITE, if self.skin.dark { 0.12 } else { 0.7 })
    }
}

pub(super) fn centered([x, y, w, h]: Box4, side: f32) -> Box4 {
    [x + (w - side) / 2.0, y + (h - side) / 2.0, side, side]
}

/// Two see-through colours as one.
fn blend(a: Tint, b: Tint) -> Tint {
    let alpha = a.1 + b.1;
    if alpha <= 0.0 {
        return a;
    }
    (mix(a.0, b.0, b.1 / alpha), alpha)
}

/// One tile, on a picture that is `ROOM` larger than it on every side.
pub(super) fn tile(pen: &Pen, tile: &Tile, width: f32, look: &Look) -> Result<()> {
    let size = look.size;
    let at = [ROOM, ROOM, width, size];
    let round = Corner::Round(look.skin.tile_radius.min(size * 0.38));
    if look.over
        && matches!(
            tile.face,
            Face::Icon(..) | Face::Action { .. } | Face::Trash { .. }
        )
    {
        let part = if look.pressed { 0.2 } else { 0.1 };
        let plate = blend(look.ink(0.09 * (1.0 - part)), (look.skin.accent, part));
        pen.plate(at, round, plate)?;
        pen.line(at, round, 1.0, (look.skin.accent, 0.12))?;
    }
    if look.focus {
        let around = [at[0] - 2.0, at[1] - 2.0, at[2] + 4.0, at[3] + 4.0];
        let corner = Corner::Round((look.skin.tile_radius + 2.0).min(size / 2.0));
        pen.line(around, corner, 2.0, (look.skin.mark, 1.0))?;
    }
    // A bar that is hardly there does not carry words or glyphs: they bring
    // their own ground.
    if look.skin.under > 0.0 {
        let ground = match &tile.face {
            Face::Card(_) => Some(at),
            Face::Wide { .. } if !look.vertical() => Some(at),
            Face::Trash { .. } => Some(centered(at, size * 0.74)),
            Face::Action { .. } | Face::Group { .. } => Some(centered(at, size * 0.82)),
            _ => None,
        };
        if let Some(ground) = ground {
            pen.plate(ground, round, (look.skin.fill.0, look.skin.under))?;
        }
    }
    let boxed = look.skin.boxes && matches!(tile.face, Face::Icon(..));
    if boxed {
        plate(pen, at, look)?;
    }
    match &tile.face {
        Face::Icon(picture, stand) => {
            let at = if boxed { centered(at, size * 0.86) } else { at };
            icon(pen, picture, stand, at, look)?;
        }
        Face::Group {
            colour,
            glyph,
            cover,
            minis,
            shows,
            many,
        } => group(
            pen,
            *colour,
            (glyph.as_deref(), cover.as_ref()),
            (minis, *shows, *many),
            at,
            look,
        )?,
        Face::Action {
            glyph,
            lit,
            plate,
            cover,
        } => {
            let face = centered(at, size * 0.82);
            match cover.as_ref().map(|cover| (cover, (look.find)(cover))) {
                Some((Picture::Drawn(name, worn), _)) => drawn(pen, name, worn, face, look)?,
                Some((_, Some(pixels))) => pen.icon(&pixels, face, true)?,
                _ => {
                    let mut ink = look.ink(1.0);
                    if *lit {
                        pen.plate(face, Corner::Round(face[2] * 0.27), (look.skin.accent, 1.0))?;
                        ink = (look.skin.on_accent, 1.0);
                    } else if *plate {
                        pen.plate(face, Corner::Round(face[2] * 0.27), look.ink(0.08))?;
                    }
                    pen.glyph(glyph, centered(face, face[2] * 0.76), ink)?;
                }
            }
        }
        Face::Trash { full } => {
            let face = centered(at, size * 0.74);
            let (ink, fill, line) = if *full {
                (
                    (look.skin.mark, 1.0),
                    (look.skin.accent, 0.16),
                    (look.skin.accent, 0.38),
                )
            } else {
                (look.ink(0.82), look.ink(0.08), look.rim())
            };
            pen.plate(face, round, fill)?;
            pen.line(face, round, 1.0, line)?;
            pen.glyph("trash", centered(face, face[2] * 0.55), ink)?;
        }
        Face::Card(card) => {
            self::card(pen, card, at, look)?;
            if look.end {
                let grip = [at[0] + at[2] - 6.0, at[1] + at[3] * 0.3, 3.0, at[3] * 0.4];
                pen.plate(grip, Corner::Round(1.5), (look.skin.mark, 1.0))?;
            }
        }
        Face::Wide {
            picture,
            stand,
            title,
            line,
            playing,
            actions,
        } => {
            if look.vertical() {
                icon(pen, picture, stand, at, look)?;
            } else {
                pen.plate(at, round, look.ink(if look.over { 0.11 } else { 0.07 }))?;
                let own = Look {
                    skin: look.skin,
                    find: look.find,
                    edge: look.edge,
                    over: false,
                    ..*look
                };
                let face = [at[0] + size * 0.06, at[1], size * 0.95, size];
                icon(pen, picture, stand, face, &own)?;
                let mut right = at[0] + width - size * 0.12;
                for (action, button) in wide_buttons(at, size, actions) {
                    let glyph = match action {
                        "toggle" if *playing == Some(true) => "media:pause",
                        "toggle" => "media:play",
                        "prev" => "media:prev",
                        "next" => "media:next",
                        other => other,
                    };
                    pen.glyph(glyph, centered(button, size * 0.25), look.ink(0.82))?;
                    right = right.min(button[0]);
                }
                let from = face[0] + face[2] + size * 0.08;
                let wide = right - size * 0.08 - from;
                let (first, second) = (size * 0.34, size * 0.27);
                let top = at[1] + (size - first - second) / 2.0;
                let ink = look.ink(1.0);
                pen.words(
                    title,
                    [from, top, wide, first],
                    Type::new(size * 0.25, 600),
                    ink,
                )?;
                let how = Type::new(size * 0.2, 400);
                pen.words(line, [from, top + first, wide, second], how, look.ink(0.82))?;
            }
        }
        Face::Line => {
            let long = size * 0.29;
            let [x, y, w, h] = at;
            let line = if look.vertical() {
                [x + (w - long) / 2.0, y + h / 2.0 - 1.0, long, 2.0]
            } else {
                [x + w / 2.0 - 1.0, y + (h - long) / 2.0, 2.0, long]
            };
            pen.faded(line, look.ink(0.26))?;
        }
        Face::Guess(picture, stand) => {
            icon(pen, picture, stand, centered(at, size * 0.8), look)?;
            let edge = [
                at[0] + size * 0.01,
                at[1] + size * 0.01,
                size * 0.98,
                size * 0.98,
            ];
            pen.dashes(edge, size * 0.28, 1.5, (look.skin.mark, 0.75))?;
            let mark = size * 0.32;
            let corner = [at[0] + size - mark, at[1], mark, mark];
            pen.plate(corner, Corner::Round(mark / 2.0), (look.skin.accent, 1.0))?;
            pen.glyph(
                "sparkles",
                centered(corner, mark * 0.66),
                (look.skin.on_accent, 1.0),
            )?;
        }
        Face::Welcome => {
            let face = centered(at, size * 0.82);
            pen.plate(face, Corner::Round(face[2] / 2.0), (look.skin.accent, 1.0))?;
            pen.glyph(
                "plus",
                centered(face, face[2] * 0.5),
                (look.skin.on_accent, 1.0),
            )?;
        }
    }
    marks(pen, tile, at, look)
}

/// The red button of a widget that can be taken off, by the size of the bar.
pub(super) const BADGE: f32 = 0.36;

/// Its open windows and what waits for the person.
fn marks(pen: &Pen, tile: &Tile, [x, y, w, h]: Box4, look: &Look) -> Result<()> {
    let count = if look.launching { 1 } else { tile.running };
    if (count > 0 && look.dots) || tile.waiting {
        // `along` the bar from the middle, `out` of the tile towards the edge.
        let dot = |along: f32, long: f32, thick: f32, colour: Rgb| {
            let gap = 5.0 - thick;
            let box4 = match look.edge {
                "top" => [
                    x + w / 2.0 + along - long / 2.0,
                    y - gap - thick,
                    long,
                    thick,
                ],
                "left" => [
                    x - gap - thick,
                    y + h / 2.0 + along - long / 2.0,
                    thick,
                    long,
                ],
                "right" => [x + w + gap, y + h / 2.0 + along - long / 2.0, thick, long],
                _ => [x + w / 2.0 + along - long / 2.0, y + h + gap, long, thick],
            };
            let alpha = if look.launching { 0.6 } else { 1.0 };
            pen.plate(box4, Corner::Round(thick / 2.0), (colour, alpha))
        };
        match count {
            _ if tile.waiting => dot(0.0, 14.0, 3.0, AMBER)?,
            1 => dot(0.0, 6.0, 3.0, look.skin.mark)?,
            n => {
                for at in 0..n {
                    let along = (f32::from(at) - (f32::from(n) - 1.0) / 2.0) * 7.0;
                    dot(along, 4.0, 4.0, look.skin.mark)?;
                }
            }
        }
    }
    if look.goes && matches!(tile.face, Face::Card(_)) {
        let side = look.size * BADGE;
        let at = [x + w - side + 4.0, y - 4.0, side, side];
        pen.plate(at, Corner::Round(side / 2.0), (RED, 1.0))?;
        let line = [
            at[0] + side * 0.27,
            at[1] + side * 0.44,
            side * 0.46,
            side * 0.12,
        ];
        pen.plate(line, Corner::Round(side * 0.06), (WHITE, 1.0))?;
        return Ok(());
    }
    let noted = matches!(&tile.face, Face::Card(card) if matches!(card.body, Body::Note { .. }));
    if tile.count > 0 && !noted {
        let fill = if matches!(tile.face, Face::Trash { .. }) {
            (look.skin.accent, look.skin.on_accent)
        } else {
            (RED, WHITE)
        };
        count_mark(
            pen,
            tile.count,
            [x + w + 3.0, y - 3.0],
            fill,
            look.skin.fill.0,
        )?;
    }
    Ok(())
}

/// How many, in a pill whose top right corner is there.
pub(super) fn count_mark(
    pen: &Pen,
    count: u32,
    [right, top]: [f32; 2],
    (fill, ink): (Rgb, Rgb),
    ring: Rgb,
) -> Result<()> {
    let text = if count > 99 {
        "99+".to_string()
    } else {
        count.to_string()
    };
    let wide = (text.len() as f32 * 6.2 + 9.0).max(16.0);
    let at = [right - wide, top, wide, 16.0];
    let around = [at[0] - 1.5, at[1] - 1.5, at[2] + 3.0, at[3] + 3.0];
    pen.plate(around, Corner::Round(9.5), (ring, 1.0))?;
    pen.plate(at, Corner::Round(8.0), (fill, 1.0))?;
    pen.words(&text, at, Type::new(10.0, 700).centered(), (ink, 1.0))
}

/// What a pin without a picture wears: its letter, or what it is.
fn plain(pen: &Pen, stand: &Stand, at: Box4, radius: f32, letter: f32, part: f32) -> Result<()> {
    pen.plate(at, Corner::Round(radius), (stand.colour, 1.0))?;
    match stand.glyph {
        Some(glyph) => pen.glyph(glyph, centered(at, at[2] * part), (stand.ink, 1.0)),
        None => pen.words(
            &stand.letter,
            at,
            Type::new(letter, 600).centered(),
            (stand.ink, 1.0),
        ),
    }
}

/// One of Booki's own drawings, worn as a badge, on a tint or alone.
fn drawn(pen: &Pen, name: &str, worn: &str, at: Box4, look: &Look) -> Result<()> {
    let accent = look.skin.accent;
    let [x, y, side, _] = at;
    let unit = side / 64.0;
    let plate = [x + 2.0 * unit, y + 2.0 * unit, 60.0 * unit, 60.0 * unit];
    let corner = Corner::Round(15.0 * unit);
    let ink = match worn {
        "glyph" => accent,
        "tint" => {
            pen.plate(plate, corner, (accent, 0.18))?;
            accent
        }
        _ => {
            let (top, bottom) = (hex(accent), hex(mix(accent, [0; 3], 0.2)));
            let badge = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 60 60\"><defs>\
                 <linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" \
                 stop-color=\"{top}\"/><stop offset=\"1\" stop-color=\"{bottom}\"/></linearGradient>\
                 </defs><rect width=\"60\" height=\"60\" rx=\"15\" fill=\"url(#g)\"/></svg>"
            );
            pen.svg(&badge, plate, 1.0)?;
            look.skin.on_accent
        }
    };
    let name = format!("lib:{name}");
    let name = if super::words::glyph(&name).is_some() {
        name
    } else {
        "lib:app".into()
    };
    let glyph = [x + 8.0 * unit, y + 8.0 * unit, 39.84 * unit, 39.84 * unit];
    pen.glyph(&name, glyph, (ink, 1.0))
}

/// An icon by itself, filling its place.
pub(super) fn plain_icon(
    pen: &Pen,
    picture: &Picture,
    stand: &Stand,
    at: Box4,
    skin: &Skin,
    find: Find,
) -> Result<()> {
    if let Picture::Drawn(name, worn) = picture {
        let look = alone(skin, find, at[3], false);
        return drawn(pen, name, worn, at, &look);
    }
    match find(picture) {
        Some(pixels) => pen.icon(&pixels, at, false),
        None => plain(pen, stand, at, at[3] * 0.18, at[3] * 0.44, 0.52),
    }
}

/// A widget's card away from the bar.
pub(super) fn card_alone(
    pen: &Pen,
    shown: &Card,
    at: Box4,
    skin: &Skin,
    find: Find,
    over: bool,
) -> Result<()> {
    card(pen, shown, at, &alone(skin, find, at[3], over))
}

fn alone<'a>(skin: &'a Skin, find: Find<'a>, size: f32, over: bool) -> Look<'a> {
    Look {
        skin,
        size,
        gap: 6.0,
        edge: "bottom",
        over,
        pressed: false,
        focus: false,
        dots: false,
        launching: false,
        end: false,
        goes: false,
        find,
    }
}

fn icon(pen: &Pen, picture: &Picture, stand: &Stand, at: Box4, look: &Look) -> Result<()> {
    let mut face = centered(at, at[3] * 0.82);
    if look.over && !look.pressed {
        face[1] -= 1.0;
    }
    if let Picture::Drawn(name, worn) = picture {
        return drawn(pen, name, worn, face, look);
    }
    match (look.find)(picture) {
        Some(pixels) => pen.icon(&pixels, face, true),
        None => plain(
            pen,
            stand,
            face,
            (look.skin.tile_radius * 0.55).max(2.0),
            at[3] * 0.34,
            0.52,
        ),
    }
}

/// The ink of a drawing on a veil of its colour: that colour, as light or as
/// dark as it takes to be read.
pub(super) fn ink_on_veil(colour: Rgb, dark: bool) -> Rgb {
    match dark {
        true => mix(colour, WHITE, 0.62),
        false => mix(colour, [0; 3], 0.42),
    }
}

fn group(
    pen: &Pen,
    colour: Option<Rgb>,
    (glyph, cover): (Option<&str>, Option<&Picture>),
    (minis, shows, many): (&[Mini], Shows, usize),
    at: Box4,
    look: &Look,
) -> Result<()> {
    let radius = look.skin.tile_radius;
    let box4 = centered(at, look.size * 0.88);
    let corner = Corner::Round((radius * 0.85).max(4.0).min(box4[2] * 0.34));
    // A little more light under the pointer.
    let more: f32 = if look.over { 1.35 } else { 1.0 };
    // Its colour is a veil: what is on it goes on being read.
    let (fill, line) = match colour {
        Some(colour) => ((colour, 0.28 * more), (colour, 0.5)),
        None if look.skin.dark => ((WHITE, 0.08 * more), look.rim()),
        None => ((look.skin.fill.0, (0.6 * more).min(1.0)), look.rim()),
    };
    pen.plate(box4, corner, fill)?;
    pen.line(box4, corner, 1.0, line)?;
    if let Some(glyph) = glyph {
        let ink = match colour {
            Some(colour) => (ink_on_veil(colour, look.skin.dark), 1.0),
            None => look.ink(0.94),
        };
        let place = centered(box4, box4[2] * 0.56);
        return pen.glyph(&format!("lib:{glyph}"), place, ink);
    }
    match cover {
        Some(Picture::Drawn(name, worn)) => return drawn(pen, name, worn, box4, look),
        Some(cover) => {
            if let Some(pixels) = (look.find)(cover) {
                return pen.cover(&pixels, box4, corner);
            }
        }
        None => {}
    }
    if minis.is_empty() {
        return pen.glyph("grid", centered(box4, box4[2] * 0.52), look.ink(0.7));
    }
    let left = many.saturating_sub(3);
    for (nth, [x, y, side]) in seats(shows, many).into_iter().enumerate() {
        let whole = box4[2];
        let side = side * whole;
        let at = [box4[0] + x * whole, box4[1] + y * whole, side, side];
        if shows == Shows::Mosaic && nth == 3 && many > 4 {
            pen.plate(at, Corner::Round(side * 0.28), look.ink(0.16))?;
            let how = Type::new(side * 0.52, 700).centered();
            pen.words(&format!("+{left}"), at, how, look.ink(0.95))?;
            continue;
        }
        let Some(mini) = minis.get(nth) else { break };
        match mini {
            Mini::Picture(Picture::Drawn(name, worn), _) => drawn(pen, name, worn, at, look)?,
            Mini::Picture(picture, stand) => match (look.find)(picture) {
                Some(pixels) => pen.icon(&pixels, at, false)?,
                None => plain(pen, stand, at, (side * 0.24).max(2.0), side * 0.62, 0.7)?,
            },
            Mini::Glyph(glyph, colour) => {
                let ink = match colour {
                    Some(colour) => {
                        let corner = Corner::Round((side * 0.24).max(2.0));
                        pen.plate(at, corner, (*colour, 0.22))?;
                        // Dark tints are lost on a dark bar.
                        (mix(*colour, look.skin.ink, 0.25), 1.0)
                    }
                    None => look.ink(0.82),
                };
                pen.glyph(glyph, centered(at, side * 0.7), ink)?;
            }
        }
    }
    Ok(())
}

/// The Assistant, doing what she does.
fn helper(pen: &Pen, state: super::capy::State, at: Box4, look: &Look) -> Result<()> {
    let grounds = super::parts::grounds(look.skin.dark);
    super::parts::pond(pen, at, state, grounds)?;
    pen.line(at, Corner::Round(at[2] / 2.0), 1.0, look.ink(0.16))
}

/// The inks of a card, which can be a solid one.
struct Wear {
    ink: Rgb,
    quiet: Tint,
    track: Tint,
    /// What is a colour on glass is white on a solid card.
    solid: bool,
}
impl Wear {
    fn tint(&self, colour: Rgb) -> Tint {
        (if self.solid { WHITE } else { colour }, 1.0)
    }
}

/// The corner of a tile: the one of the bar, less what there is between them.
fn tile_corner(at: Box4, look: &Look) -> Corner {
    Corner::Soft(corner_of(at, look))
}
fn corner_of([_, _, w, h]: Box4, look: &Look) -> f32 {
    // Of a small one, the same part and no more: it is never a circle.
    (look.skin.tile_radius + 2.0).min(w.min(h) * 0.4)
}
/// What a widget stands on, and an app if it is wanted: a veil of light and an
/// edge that is hardly there.
fn plate(pen: &Pen, at: Box4, look: &Look) -> Result<()> {
    let corner = tile_corner(at, look);
    let more = if look.over { 0.04 } else { 0.0 };
    let (fill, line) = if look.skin.ink[0] < 128 {
        ((WHITE, 0.5 + more * 4.0), (WHITE, 0.55))
    } else {
        ((WHITE, 0.08 + more), (WHITE, 0.06))
    };
    pen.plate(at, corner, fill)?;
    pen.line(at, corner, 1.0, line)
}

fn card(pen: &Pen, card: &Card, at: Box4, look: &Look) -> Result<()> {
    let size = look.size;
    let small = at[2].min(at[3]) * 1.5 > at[2].max(at[3]);
    if let (Body::Helper(state, _), true) = (&card.body, small) {
        // In the place of an icon she is one.
        let face = centered(at, size * 0.94);
        helper(pen, *state, face, look)?;
        if card.mark.is_some() {
            let side = size * 0.26;
            let dot = [face[0] + face[2] - side, face[1], side, side];
            let round = Corner::Round(side / 2.0);
            pen.plate(dot, round, (look.skin.mark, 1.0))?;
            pen.line(dot, round, 1.5, (look.skin.fill.0, 1.0))?;
        }
        return Ok(());
    }
    let corner = tile_corner(at, look);
    let solid = card.variant == "solid";
    let wear = if solid {
        Wear {
            ink: WHITE,
            quiet: (WHITE, 0.78),
            track: (WHITE, 0.28),
            solid,
        }
    } else {
        Wear {
            ink: look.skin.ink,
            quiet: look.ink(if look.skin.strong() { 1.0 } else { 0.68 }),
            track: look.ink(0.12),
            solid,
        }
    };
    if solid {
        pen.plate(at, corner, (card.tint, 1.0))?;
    } else if card.variant != "minimal" {
        plate(pen, at, look)?;
    }
    if card.alarm && matches!(card.body, Body::Lines { .. }) {
        pen.line(at, corner, 2.0, wear.tint(card.tint))?;
    }
    let vertical = look.vertical();
    if look.over && !vertical && card.form != "go" {
        let all = cards::pushes(card.buttons, at[2], size);
        for (push, [x, y, w, h]) in &all {
            let place = [at[0] + x, at[1] + y, *w, *h];
            pen.plate(place, Corner::Round(h * 0.3), look.ink(0.14))?;
            match push.sign() {
                Ok(glyph) => pen.glyph(glyph, centered(place, h * 0.52), (wear.ink, 1.0))?,
                Err(letters) => {
                    let how = Type::new(h * 0.46, 700).centered();
                    pen.words(letters, place, how, (wear.ink, 1.0))?;
                }
            }
        }
        if let Some((_, [first, ..])) = all.first() {
            // What it says is still there, and is where it is opened.
            let said = card.short();
            let mut how = Type::new(size * 0.34, 700).display().centered();
            let room = first - size * 0.1;
            let long = pen.wide(said, how);
            if long > room - 4.0 {
                how.size *= (room - 4.0) / long;
            }
            let dim = if card.dim { 0.5 } else { 1.0 };
            return pen.words(
                said,
                [at[0] + size * 0.05, at[1], room, size],
                how,
                (wear.ink, dim),
            );
        }
    }
    let dim = if card.dim { 0.5 } else { 1.0 };
    if let Some(art) = card.art.as_ref().filter(|_| small || !vertical) {
        let inks = super::arts::Inks {
            ink: (wear.ink, dim),
            quiet: wear.quiet,
            track: wear.track,
            solid: wear.solid,
            corner: corner_of(at, look),
        };
        super::arts::art(pen, art, at, look, &inks)?;
        return marked(pen, card, at, size, wear.quiet);
    }
    match &card.body {
        Body::Rings { rings, rates, name } => {
            rings_card(
                pen,
                rings,
                rates.as_ref(),
                name.as_deref(),
                at,
                &wear,
                dim,
                look,
            )?;
        }
        Body::Lines { value, label } => {
            let pad = size * 0.12;
            let [x, y, w, h] = at;
            let inner = w - pad * 2.0;
            // "10:41 PM" in the width of an icon: the half of the day goes below.
            if let Some((time, half)) = value.split_once(' ').filter(|_| vertical) {
                let mut how = Type::new(size * 0.27, 700).display();
                how.align = Align::Center;
                let (first, second) = (size * 0.31, size * 0.24);
                let top = y + (h - first - second) / 2.0;
                pen.words(time, [x, top, w, first], how, (wear.ink, dim))?;
                let mut how = Type::new(size * 0.19, 600);
                how.align = Align::Center;
                pen.words(half, [x, top + first, w, second], how, wear.quiet)?;
                return Ok(());
            }
            let large = match () {
                _ if vertical => size * 0.26,
                _ if value.chars().count() > 9 => size * 0.27,
                _ => size * 0.4,
            };
            let mut how = Type::new(large, 700).display();
            // A figure in the middle, and a small line under it.
            how.align = Align::Center;
            let narrow = small;
            // It is read in a small dock too.
            let small = (size * 0.215).max(9.6);
            let name = Type::new(small, 500).centered();
            // A name may come nearer to the edge than a figure.
            let edge = if narrow { size * 0.05 } else { pad };
            let fits = |text: &str| pen.wide(text, name) <= w - edge * 2.0;
            let named = !vertical && !label.is_empty() && fits(label);
            let lay = match label.is_empty() {
                true => Lay::Value,
                false => cards::lay(value, narrow, [named, fits(value)]),
            };
            if lay == Lay::Value {
                pen.words(value, [x + pad, y, inner, h], how, (wear.ink, dim))?;
            } else if lay == Lay::Glyph {
                pen.glyph(card.glyph, centered(at, size * 0.5), (wear.ink, dim))?;
            } else if lay == Lay::GlyphAndValue {
                let (face, second) = (size * 0.4, small * 1.21);
                let top = y + (h - face - second) / 2.0;
                let place = [x + (w - face) / 2.0, top, face, face];
                pen.glyph(card.glyph, place, (wear.ink, dim))?;
                let place = [x + edge, top + face, w - edge * 2.0, second];
                pen.words(value, place, name, wear.quiet)?;
            } else {
                let (first, second) = (large * 1.1, small * 1.21);
                let top = y + (h - first - second) / 2.0;
                pen.words(value, [x + pad, top, inner, first], how, (wear.ink, dim))?;
                pen.words(
                    label,
                    [x + edge, top + first, w - edge * 2.0, second],
                    name,
                    wear.quiet,
                )?;
            }
        }
        Body::Note {
            glyph,
            title,
            line,
            empty,
            count,
            picture,
            action,
        } => {
            let face = face_box(at, size, vertical);
            let corner = Corner::Soft(size * 0.24);
            let copied = picture
                .as_ref()
                .and_then(|id| (look.find)(&Picture::Data(format!("copied:{id}"))));
            match copied {
                Some(pixels) => pen.cover(&pixels, face, corner)?,
                None => {
                    let ink = if card.tint[0] > 200 && card.tint[1] > 150 {
                        [0x1d, 0x1d, 0x1f]
                    } else {
                        WHITE
                    };
                    pen.plate(face, corner, (card.tint, 1.0))?;
                    pen.glyph(glyph, centered(face, face[2] * 0.55), (ink, 1.0))?;
                }
            }
            if !vertical && !small {
                let mark = size * 0.5;
                let right = at[0] + at[2] - size * 0.12;
                let x = face[0] + face[2] + size * 0.18;
                let wide = right - mark - size * 0.18 - x;
                let (first, second) = (size * 0.36, size * 0.3);
                let top = at[1] + (size - first - second - 1.0) / 2.0;
                pen.words(
                    title,
                    [x, top, wide, first],
                    Type::new(size * 0.27, 600),
                    (wear.ink, 1.0),
                )?;
                let mut how = Type::new(size * 0.22, 500);
                how.slanted = *empty;
                pen.words(line, [x, top + first + 1.0, wide, second], how, wear.quiet)?;
                let badge = [right - mark, at[1] + (size - mark) / 2.0, mark, mark];
                pen.plate(badge, Corner::Round(mark / 2.0), wear.track)?;
                let ink = if look.over {
                    (wear.ink, 1.0)
                } else {
                    wear.quiet
                };
                pen.glyph(action, centered(badge, mark * 0.45), ink)?;
            }
            if *count > 0 {
                count_mark(
                    pen,
                    *count,
                    [face[0] + face[2] + 5.0, face[1] - 5.0],
                    (RED, WHITE),
                    look.skin.fill.0,
                )?;
            }
        }
        Body::Helper(state, says) => {
            let face = face_box(at, size, vertical);
            helper(pen, *state, face, look)?;
            if !vertical {
                let [title, line] = &**says;
                let x = face[0] + face[2] + size * 0.18;
                let wide = at[0] + at[2] - size * 0.14 - x;
                let (first, second) = (size * 0.36, size * 0.3);
                let top = at[1] + (size - first - second - 1.0) / 2.0;
                let how = Type::new(size * 0.27, 600);
                pen.words(title, [x, top, wide, first], how, (wear.ink, 1.0))?;
                let how = Type::new(size * 0.22, 500);
                pen.words(line, [x, top + first + 1.0, wide, second], how, wear.quiet)?;
            }
        }
        Body::Player {
            title,
            artist,
            playing,
            art_id,
            ..
        } => {
            let face = face_box(at, size, vertical);
            let corner = Corner::Soft(size * 0.24);
            let art = (!art_id.is_empty())
                .then(|| (look.find)(&Picture::Data(format!("art:{art_id}"))))
                .flatten();
            match (art, &card.player) {
                (Some(pixels), _) => pen.cover(&pixels, face, corner)?,
                (None, Some(path)) if (look.find)(path).is_some() => {
                    if let Some(pixels) = (look.find)(path) {
                        pen.icon(&pixels, face, false)?;
                    }
                }
                _ => {
                    pen.plate(face, corner, (card.tint, 1.0))?;
                    pen.glyph("music", centered(face, face[2] * 0.5), (WHITE, 1.0))?;
                }
            }
            if !vertical && !small {
                let all = look.over || card.form == "buttons";
                let buttons = player_buttons(at, size, all);
                let x = face[0] + face[2] + size * 0.18;
                // With its three buttons a small one has no room for the
                // song: its whole name is over the bar meanwhile.
                let named = !all || room_for_song(at, size) >= SONG * size;
                let wide =
                    buttons.last().map_or(at[0] + at[2], |(_, first)| first[0]) - size * 0.1 - x;
                let (first, second) = (size * 0.35, size * 0.25);
                let up = if card.part.is_some() {
                    size * 0.06
                } else {
                    0.0
                };
                let top = at[1] + (size - first - second - 1.0) / 2.0 - up;
                if named {
                    pen.words(
                        title,
                        [x, top, wide, first],
                        Type::new(size * 0.26, 600),
                        (wear.ink, 1.0),
                    )?;
                    pen.words(
                        artist,
                        [x, top + first + 1.0, wide, second],
                        Type::new(size * 0.2, 600),
                        wear.quiet,
                    )?;
                    if let Some(part) = card.part.filter(|_| wide > size * 0.4) {
                        let bar = [x, at[1] + size * 0.84, wide, (size * 0.06).max(2.0)];
                        let round = Corner::Round(bar[3] / 2.0);
                        pen.plate(bar, round, wear.track)?;
                        let full = [bar[0], bar[1], wide * part, bar[3]];
                        pen.plate(full, round, wear.tint(look.skin.mark))?;
                    }
                }
                for (what, button) in buttons {
                    let ink = if what == "toggle" {
                        pen.plate(
                            button,
                            Corner::Round(button[2] / 2.0),
                            (look.skin.accent, 1.0),
                        )?;
                        (look.skin.on_accent, 1.0)
                    } else {
                        (wear.ink, 1.0)
                    };
                    let glyph = match what {
                        "toggle" if *playing => "media:pause",
                        "toggle" => "media:play",
                        "prev" => "media:prev",
                        _ => "media:next",
                    };
                    pen.glyph(glyph, centered(button, size * 0.27), ink)?;
                }
            }
        }
    }
    marked(pen, card, at, size, wear.quiet)
}

/// A small mark at its corner.
fn marked(pen: &Pen, card: &Card, at: Box4, size: f32, ink: Tint) -> Result<()> {
    // Nor over what goes along that corner.
    let rounds = matches!(card.form, "hoop" | "edge");
    let Some(mark) = card.mark.filter(|_| !rounds) else {
        return Ok(());
    };
    let side = size * 0.22;
    let corner = [at[0] + at[2] - side - 3.0, at[1] + 3.0, side, side];
    pen.glyph(mark, corner, ink)
}

fn face_box(at: Box4, size: f32, vertical: bool) -> Box4 {
    let side = size * 0.76;
    if vertical {
        centered(at, side)
    } else {
        [at[0] + size * 0.12, at[1] + size * 0.12, side, side]
    }
}

/// The buttons of an app that is a card, the last one first.
pub(super) fn wide_buttons(
    at: Box4,
    size: f32,
    actions: &[&'static str],
) -> Vec<(&'static str, Box4)> {
    let side = size * 0.46;
    let mut right = at[0] + at[2] - size * 0.12;
    let place = |&what: &&'static str| {
        right -= side;
        let button = [right, at[1] + (size - side) / 2.0, side, side];
        right -= 2.0;
        (what, button)
    };
    actions.iter().rev().map(place).collect()
}

/// The buttons of the player, the last one first; the two at the sides are
/// only there while the pointer is on the card.
pub(super) fn player_buttons(at: Box4, size: f32, over: bool) -> Vec<(&'static str, Box4)> {
    let room = room_for_song(at, size);
    let mut right = at[0] + at[2] - size * 0.12;
    if over && room < SONG * size {
        // In the middle of what the song leaves.
        right -= room.max(0.0) / 2.0;
    }
    let all = if over {
        &PLAYER[..]
    } else {
        &[("toggle", 0.56)]
    };
    all.iter()
        .map(|&(what, part)| {
            let side = size * part;
            right -= side;
            let button = [right, at[1] + (size - side) / 2.0, side, side];
            right -= 2.0;
            (what, button)
        })
        .collect()
}

const PLAYER: [(&str, f32); 3] = [("next", 0.44), ("toggle", 0.56), ("prev", 0.44)];
/// Less than this, by the size of the bar, says nothing of a song.
const SONG: f32 = 1.3;

/// What is left between the cover and the three buttons.
fn room_for_song(at: Box4, size: f32) -> f32 {
    let face = face_box(at, size, false);
    let buttons: f32 = PLAYER.iter().map(|(_, part)| size * part + 2.0).sum();
    at[0] + at[2] - size * 0.12 - buttons - (face[0] + face[2])
}

#[allow(clippy::too_many_arguments)]
fn rings_card(
    pen: &Pen,
    rings: &[Ring],
    rates: Option<&[String; 2]>,
    name: Option<&str>,
    [x, y, w, h]: Box4,
    wear: &Wear,
    dim: f32,
    look: &Look,
) -> Result<()> {
    let size = look.size;
    let one = |ring: &Ring, [x, y, w, h]: Box4| -> Result<()> {
        let side = w.min(h);
        let center = [x + w / 2.0, y + h / 2.0];
        let unit = side / 36.0;
        let (full, track) = (wear.tint(ring.tint), wear.track);
        pen.ring(
            center,
            15.5 * unit,
            4.2 * unit,
            ring.part,
            [(full.0, dim), track],
        )?;
        // An agent's mark is larger than a plain glyph: it is who it is.
        let agent = ring.glyph.starts_with("ai-");
        let (glyph, bottom) = if agent {
            (size * 0.26, center[1] + size * 0.01)
        } else {
            (size * 0.15, center[1] - size * 0.07)
        };
        let ink = wear.tint(ring.glyph_tint.unwrap_or(ring.tint));
        let mark = [center[0] - glyph / 2.0, bottom - glyph, glyph, glyph];
        pen.glyph(&ring.glyph, mark, (ink.0, dim))?;
        let large = size * if agent { 0.21 } else { 0.25 };
        let shift = size * if agent { 0.13 } else { 0.065 };
        let text = [x, center[1] - large + shift, w, large * 2.0];
        pen.words(
            &ring.text,
            text,
            Type::new(large, 700).display().centered(),
            (wear.ink, dim),
        )
    };
    let pad = size * 0.1;
    if let (Some(name), Some(ring), false) = (name, rings.first(), look.vertical()) {
        let side = size * 0.8;
        let left = x + size * 0.12;
        one(ring, [left, y + (h - side) / 2.0, side, side])?;
        let from = left + side + size * 0.16;
        let mut how = Type::new(size * 0.21, 600);
        how.lines = 2;
        return pen.words(
            name,
            [from, y, x + w - size * 0.2 - from, h],
            how,
            (wear.ink, 1.0),
        );
    }
    // Standing up there is room for one.
    let rings = if look.vertical() {
        &rings[..rings.len().min(1)]
    } else {
        rings
    };
    let rates = rates.filter(|_| !look.vertical() || rings.is_empty());
    let parts = rings.len() as f32 + if rates.is_some() { 2.0 } else { 0.0 };
    let between = look.gap * (rings.len() as f32 + if rates.is_some() { 1.0 } else { 0.0 } - 1.0);
    let part = (w - pad * 2.0 - between.max(0.0)) / parts.max(1.0);
    for (n, ring) in rings.iter().enumerate() {
        one(
            ring,
            [
                x + pad + n as f32 * (part + look.gap),
                y + pad,
                part,
                h - pad * 2.0,
            ],
        )?;
    }
    if let Some([down, up]) = rates {
        let from = x + pad + rings.len() as f32 * (part + look.gap);
        let wide = if look.vertical() {
            w - pad * 2.0
        } else {
            part * 2.0
        };
        let line = size * 0.23;
        let top = y + (h - line * 2.0 - 2.0) / 2.0;
        let how = Type::new(size * 0.17, 600).centered();
        pen.words(down, [from, top, wide, line], how, (wear.ink, 1.0))?;
        pen.words(up, [from, top + line + 2.0, wide, line], how, wear.quiet)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_of_the_player_never_touch_its_cover() {
        for (long, size) in [(156.0, 48.0), (96.0, 32.0), (330.0, 48.0), (250.0, 80.0)] {
            let at = [10.0, 0.0, long, size];
            let face = face_box(at, size, false);
            let buttons = player_buttons(at, size, true);
            assert!(buttons[2].1[0] >= face[0] + face[2] - 0.5, "{long} {size}");
            assert!(buttons[0].1[0] + buttons[0].1[2] <= at[0] + long);
        }
    }
}
