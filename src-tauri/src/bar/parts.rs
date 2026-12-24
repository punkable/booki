//! How each cell of a sheet is painted.
use super::draw::{self, centered, Find};
use super::field::Field;
use super::paint::{Align, Corner, Pen, Type};
use super::sheet::{Box4, Cell, Kind, Look};
use super::skin::{Skin, Tint};
use super::tiles::{Picture, Stand};
use windows::core::Result;

const DANGER: [u8; 3] = [0xe5, 0x48, 0x4d];
const RADIUS: f32 = 5.0;

/// How it is now.
pub(super) struct Mood<'a> {
    pub skin: &'a Skin,
    pub find: Find<'a>,
    pub over: bool,
    pub pressed: bool,
    /// The keyboard is on it, and shows.
    pub focus: bool,
    pub field: Option<&'a Field>,
    /// Said while the field is empty.
    pub hint: &'a str,
    /// The caret is on, and the text goes back by this much.
    pub caret: bool,
    pub shift: f32,
    pub tint: Option<[u8; 3]>,
}

impl Mood<'_> {
    fn ink(&self, alpha: f32) -> Tint {
        (self.skin.ink, alpha)
    }
    /// Red that is read on this ground.
    fn danger(&self) -> Tint {
        let red = if self.skin.dark {
            crate::colour::mix(DANGER, [255; 3], 0.62)
        } else {
            crate::colour::mix(DANGER, [0; 3], 0.8)
        };
        (red, 1.0)
    }
}

/// The type of a field, for who has to know where its letters are.
pub(super) const WRITTEN: Type = Type::new(13.0, 400);

fn face(pen: &Pen, picture: &Picture, stand: &Stand, at: Box4, mood: &Mood) -> Result<()> {
    draw::plain_icon(pen, picture, stand, at, mood.skin, mood.find)
}

fn light(pen: &Pen, at: Box4, radius: f32, mood: &Mood) -> Result<()> {
    if mood.over || mood.pressed {
        let part = if mood.pressed { 0.05 } else { 0.09 };
        pen.plate(at, Corner::Round(radius), mood.ink(part))?;
    }
    Ok(())
}

pub(super) fn cell(pen: &Pen, cell: &Cell, at: Box4, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    match &cell.look {
        Look::Row { glyph, kind, next } => {
            light(pen, at, RADIUS, mood)?;
            let ink = match kind {
                Kind::Danger => mood.danger(),
                Kind::Quiet => mood.ink(0.72),
                _ => mood.ink(1.0),
            };
            let side = 16.0;
            pen.glyph(
                glyph,
                [x + 11.0, y + (h - side) / 2.0, side, side],
                (
                    ink.0,
                    ink.1 * if *kind == Kind::Danger { 1.0 } else { 0.78 },
                ),
            )?;
            let end = if *next { 30.0 } else { 10.0 };
            let words = [x + 39.0, y, w - 39.0 - end, h];
            pen.words(&cell.name, words, Type::new(14.0, 400), ink)?;
            if *next {
                let place = [x + w - 24.0, y + (h - 12.0) / 2.0, 12.0, 12.0];
                pen.glyph("chevron-right", place, mood.ink(0.6))?;
            }
        }
        Look::Head => {
            let bold = Type::new(14.0, 600);
            if cell.detail.is_empty() {
                pen.words(&cell.name, at, bold, mood.ink(1.0))?;
            } else {
                pen.words(&cell.name, [x, y + 6.0, w, 20.0], bold, mood.ink(1.0))?;
                let below = [x, y + 26.0, w, 17.0];
                let how = Type::new(12.0, 400);
                pen.words(&cell.detail, below, how, mood.ink(0.7))?;
            }
        }
        Look::Label => pen.words(&cell.name, at, Type::new(12.0, 600), mood.ink(0.72))?,
        Look::Line => pen.plate(at, Corner::Round(0.0), mood.ink(0.1))?,
        Look::Button { glyph, kind } => {
            let round = Corner::Round(7.0);
            let (fill, ink) = match kind {
                Kind::Primary => ((mood.skin.accent, 1.0), (mood.skin.on_accent, 1.0)),
                Kind::Danger => ((DANGER, 1.0), ([255; 3], 1.0)),
                Kind::Quiet => (mood.ink(0.0), mood.ink(0.9)),
                Kind::Plain => (mood.ink(0.08), mood.ink(1.0)),
            };
            let strong = matches!(kind, Kind::Primary | Kind::Danger);
            pen.plate(at, round, fill)?;
            if strong {
                if mood.over || mood.pressed {
                    let part = if mood.pressed { 0.18 } else { 0.1 };
                    pen.plate(at, round, ([0; 3], part))?;
                }
            } else {
                light(pen, at, 7.0, mood)?;
            }
            let mut words = at;
            if !glyph.is_empty() {
                let mark = [x + 10.0, y + (h - 14.0) / 2.0, 14.0, 14.0];
                pen.glyph(glyph, mark, ink)?;
                words = [x + 22.0, y, w - 22.0, h];
            }
            pen.words(&cell.name, words, Type::new(13.0, 600).centered(), ink)?;
        }
        Look::Icon(glyph) => {
            if cell.on == Some(true) {
                pen.plate(at, Corner::Round(RADIUS), mood.ink(0.1))?;
            }
            light(pen, at, RADIUS, mood)?;
            let side = w.min(h) * 0.5;
            pen.glyph(glyph, centered(at, side), mood.ink(0.86))?;
        }
        Look::Mark(glyph, kind) => {
            let ink = match kind {
                Kind::Danger => mood.danger(),
                Kind::Primary => (mood.skin.mark, 1.0),
                Kind::Quiet => mood.ink(0.6),
                Kind::Plain => mood.ink(0.9),
            };
            pen.glyph(glyph, centered(at, w.min(h)), ink)?;
        }
        Look::Face(picture, stand) => face(pen, picture, stand, at, mood)?,
        Look::Badge {
            glyph,
            colour,
            minis,
        } => {
            let round = Corner::Round(9.0);
            let fill = colour.map_or(mood.ink(0.09), |colour| (colour, 1.0));
            pen.plate(at, round, fill)?;
            if let Some(glyph) = glyph {
                let ink = match colour {
                    Some(colour) => (super::skin::text_on(*colour), 1.0),
                    None => mood.ink(0.95),
                };
                pen.glyph(glyph, centered(at, w * 0.56), ink)?;
            } else if minis.is_empty() {
                pen.glyph("grid", centered(at, w * 0.5), mood.ink(0.8))?;
            } else {
                let side = (w - 13.0) / 2.0;
                for (n, (picture, stand)) in minis.iter().enumerate() {
                    let (column, row) = ((n % 2) as f32, (n / 2) as f32);
                    let step = side + 3.0;
                    let place = [x + 5.0 + column * step, y + 5.0 + row * step, side, side];
                    face(pen, picture, stand, place, mood)?;
                }
            }
            if mood.over {
                pen.line(at, round, 2.0, (mood.skin.mark, 0.9))?;
            }
        }
        Look::Crumb(last) => {
            light(pen, at, RADIUS, mood)?;
            let ink = mood.ink(if *last { 1.0 } else { 0.72 });
            let weight = if *last { 600 } else { 400 };
            let inside = [x + 7.0, y, w - 12.0, h];
            pen.words(&cell.name, inside, Type::new(12.0, weight), ink)?;
        }
        Look::Swatch(colour) => {
            let place = centered(at, w.min(h) - 5.0);
            let round = Corner::Round(place[2] / 2.0);
            pen.plate(place, round, (*colour, 1.0))?;
            pen.line(place, round, 1.0, mood.ink(0.18))?;
            if cell.on == Some(true) || mood.over {
                let ring = centered(at, w.min(h));
                let part = if cell.on == Some(true) { 1.0 } else { 0.4 };
                pen.line(ring, Corner::Round(ring[2] / 2.0), 2.0, mood.ink(part))?;
            }
        }
        Look::Words {
            size,
            bold,
            quiet,
            middle,
        } => {
            let mut how = Type::new(*size, if *bold { 600 } else { 400 });
            if *middle {
                how.align = Align::Center;
            }
            if h > size * 2.4 {
                how.lines = (h / (size * 1.35)) as u32;
            }
            if cell.act.is_some() && mood.over {
                pen.plate([x - 5.0, y, w, h], Corner::Round(RADIUS), mood.ink(0.07))?;
            }
            let ink = mood.ink(if *quiet { 0.72 } else { 1.0 });
            pen.words(&cell.name, at, how, ink)?;
        }
        Look::Tile {
            picture,
            stand,
            icon,
            beside,
            dots,
        } => {
            light(pen, at, 10.0, mood)?;
            // It comes a little closer under the hand.
            let grown = if mood.over && !mood.pressed {
                1.06
            } else {
                1.0
            };
            if *beside {
                let side = *icon;
                let place = [x + 10.0, y + (h - side) / 2.0, side, side];
                let place = centered(place, side * grown);
                face(pen, picture, stand, place, mood)?;
                let from = x + 22.0 + side;
                let end = if cell.detail.is_empty() { 0.0 } else { 150.0 };
                let words = [from, y, x + w - from - 10.0 - end, h];
                pen.words(&cell.name, words, Type::new(13.0, 400), mood.ink(1.0))?;
                if end > 0.0 {
                    let mut how = Type::new(11.5, 400);
                    how.align = Align::Right;
                    let place = [x + w - end - 10.0, y, end, h];
                    pen.words(&cell.detail, place, how, mood.ink(0.66))?;
                }
                if *dots {
                    let dot = [x + 2.0, y + h / 2.0 - 5.0, 3.0, 10.0];
                    pen.plate(dot, Corner::Round(1.5), (mood.skin.mark, 1.0))?;
                }
            } else {
                let side = *icon;
                let place = [x + (w - side) / 2.0, y + 12.0, side, side];
                let place = centered(place, side * grown);
                face(pen, picture, stand, place, mood)?;
                let mut how = Type::new(12.0, 400);
                how.align = Align::Center;
                how.lines = 2;
                let top = y + 19.0 + side;
                let words = [x + 5.0, top, w - 10.0, y + h - top - 4.0];
                pen.words(&cell.name, words, how, mood.ink(1.0))?;
                if *dots {
                    let dot = [x + w / 2.0 - 5.0, y + h - 4.0, 10.0, 3.0];
                    pen.plate(dot, Corner::Round(1.5), (mood.skin.mark, 1.0))?;
                }
            }
        }
        Look::Photo(picture, stand) => {
            let round = Corner::Round(10.0);
            match (mood.find)(picture) {
                Some(pixels) => pen.cover(&pixels, at, round)?,
                None => {
                    pen.plate(at, round, mood.ink(0.06))?;
                    face(pen, picture, stand, centered(at, 32.0), mood)?;
                }
            }
            if mood.over {
                pen.line(at, round, 2.0, (mood.skin.mark, 0.9))?;
                let tall = 26.0_f32.min(h);
                let strip = [x, y + h - tall, w, tall];
                pen.plate(strip, Corner::Round(0.0), ([0; 3], 0.55))?;
                let words = [x + 8.0, y + h - tall, w - 16.0, tall];
                pen.words(&cell.name, words, Type::new(11.5, 400), ([255; 3], 1.0))?;
            }
        }
        Look::Widget(card) => {
            draw::card_alone(pen, card, at, mood.skin, mood.find, mood.over)?;
            if !cell.detail.is_empty() {
                let mut how = Type::new(11.5, 400);
                how.align = Align::Center;
                let below = [x, y + h + 3.0, w, 16.0];
                pen.words(&cell.detail, below, how, mood.ink(0.8))?;
            }
        }
        Look::Field => {
            let round = Corner::Round(RADIUS);
            pen.plate(at, round, mood.ink(if mood.focus { 0.04 } else { 0.07 }))?;
            pen.line(at, round, 1.0, mood.ink(0.1))?;
            let under = [x + 1.0, y + h - 2.0, w - 2.0, 2.0];
            let mark = if mood.focus {
                (mood.skin.mark, 1.0)
            } else {
                mood.ink(0.25)
            };
            pen.plate(under, Corner::Round(1.0), mark)?;
            let Some(field) = mood.field else {
                return Ok(());
            };
            let inner = [x + 10.0, y, w - 20.0, h];
            if field.is_empty() {
                pen.words(mood.hint, inner, WRITTEN, mood.ink(0.6))?;
            }
            pen.clipped(inner, |pen| {
                let wide = |text: &str| pen.wide(text, WRITTEN);
                let from = inner[0] - mood.shift;
                let chosen = field.selection();
                if !chosen.is_empty() {
                    let left = wide(&field.up_to(chosen.start));
                    let right = wide(&field.up_to(chosen.end));
                    let place = [from + left, y + 6.0, right - left, h - 12.0];
                    pen.plate(place, Corner::Round(2.0), (mood.skin.accent, 0.45))?;
                }
                let place = [from, y, 4000.0, h];
                pen.words(&field.text(), place, WRITTEN, mood.ink(1.0))?;
                if mood.focus && mood.caret {
                    let caret = from + wide(&field.before());
                    let place = [caret, y + 7.0, 1.2, h - 14.0];
                    pen.plate(place, Corner::Round(0.0), mood.ink(1.0))?;
                }
                Ok(())
            })?;
        }
        Look::Sample(fill, dark) => {
            let box4 = [x, y, w, h - 20.0];
            let round = Corner::Round(6.0);
            pen.plate(box4, round, ([0x6f, 0x86, 0xa8], 1.0))?;
            let bar = [x + 7.0, y + box4[3] - 22.0, w - 14.0, 15.0];
            pen.plate(bar, Corner::Round(4.0), *fill)?;
            for dot in 0..3 {
                let left = bar[0] + 6.0 + dot as f32 * 11.0;
                let ink = if *dark { [255; 3] } else { [0; 3] };
                pen.plate(
                    [left, bar[1] + 4.0, 7.0, 7.0],
                    Corner::Round(3.5),
                    (ink, 0.5),
                )?;
            }
            let chosen = cell.on == Some(true);
            let edge = if chosen {
                (mood.skin.mark, 1.0)
            } else {
                mood.ink(if mood.over { 0.3 } else { 0.12 })
            };
            pen.line(box4, round, if chosen { 2.0 } else { 1.0 }, edge)?;
            let words = [x, y + h - 17.0, w, 16.0];
            pen.words(
                &cell.name,
                words,
                Type::new(11.5, 400).centered(),
                mood.ink(0.86),
            )?;
        }
        Look::Bar(part) => {
            let tall = if mood.over || mood.pressed { 5.0 } else { 4.0 };
            let track = [x, y + (h - tall) / 2.0, w, tall];
            pen.plate(track, Corner::Round(tall / 2.0), mood.ink(0.16))?;
            let full = [x, track[1], w * part.clamp(0.0, 1.0), tall];
            if full[2] > 0.5 {
                let tint = mood.tint.unwrap_or(mood.skin.mark);
                pen.plate(full, Corner::Round(tall / 2.0), (tint, 1.0))?;
            }
            if mood.over && cell.act.is_some() {
                let knob = [x + full[2] - 5.0, y + h / 2.0 - 5.0, 10.0, 10.0];
                pen.plate(knob, Corner::Round(5.0), mood.ink(1.0))?;
            }
        }
        Look::Cover(picture) => {
            let round = Corner::Round((w * 0.22).min(12.0));
            match picture.as_ref().and_then(|picture| (mood.find)(picture)) {
                Some(pixels) => pen.cover(&pixels, at, round)?,
                None => {
                    pen.plate(at, round, mood.ink(0.08))?;
                    pen.glyph("music", centered(at, w * 0.5), mood.ink(0.7))?;
                }
            }
        }
    }
    if mood.focus && !matches!(cell.look, Look::Field) {
        let ring = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
        pen.line(ring, Corner::Round(RADIUS), 2.0, mood.ink(0.92))?;
    }
    Ok(())
}
