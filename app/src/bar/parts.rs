//! How each cell of a sheet is painted.
use super::capy;
use super::draw::{self, centered, Find};
use super::field::Field;
use super::paint::{Align, Corner, Pen, Pixels, Type};
use super::pill::Said;
use super::prefs::look::Sample;
use super::sheet::{Box4, Cell, Kind, Look, Scene, Stands};
use super::skin::{Back, Skin, Tint};
use super::tiles::{Picture, Stand};
use super::wave::{Item, Manner, Pose};
use std::cell::RefCell;
use std::rc::Rc;
use windows::core::Result;

const DANGER: [u8; 3] = [0xe5, 0x48, 0x4d];
const GREEN: [u8; 3] = [0x3f, 0xa9, 0x5f];
/// The corners of what is in a panel: what is pressed, and what holds things.
const RADIUS: f32 = 9.0;
const PRESS: f32 = 10.0;
const CARD: f32 = 14.0;

/// How it is now.
pub(super) struct Mood<'a> {
    pub skin: &'a Skin,
    pub find: Find<'a>,
    pub over: bool,
    pub pressed: bool,
    /// The keyboard is on it, and shows.
    pub focus: bool,
    /// How far it has opened under the hand (0–1).
    pub grow: f32,
    /// How far it is from what it was to what it is, once it was turned (1: it
    /// is there), and of a tray of choices where what is chosen is meanwhile.
    pub turn: f32,
    pub slides: Option<Box4>,
    pub field: Option<&'a Field>,
    /// Said while the field is empty.
    pub hint: &'a str,
    /// The caret is on, and the text goes back by this much.
    pub caret: bool,
    pub shift: f32,
    /// In something as low as the notch, the corners of what is in it: its own
    /// less the gap between them, so that both curves go together.
    pub nested: Option<f32>,
}

impl Mood<'_> {
    /// High contrast: nothing is told by a soft grey.
    fn ink(&self, alpha: f32) -> Tint {
        let alpha = match alpha {
            alpha if !self.skin.strong() || alpha == 0.0 => alpha,
            alpha if alpha >= 0.5 => 1.0,
            alpha => alpha.max(0.28),
        };
        (self.skin.ink, alpha)
    }
    /// Red that is read on this ground.
    fn danger(&self) -> Tint {
        let red = if self.skin.dark {
            crate::colour::mix(DANGER, [255; 3], 0.62)
        } else {
            crate::colour::mix(DANGER, [0; 3], 0.22)
        };
        (red, 1.0)
    }
}

/// The type of a field, for who has to know where its letters are.
pub(super) const WRITTEN: Type = Type::new(13.0, 400);
thread_local! {
    /// The picture of the desktop, while Settings show it.
    pub(super) static DESK: RefCell<Option<Picture>> = const { RefCell::new(None) };
}
/// The same picture made small, for cards, and what is seen of it through a
/// frosted surface.
struct Small {
    of: *const Pixels,
    small: Rc<Pixels>,
    frosted: Rc<Pixels>,
    /// As the ink leaves it, by day and by night.
    inked: [Rc<Pixels>; 2],
    dewed: [Rc<Pixels>; 2],
}
thread_local! {
    static SMALL: RefCell<Option<Small>> = const { RefCell::new(None) };
}

/// Settings were closed: none of it is needed.
pub(super) fn forget_desk() -> Option<Picture> {
    SMALL.set(None);
    DESK.take()
}

#[derive(Clone, Copy, PartialEq)]
enum Seen {
    Sharp,
    Small,
    Frosted,
    Ink(bool),
    Dew(bool),
}
/// The person's own desktop, if it has a picture and it was read.
fn wall(mood: &Mood, how: Seen) -> Option<Rc<Pixels>> {
    let picture = DESK.with_borrow(Clone::clone)?;
    let whole = (mood.find)(&picture)?;
    if how == Seen::Sharp {
        return Some(whole);
    }
    SMALL.with_borrow_mut(|kept| {
        let of = Rc::as_ptr(&whole);
        if kept.as_ref().is_none_or(|kept| kept.of != of) {
            let small = whole.smaller(4);
            let frosted = small.smaller(2).blurred(4);
            *kept = Some(Small {
                of,
                dewed: [false, true]
                    .map(|dark| Rc::new(frosted.clone().coloured(super::vivid::dewed(dark)))),
                frosted: Rc::new(frosted),
                inked: [false, true].map(|dark| {
                    let melted = small.smaller(4).blurred(7);
                    Rc::new(melted.coloured(super::vivid::inked(dark)))
                }),
                small: Rc::new(small),
            });
        }
        let kept = kept.as_ref()?;
        Some(match how {
            Seen::Frosted => &kept.frosted,
            Seen::Ink(dark) => &kept.inked[usize::from(dark)],
            Seen::Dew(dark) => &kept.dewed[usize::from(dark)],
            _ => &kept.small,
        })
        .cloned()
    })
}

/// The type of a note, and the air around it.
pub(super) const NOTED: Type = Type::new(14.0, 400);
pub(super) const PAPER: f32 = 12.0;

fn face(pen: &Pen, picture: &Picture, stand: &Stand, at: Box4, mood: &Mood) -> Result<()> {
    draw::plain_icon(pen, picture, stand, at, mood.skin, mood.find)
}

/// The white page that lies on the desktop of a material: what is seen of it
/// under the bar is what tells one from another.
fn leaf([x, y, w, h]: Box4) -> Box4 {
    [x + w * 0.5, y + 7.0, w * 0.42, h - 7.0]
}
fn paper(pen: &Pen, at: Box4) -> Result<()> {
    let page = leaf(at);
    pen.plate(page, Corner::Round(3.0), ([0xf4; 3], 1.0))?;
    let mut down = page[1] + 7.0;
    while down < page[1] + page[3] - 3.0 {
        let text = [page[0] + 6.0, down, page[2] - 12.0, 2.0];
        pen.plate(text, Corner::Round(1.0), ([0x55; 3], 0.8))?;
        down += 5.0;
    }
    Ok(())
}

/// For a menu: a piece of desktop with a page on it, and the bar over both: what is seen of
/// the page is what tells one material from another.
fn stuff(pen: &Pen, style: &str, (fill, line): (Tint, Tint), [x, y, w, h]: Box4) -> Result<()> {
    // A piece of desktop with a page on it, and the bar over both:
    // what is seen of the page is what tells the styles apart.
    let box4 = [x, y, w, h];
    let round = Corner::Round(6.0);
    let sky: crate::colour::Rgb = [0x4f, 0x78, 0xb8];
    pen.plate(box4, round, (sky, 1.0))?;
    let page = [x + w * 0.42, y + 5.0, w * 0.5, box4[3] - 5.0];
    pen.plate(page, Corner::Round(3.0), ([0xf4; 3], 1.0))?;
    let mut down = page[1] + 6.0;
    while down < y + box4[3] - 3.0 {
        let text = [page[0] + 5.0, down, page[2] - 10.0, 2.0];
        pen.plate(text, Corner::Round(1.0), ([0x55; 3], 0.8))?;
        down += 5.0;
    }
    let bar = [x + 7.0, y + box4[3] - 22.0, w - 14.0, 16.0];
    let corner = Corner::Round(4.0);
    if style == "ink" {
        // Both, melted into one another, with hardly any light.
        let dark = fill.0[0] < 128;
        let mut ground = sky;
        if dark {
            ground = crate::colour::mix(sky, [0; 3], 0.72);
        }
        pen.plate(bar, corner, (ground, 1.0))?;
        for step in 0..6 {
            let from = bar[2] * (0.28 + step as f32 * 0.05);
            let part = [bar[0] + from, bar[1], bar[2] - from, bar[3]];
            pen.plate(part, corner, ([0xe4; 3], if dark { 0.03 } else { 0.24 }))?;
        }
    }
    if fill.1 > 0.0 {
        pen.plate(bar, corner, fill)?;
        if style == "dew" {
            // The page is seen through it, and the light along its top.
            pen.line(bar, corner, 1.0, ([255; 3], 0.34))?;
            let top = [bar[0] + 4.0, bar[1], bar[2] - 8.0, 1.0];
            pen.plate(top, Corner::Round(0.5), ([255; 3], 0.7))?;
        } else if style == "glass" {
            for (step, light) in [0.95, 0.4, 0.18].into_iter().enumerate() {
                let off = step as f32;
                let ring = [
                    bar[0] + off,
                    bar[1] + off,
                    bar[2] - off * 2.0,
                    bar[3] - off * 2.0,
                ];
                pen.line(ring, Corner::Round(4.0 - off), 1.0, ([255; 3], light))?;
            }
        } else {
            pen.line(bar, corner, 1.0, line)?;
        }
    }
    let icons: [crate::colour::Rgb; 3] =
        [[0xf2, 0x70, 0x5f], [0xe3, 0xab, 0x3a], [0x2b, 0xb6, 0xa3]];
    for (at, colour) in icons.into_iter().enumerate() {
        let left = bar[0] + 5.0 + at as f32 * 12.0;
        let icon = [left, bar[1] + 3.5, 9.0, 9.0];
        pen.plate(icon, Corner::Round(2.5), (colour, 1.0))?;
    }
    Ok(())
}

/// The line around the one that is chosen, or under the hand, and its name.
fn chosen_one(pen: &Pen, cell: &Cell, art: Box4, mood: &Mood) -> Result<()> {
    let on = cell.on == Some(true);
    let (edge, ink) = if on {
        (2.0, (mood.skin.mark, 1.0))
    } else {
        (1.0, mood.ink(if mood.over { 0.3 } else { 0.12 }))
    };
    pen.line(art, Corner::Round(CARD), edge, ink)?;
    let [x, y, w, h] = cell.at;
    let _ = y;
    let words = [x, art[1] + h - 19.0, w, 17.0];
    let how = Type::new(12.0, if on { 600 } else { 400 }).centered();
    pen.words(
        &cell.name,
        words,
        how,
        mood.ink(if on { 1.0 } else { 0.86 }),
    )
}

/// The dock over a piece of desktop, painted as the dock paints itself, and
/// maybe with a page under it.
fn stage(pen: &Pen, sample: &Sample, at: Box4, page: bool, mood: &Mood) -> Result<()> {
    desktop(pen, at, None, mood)?;
    if page {
        paper(pen, at)?;
    }
    stands(pen, sample, at, [0.0; 2], page, mood)
}

/// Where the bar of a sample is on its desktop, and how small.
fn place_of(sample: &Sample, [x, y, w, h]: Box4) -> (Box4, f32) {
    let part = sample.fits([w, h]);
    let (long, deep) = (sample.long * part, sample.depth * part);
    let gap = (h * 0.09).min(14.0);
    let from = match sample.edge.as_str() {
        "top" => [x + (w - long) / 2.0, y + gap],
        "left" => [x + gap, y + (h - long) / 2.0],
        "right" => [x + w - gap - deep, y + (h - long) / 2.0],
        _ => [x + (w - long) / 2.0, y + h - gap - deep],
    };
    let size = if sample.upright() {
        [deep, long]
    } else {
        [long, deep]
    };
    ([from[0], from[1], size[0], size[1]], part)
}

/// The dock in the viewer while a way to move is seen: into the notch, out of
/// it, and something that is opened from it.
fn shown_moving(
    pen: &Pen,
    sample: &Sample,
    at: Box4,
    seen: super::shows::Way,
    mood: &Mood,
) -> Result<()> {
    desktop(pen, at, None, mood)?;
    let ([x, y, w, h], part) = place_of(sample, at);
    // Towards its edge, and away from it.
    let [ox, oy] = match sample.edge.as_str() {
        "top" => [0.0, -1.0],
        "left" => [-1.0, 0.0],
        "right" => [1.0, 0.0],
        _ => [0.0, 1.0],
    };
    // The notch, on the side of the edge.
    let (long, thin) = (74.0 * part, 18.0 * part);
    let (pw, ph) = if ox == 0.0 {
        (long, thin)
    } else {
        (thin, long)
    };
    let pill = [
        x + (w - pw) / 2.0 * (1.0 + ox),
        y + (h - ph) / 2.0 * (1.0 + oy),
        pw,
        ph,
    ];
    let body = if seen.part < 1.0 {
        seen.part
    } else {
        seen.dock[1]
    };
    if body < 1.0 && seen.part >= 1.0 {
        pen.seen_so(at, 1.0 - body, |pen| {
            pen.plate(pill, Corner::Round(thin / 2.0), ([16; 3], 0.94))
        })?;
    }
    let far = seen.dock[0] * part;
    let draw = |pen: &Pen| stands(pen, sample, at, [ox * far, oy * far], false, mood);
    if seen.part < 1.0 {
        let grown = super::motion::between(pill, [x, y, w, h], seen.part);
        let ends = sample.skin.radius.min(sample.depth / 2.0) * part;
        let round = thin / 2.0 + (ends - thin / 2.0) * seen.part;
        pen.inside(grown, Corner::Round(round), |pen| {
            pen.plate(
                grown,
                Corner::Round(0.0),
                ([16; 3], 0.94 * (1.0 - seen.part)),
            )?;
            pen.seen_so(at, (seen.part * 3.0).min(1.0), draw)
        })?;
    } else {
        pen.seen_so(at, seen.dock[1], draw)?;
    }
    let [far, much] = seen.panel;
    if much <= 0.0 {
        return Ok(());
    }
    // What is opened: a small group, over the first tiles.
    let room = 10.0;
    let (bw, bh) = (132.0, 78.0f32.min(at[3] - h - room * 3.0).max(40.0));
    let box4 = match sample.edge.as_str() {
        "top" => [x + 14.0, y + h + room, bw, bh],
        "left" => [x + w + room, y + 6.0, bw, bh],
        "right" => [x - room - bw, y + 6.0, bw, bh],
        _ => [x + 14.0, y - room - bh, bw, bh],
    };
    // It unfolds from the tile that was touched, as it does on the dock.
    let bud = [
        box4[0]
            + if ox == 0.0 {
                4.0
            } else {
                (bw - 14.0) * (1.0 + ox) / 2.0
            },
        box4[1]
            + if oy == 0.0 {
                4.0
            } else {
                (bh - 14.0) * (1.0 + oy) / 2.0
            },
        if ox == 0.0 { 30.0 } else { 14.0 },
        if oy == 0.0 { 30.0 } else { 14.0 },
    ];
    let shape = super::motion::between(box4, bud, far.clamp(0.0, 1.0));
    pen.seen_so(at, much, |pen| {
        pen.inside(shape, Corner::Round(11.0), |pen| {
            let round = Corner::Round(11.0);
            let dark = sample.skin.dark;
            let fill = if dark { [0x1c; 3] } else { [0xf7; 3] };
            pen.plate(box4, round, (fill, 0.95))?;
            pen.line(
                box4,
                round,
                1.0,
                (if dark { [255; 3] } else { [0; 3] }, 0.1),
            )?;
            let head = [box4[0] + 12.0, box4[1] + 11.0, 46.0, 6.0];
            pen.plate(head, Corner::Round(3.0), (sample.skin.ink, 0.6))?;
            let side = 20.0;
            let rows = if bh > 72.0 { 2 } else { 1 };
            for nth in 0..rows * 4 {
                let tint = match nth % 4 {
                    0 => sample.skin.accent,
                    more => LITTLE[more - 1],
                };
                let left = box4[0] + 12.0 + (nth % 4) as f32 * (side + 9.0);
                let top = box4[1] + 25.0 + (nth / 4) as f32 * (side + 5.0);
                pen.plate([left, top, side, side], Corner::Round(6.0), (tint, 0.9))?;
            }
            Ok(())
        })
    })
}

/// The dock in the viewer with a pointer that goes over its icons.
fn shown_under(
    pen: &Pen,
    sample: &Sample,
    at: Box4,
    [along, seen]: [f32; 2],
    mood: &Mood,
) -> Result<()> {
    desktop(pen, at, None, mood)?;
    let (bar, part) = place_of(sample, at);
    let under = sample.under;
    let how = Manner {
        size: sample.size,
        zoom: under.zoom,
        springy: under.springy,
        calm: under.calm,
    };
    let items = sample.tiles.iter().zip(&sample.places);
    let items: Vec<Item> = items
        .map(|(tile, [begins, length])| Item {
            center: begins + length / 2.0,
            length: *length,
            grows: tile.grows(),
        })
        .collect();
    let edge = sample.pad[0] + sample.size * 0.3;
    let along = edge + (sample.long - edge * 2.0).max(0.0) * along;
    let over = items
        .iter()
        .position(|one| (one.center - along).abs() <= one.length / 2.0)
        .filter(|_| seen > 0.5);
    let hand = (seen > 0.5).then_some(along);
    let poses = super::shows::poses(items.clone(), hand, how);
    backs(pen, sample, at, [0.0; 2], false, mood)?;
    pen.moved([bar[0], bar[1]], part, |pen| {
        rank(pen, sample, &poses, mood)
    })?;
    // The name of the one it is on, as the dock says it.
    let upright = sample.upright();
    if let Some(on) = over.filter(|_| under.names) {
        let (tile, pose) = (&sample.tiles[on], poses.get(on));
        let name = tile.name.trim();
        if !name.is_empty() {
            let how = Type::new(12.0, 500).centered();
            let long = (pen.wide(name, how) + 20.0).min(170.0);
            let grown = pose.map_or(0.0, |pose| (pose.scale - 1.0) * sample.size + pose.lift);
            let middle = items[on].center + pose.map_or(0.0, |pose| pose.push);
            let off = grown * part + 7.0;
            let place = match sample.edge.as_str() {
                "top" => [bar[0] + middle * part - long / 2.0, bar[1] + bar[3] + off],
                "left" => [bar[0] + bar[2] + off, bar[1] + middle * part - 12.0],
                "right" => [bar[0] - off - long, bar[1] + middle * part - 12.0],
                _ => [bar[0] + middle * part - long / 2.0, bar[1] - off - 24.0],
            };
            let left = place[0].clamp(at[0] + 4.0, (at[0] + at[2] - long - 4.0).max(at[0] + 4.0));
            let chip = [left, place[1].max(at[1] + 3.0), long, 24.0];
            let (fill, ink) = if sample.skin.dark {
                ([0x22; 3], [255; 3])
            } else {
                ([0xf8; 3], [0x1c; 3])
            };
            pen.plate(chip, Corner::Round(8.0), (fill, 0.96))?;
            pen.words(name, chip, how, (ink, 1.0))?;
        }
    }
    let middle = sample.pad[1] + sample.size * 0.58;
    let [px, py] = if upright {
        [bar[0] + middle * part, bar[1] + along * part]
    } else {
        [bar[0] + along * part, bar[1] + middle * part]
    };
    pen.svg(HAND, [px, py, 15.0, 21.0], seen)
}
const HAND: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 15 21"><path d="M1 1v15.2l3.6-3.4 2.5 6 2.7-1.1-2.5-5.9H12z" fill="#fff" stroke="#16181c" stroke-width="1.2" stroke-linejoin="round"/></svg>"##;

/// The bar and what is seen through it, this far from its place.
fn stands(
    pen: &Pen,
    sample: &Sample,
    at: Box4,
    off: [f32; 2],
    page: bool,
    mood: &Mood,
) -> Result<()> {
    backs(pen, sample, at, off, page, mood)?;
    let ([x, y, ..], part) = place_of(sample, at);
    let from = [x + off[0], y + off[1]];
    pen.moved(from, part, |pen| rank(pen, sample, &[], mood))
}

/// What is seen through the bar.
fn backs(
    pen: &Pen,
    sample: &Sample,
    at: Box4,
    [dx, dy]: [f32; 2],
    page: bool,
    mood: &Mood,
) -> Result<()> {
    let ([bx, by, bw, bh], part) = place_of(sample, at);
    let bar = [bx + dx, by + dy, bw, bh];
    // Windows blurs what is behind the real one: here it is told by hand.
    let radius = sample.skin.radius.min(sample.depth / 2.0) * part;
    let behind = match sample.skin.back {
        Back::Nothing => None,
        Back::Ink(dark) => Some(Seen::Ink(dark)),
        Back::Dew(dark) => Some(Seen::Dew(dark)),
        _ => Some(Seen::Frosted),
    };
    if let Some(how) = behind {
        let round = Corner::Round(radius);
        match wall(mood, how) {
            Some(picture) => pen.through(&picture, at, bar, round)?,
            None => pen.plate(bar, round, (dusk(mood), 1.0))?,
        }
        if page && how == Seen::Frosted {
            // The page too, with no edge to it.
            let [left, _, wide, _] = leaf(at);
            let edge = 9.0;
            for step in 0..6 {
                let off = edge * (step as f32 / 5.0 * 2.0 - 1.0);
                let (from, to) = (
                    (left + off).max(bar[0]),
                    (left + wide - off).min(bar[0] + bar[2]),
                );
                if to > from {
                    let part = [from, bar[1], to - from, bar[3]];
                    pen.plate(part, Corner::Round(2.0), ([0xe4; 3], 0.27))?;
                }
            }
        }
    }
    Ok(())
}

/// The bar of a sample and its tiles, as big as they are, from the corner.
/// `poses` is how each one is moved, if any is.
fn rank(pen: &Pen, sample: &Sample, poses: &[Pose], mood: &Mood) -> Result<()> {
    let upright = sample.upright();
    let look = draw::Look {
        skin: &sample.skin,
        size: sample.size,
        gap: 0.0,
        edge: &sample.edge,
        over: false,
        pressed: false,
        focus: false,
        dots: sample.dots,
        launching: false,
        end: false,
        goes: false,
        still: true,
        find: mood.find,
    };
    let whole = if upright {
        [0.0, 0.0, sample.depth, sample.long]
    } else {
        [0.0, 0.0, sample.long, sample.depth]
    };
    let radius = sample.skin.radius.min(sample.depth / 2.0);
    if sample.skin.fill.1 > 0.0 {
        pen.material(whole, radius, sample.skin.fill, &sample.skin)?;
    }
    for (nth, (tile, [begins, length])) in sample.tiles.iter().zip(&sample.places).enumerate() {
        let off = sample.pad[1];
        let pose = poses.get(nth);
        let (scale, lift, push) =
            pose.map_or((1.0, 0.0, 0.0), |pose| (pose.scale, pose.lift, pose.push));
        // It grows from its side of the edge, and from its middle along it.
        let along = begins + length * (1.0 - scale) / 2.0 + push;
        let across = match sample.edge.as_str() {
            "top" | "left" => off + lift,
            _ => off + sample.size * (1.0 - scale) - lift,
        };
        let (left, top, wide) = if upright {
            (across, along, sample.size)
        } else {
            (along, across, *length)
        };
        let room = draw::ROOM * scale;
        let corner = [left - room, top - room];
        pen.moved(corner, scale, |pen| draw::tile(pen, tile, wide, &look))?;
    }
    Ok(())
}

/// What a desktop without a picture is told by.
/// She in her pond, by day or by night, in a circle.
pub(super) fn pond(
    pen: &Pen,
    at: super::sheet::Box4,
    state: capy::State,
    (sky, water): (crate::colour::Rgb, crate::colour::Rgb),
) -> Result<()> {
    let [x, y, w, h] = at;
    let (t, since) = capy::moment(state);
    pen.inside(at, Corner::Round(w.min(h) / 2.0), |pen| {
        pen.plate(at, Corner::Round(0.0), (sky, 1.0))?;
        let under = [x, y + h * 0.58, w, h * 0.42];
        pen.plate(under, Corner::Round(0.0), (water, 1.0))?;
        pen.svg(&capy::drawing(state, t, since), at, 1.0)
    })
}

fn dusk(mood: &Mood) -> crate::colour::Rgb {
    grounds(mood.skin.dark).1
}
fn sky(mood: &Mood) -> crate::colour::Rgb {
    grounds(mood.skin.dark).0
}
/// The sky and the water of her pond.
pub(super) const fn grounds(dark: bool) -> (crate::colour::Rgb, crate::colour::Rgb) {
    if dark {
        ([0x1f, 0x2a, 0x44], [0x1f, 0x3f, 0x52])
    } else {
        ([0xf3, 0xe4, 0xcb], [0x86, 0xb2, 0xa7])
    }
}

/// Several lines, as many as there is room for.
fn many(size: f32, tall: f32) -> Type {
    let mut how = Type::new(size, 400);
    how.lines = ((tall / (size * 1.3)) as u32).max(1);
    how.top = how.lines > 1;
    how
}

fn switch(pen: &Pen, on: bool, at: Box4, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    let round = Corner::Round(h / 2.0);
    // How much of it is on: all or nothing, but while it is turned.
    let part = if on { mood.turn } else { 1.0 - mood.turn };
    if part < 1.0 {
        pen.plate(at, round, mood.ink(0.06))?;
        pen.line(at, round, 1.0, mood.ink(0.55))?;
    }
    if part > 0.0 {
        pen.plate(at, round, (mood.skin.accent, part))?;
    }
    let side = if mood.over { h - 6.0 } else { h - 8.0 };
    let middle = x + h / 2.0 + (w - h) * part;
    // It stretches a little on its way.
    let long = side + 5.0 * (1.0 - (part * 2.0 - 1.0).abs());
    let knob = [middle - long / 2.0, y + (h - side) / 2.0, long, side];
    let ink = if part > 0.5 {
        (mood.skin.on_accent, 1.0)
    } else {
        mood.ink(0.72)
    };
    pen.plate(knob, Corner::Round(side / 2.0), ink)
}

/// What is chosen among several on a tray.
fn picked(pen: &Pen, at: Box4, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    let light = if mood.skin.dark { 0.14 } else { 1.0 };
    pen.plate(at, Corner::Round(6.0), ([255; 3], light))?;
    pen.line(at, Corner::Round(6.0), 1.0, mood.ink(0.08))?;
    let mark = [x + w / 2.0 - 8.0, y + h - 4.0, 16.0, 3.0];
    pen.plate(mark, Corner::Round(1.5), (mood.skin.mark, 1.0))
}

/// A row that can be used, inside its card.
fn row_light(pen: &Pen, [x, y, w, h]: Box4, mood: &Mood) -> Result<()> {
    light(pen, [x + 3.0, y + 3.0, w - 6.0, h - 6.0], 6.0, mood)
}

/// A name, and what is said under it, in the middle of their room.
fn said(pen: &Pen, cell: &super::sheet::Cell, at: Box4, name: f32, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    if cell.detail.is_empty() {
        let mut how = many(13.5, name);
        how.top = false;
        return pen.words(&cell.name, at, how, mood.ink(1.0));
    }
    let under = h - 24.0 - name;
    let place = [x, y + 12.0, w, name];
    pen.words(&cell.name, place, many(13.5, name), mood.ink(1.0))?;
    let place = [x, y + 13.0 + name, w, under];
    pen.words(&cell.detail, place, many(12.0, under), mood.ink(0.72))
}

const LITTLE: [crate::colour::Rgb; 3] = [[79, 142, 247], [63, 182, 139], [232, 93, 93]];

fn little_dock(pen: &Pen, at: Box4, part: f32, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    pen.plate(at, Corner::Round(5.0), ([255; 3], 0.34 * part))?;
    let along = w > h;
    let (long, side) = if along { (w, h - 7.0) } else { (h, w - 7.0) };
    let step = side + 3.5;
    let from = (long - step * 4.0 + 3.5) / 2.0;
    let tints = std::iter::once(mood.skin.accent).chain(LITTLE);
    for (nth, tint) in tints.enumerate() {
        let far = from + nth as f32 * step;
        let place = if along {
            [x + far, y + 3.5, side, side]
        } else {
            [x + 3.5, y + far, side, side]
        };
        pen.plate(place, Corner::Round(3.0), (tint, part))?;
    }
    Ok(())
}

/// The notch on the lower edge of a small desktop; `grow` opens it with a song.
fn little_notch(
    pen: &Pen,
    [middle, edge]: [f32; 2],
    [w, h]: [f32; 2],
    off: f32,
    grow: f32,
    mood: &Mood,
) -> Result<()> {
    let (wide, tall) = (w + (104.0 - w) * grow, h + (25.0 - h) * grow);
    let [x, y] = [middle - wide / 2.0, edge - off - tall];
    // Joined to the edge, its lower corners are out of sight.
    let under = if off > 0.0 { 0.0 } else { 8.0 };
    let round = Corner::Round((tall / 2.0).min(9.0));
    pen.plate([x, y, wide, tall + under], round, ([17; 3], 1.0))?;
    let ink = ((grow - 0.45) / 0.55).clamp(0.0, 1.0);
    if ink <= 0.0 {
        return Ok(());
    }
    let cover = [x + 6.0, y + 5.0, 15.0, 15.0];
    pen.plate(cover, Corner::Round(4.0), (mood.skin.accent, ink))?;
    let note = super::skin::text_on(mood.skin.accent);
    pen.glyph("music", centered(cover, 9.0), (note, ink))?;
    for (down, long, part) in [(8.0, 34.0, 0.95), (14.0, 22.0, 0.5)] {
        let line = [x + 27.0, y + down, long, 3.0];
        pen.plate(line, Corner::Round(1.5), ([255; 3], part * ink))?;
    }
    for (nth, high) in [7.0, 12.0, 9.0, 5.0].into_iter().enumerate() {
        let high = high * ink;
        let bar = [
            x + wide - 24.0 + nth as f32 * 4.5,
            y + (25.0 - high) / 2.0,
            2.5,
            high,
        ];
        pen.plate(bar, Corner::Round(1.25), (mood.skin.accent, ink))?;
    }
    Ok(())
}

/// The desktop, small, with what the dock does on it.
fn desktop(pen: &Pen, at: Box4, scene: Option<Scene>, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    let round = Corner::Round(if w > 360.0 { CARD } else { PRESS });
    let how = if w > 360.0 { Seen::Sharp } else { Seen::Small };
    let own = wall(mood, how);
    pen.inside(at, round, |pen| {
        match &own {
            Some(picture) => pen.through(picture, at, at, round)?,
            // There is none, or it is still being read: sky and water.
            None => {
                pen.plate(at, round, (sky(mood), 1.0))?;
                let water = [x, y + h * 0.55, w, h * 0.45];
                pen.plate(water, Corner::Round(0.0), (dusk(mood), 1.0))?;
            }
        }
        let Some(scene) = scene else { return Ok(()) };
        let window = match scene {
            Scene::Dock => Some(h * 0.62),
            Scene::Covered => Some(h),
            _ => None,
        };
        if let Some(tall) = window {
            let place = [x + w * 0.16, y + h * 0.14, w * 0.68, tall - h * 0.08];
            pen.plate(place, Corner::Round(4.0), ([250; 3], 0.94))?;
            let bar = [place[0], place[1] + 9.0, place[2], 1.0];
            pen.plate(bar, Corner::Round(0.0), ([0; 3], 0.12))?;
        }
        let middle = x + w / 2.0;
        match scene {
            Scene::Dock => little_dock(pen, [middle - 30.0, y + h - 19.0, 60.0, 15.0], 1.0, mood),
            Scene::Covered => little_notch(pen, [middle, y + h], [34.0, 6.0], 0.0, 0.0, mood),
            Scene::Attached => {
                little_notch(pen, [middle, y + h], [44.0, 8.0], 0.0, mood.grow, mood)
            }
            Scene::Floating => {
                little_notch(pen, [middle, y + h], [40.0, 10.0], 5.0, mood.grow, mood)
            }
            Scene::Dot => little_notch(pen, [middle, y + h], [12.0, 12.0], 5.0, mood.grow, mood),
        }
    })?;
    pen.line(at, round, 1.0, mood.ink(0.12))
}

/// A window over the desktop, or all of the screen taken; and what is seen of
/// Booki with it.
fn happens(pen: &Pen, at: Box4, window: u8, stands: Stands, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    let middle = x + w / 2.0;
    match window {
        1 => {
            let place = [x, y, w, h];
            pen.plate(place, Corner::Round(0.0), ([246; 3], 0.96))?;
            pen.plate([x, y, w, 22.0], Corner::Round(0.0), ([226; 3], 1.0))?;
            for (nth, part) in [0.42, 0.62, 0.55, 0.3].into_iter().enumerate() {
                let line = [
                    x + 28.0,
                    y + 42.0 + nth as f32 * 18.0,
                    (w - 56.0) * part,
                    7.0,
                ];
                pen.plate(line, Corner::Round(3.5), ([0; 3], 0.1))?;
            }
        }
        2 => {
            pen.plate(at, Corner::Round(0.0), ([10, 12, 18], 1.0))?;
            let round = [middle - 24.0, y + h / 2.0 - 24.0, 48.0, 48.0];
            pen.plate(round, Corner::Round(24.0), ([255; 3], 0.14))?;
            pen.glyph("play", centered(round, 20.0), ([255; 3], 0.9))?;
        }
        _ => {}
    }
    match stands {
        Stands::Dock => {
            let place = [middle - 74.0, y + h - 44.0, 148.0, 34.0];
            // Over a white page its own veil would not be seen.
            pen.plate(place, Corner::Round(10.0), ([17; 3], 0.92))?;
            little_dock(pen, place, 1.0, mood)
        }
        Stands::Notch(Scene::Dot) => {
            little_notch(pen, [middle, y + h], [18.0, 18.0], 8.0, 0.0, mood)
        }
        Stands::Notch(Scene::Floating) => {
            little_notch(pen, [middle, y + h], [84.0, 14.0], 8.0, 0.0, mood)
        }
        Stands::Notch(_) => little_notch(pen, [middle, y + h], [84.0, 12.0], 0.0, 0.0, mood),
        Stands::Nothing => Ok(()),
    }
}

/// The notch as large as it is, on the edge of a desktop.
fn says(pen: &Pen, at: Box4, said: Option<&Said>, scene: Scene, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    let (middle, end) = (x + w / 2.0, y + h);
    let skin = mood.skin;
    let Some(said) = said else {
        let (size, off) = match scene {
            Scene::Dot => ([18.0, 18.0], 8.0),
            Scene::Floating => ([128.0, 16.0], 8.0),
            _ => ([112.0, 12.0], 0.0),
        };
        return little_notch(pen, [middle, end], size, off, 0.0, mood);
    };
    let name = Type::new(12.0, 600);
    let value = Type::new(12.0, 500);
    let long = |text: &str, how| match text {
        "" => 0.0,
        text => pen.wide(text, how).ceil() + 8.0,
    };
    let (first, last) = (long(&said.name, name), long(&said.value, value));
    let wide = (24.0 + 16.0 + first + last).min(w - 24.0);
    let off = if scene == Scene::Attached { 0.0 } else { 8.0 };
    let place = [middle - wide / 2.0, end - off - 30.0, wide, 30.0];
    let round = if off > 0.0 { 15.0 } else { 11.0 };
    // Joined to the edge, its lower corners are out of sight.
    let under = if off > 0.0 { 0.0 } else { round * 2.0 };
    let plate = [place[0], place[1], wide, 30.0 + under];
    let base = skin.fill.0;
    let fill = said.tone.map_or(base, |tone| {
        crate::colour::mix(base, tone, if skin.dark { 0.27 } else { 0.2 })
    });
    pen.plate(plate, Corner::Round(round), (fill, 1.0))?;
    if let (Some(part), Some(tone)) = (said.part, said.tone) {
        pen.clipped([place[0], place[1], wide * part, 30.0], |pen| {
            pen.plate(plate, Corner::Round(round), (tone, 0.3))
        })?;
    }
    let line = said.tone.map_or(mood.ink(0.12), |tone| (tone, 0.42));
    pen.line(plate, Corner::Round(round), 1.0, line)?;
    let ink = said.tone.map_or(mood.ink(0.85), |tone| {
        let far = if skin.dark { 0.42 } else { 0.3 };
        (crate::colour::mix(tone, skin.ink, far), 1.0)
    });
    let mark = [place[0] + 12.0, place[1] + 7.0, 16.0, 16.0];
    pen.glyph(said.glyph, mark, ink)?;
    let text = [mark[0] + 23.0, place[1], first, 30.0];
    pen.words(&said.name, text, name, mood.ink(1.0))?;
    let text = [place[0] + wide - 12.0 - last + 8.0, place[1], last, 30.0];
    pen.words(&said.value, text, value, mood.ink(0.78))
}

/// Something that was copied. What pressing it does is said under the hand,
/// and that it was done, where it was done.
fn copied(pen: &Pen, one: &super::clips::Face, at: Box4, mood: &Mood) -> Result<()> {
    let [x, y, w, h] = at;
    let round = Corner::Round(CARD);
    let mut ink = mood.ink(1.0);
    let mut photo = false;
    if let Some(colour) = one.colour {
        pen.plate(at, round, (colour, 1.0))?;
        let dark = crate::colour::luminance(colour) > 0.36;
        ink = (if dark { [18; 3] } else { [255; 3] }, 1.0);
        if mood.over || mood.pressed {
            pen.plate(at, round, (ink.0, 0.07))?;
        }
    } else if let Some((picture, stand)) = &one.photo {
        match (mood.find)(picture) {
            Some(pixels) => {
                pen.cover(&pixels, at, round)?;
                photo = true;
                ink = ([255; 3], 1.0);
            }
            None => {
                pen.plate(at, round, mood.ink(0.06))?;
                face(pen, picture, stand, centered(at, 32.0), mood)?;
            }
        }
    } else {
        let light = match (mood.pressed, mood.over) {
            (true, _) => 0.06,
            (_, true) => 0.1,
            _ => 0.05,
        };
        pen.plate(at, round, mood.ink(light))?;
    }
    if one.done || one.nth.is_some() || (mood.over && photo) {
        pen.line(at, round, 1.5, (mood.skin.mark, 1.0))?;
    } else {
        pen.line(at, round, 1.0, mood.ink(0.08))?;
    }
    const IN: f32 = 12.0;
    let room = w - IN * 2.0;
    let mut top = y + 11.0;
    if !one.title.is_empty() {
        let mut from = x + IN;
        if !one.glyph.is_empty() {
            let mark = [from, top + 1.0, 14.0, 14.0];
            pen.glyph(one.glyph, mark, (ink.0, ink.1 * 0.8))?;
            from += 20.0;
        }
        let place = [from, top - 1.0, x + w - IN - from, 18.0];
        pen.words(&one.title, place, Type::new(12.5, 600), ink)?;
        top += 21.0;
    }
    let tall = y + h - 32.0 - top;
    if !one.text.is_empty() && tall > 14.0 {
        let mut how = Type::new(12.0, 400);
        (how.lines, how.top) = ((tall / 16.2).max(1.0) as u32, true);
        let part = if one.title.is_empty() { 1.0 } else { 0.72 };
        pen.words(&one.text, [x + IN, top, room, tall], how, (ink.0, part))?;
    }
    let foot = [x + 8.0, y + h - 31.0, 0.0, 23.0];
    let says = one.done || (mood.over && !mood.pressed) || one.nth.is_some();
    if says {
        let key = match one.nth {
            Some(nth) if !one.done => format!("{nth}"),
            _ => one.key.clone(),
        };
        let how = Type::new(11.5, 600);
        let glyph = if one.done { "check" } else { "copy" };
        let long = pen.wide(&key, how).ceil();
        let own = [foot[0], foot[1], long + 33.0, foot[3]];
        pen.plate(own, Corner::Round(8.0), (mood.skin.accent, 1.0))?;
        let on = (mood.skin.on_accent, 1.0);
        pen.glyph(glyph, [own[0] + 8.0, own[1] + 5.5, 12.0, 12.0], on)?;
        let words = [own[0] + 25.0, own[1], long + 2.0, own[3]];
        return pen.words(&key, words, how, on);
    }
    let how = Type::new(11.0, 400);
    if photo {
        let long = pen.wide(&one.info, how).ceil().min(room - 60.0);
        let own = [foot[0], foot[1], long + 16.0, foot[3]];
        pen.plate(own, Corner::Round(8.0), ([0; 3], 0.62))?;
        return pen.words(
            &one.info,
            [own[0] + 8.0, own[1], long + 2.0, own[3]],
            how,
            ink,
        );
    }
    let place = [x + IN, foot[1], room - 52.0, foot[3]];
    pen.words(&one.info, place, how, (ink.0, 0.72))
}

fn light(pen: &Pen, at: Box4, radius: f32, mood: &Mood) -> Result<()> {
    if mood.over || mood.pressed {
        let part = if mood.pressed { 0.05 } else { 0.09 };
        pen.plate(at, Corner::Round(radius), mood.ink(part))?;
        if mood.skin.strong() {
            pen.line(at, Corner::Round(radius), 2.0, (mood.skin.mark, 1.0))?;
        }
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
            let press = mood.nested.unwrap_or(PRESS);
            let round = Corner::Round(press);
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
                light(pen, at, press, mood)?;
            }
            let mut words = at;
            if !glyph.is_empty() {
                // The glyph and its words go together, in the middle.
                let long = pen.wide(&cell.name, Type::new(13.0, 600)).min(w - 34.0);
                let from = x + ((w - long - 22.0) / 2.0).max(8.0);
                let mark = [from, y + (h - 14.0) / 2.0, 14.0, 14.0];
                pen.glyph(glyph, mark, ink)?;
                words = [from + 22.0, y, long + 2.0, h];
            }
            pen.words(&cell.name, words, Type::new(13.0, 600).centered(), ink)?;
        }
        Look::Icon(glyph) => {
            if cell.on == Some(true) {
                pen.plate(at, Corner::Round(RADIUS), mood.ink(0.1))?;
            }
            light(pen, at, mood.nested.unwrap_or(RADIUS), mood)?;
            let side = w.min(h) * 0.5;
            pen.glyph(glyph, centered(at, side), mood.ink(0.86))?;
        }
        Look::Mark("pulso-wordmark", _) => pen.glyph("pulso-wordmark", at, mood.ink(1.0))?,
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
            shows,
            many,
        } => {
            let round = Corner::Round(w * 0.24);
            let fill = colour.map_or(mood.ink(0.09), |colour| (colour, 0.28));
            pen.plate(at, round, fill)?;
            pen.line(
                at,
                round,
                1.0,
                colour.map_or(mood.ink(0.07), |colour| (colour, 0.5)),
            )?;
            if let Some(glyph) = glyph {
                let ink = match colour {
                    Some(colour) => (draw::ink_on_veil(*colour, mood.skin.dark), 1.0),
                    None => mood.ink(0.95),
                };
                pen.glyph(glyph, centered(at, w * 0.56), ink)?;
            } else if minis.is_empty() {
                pen.glyph("grid", centered(at, w * 0.5), mood.ink(0.8))?;
            }
            for (nth, [left, top, side]) in super::tiles::seats(*shows, *many)
                .into_iter()
                .enumerate()
                .filter(|_| glyph.is_none())
            {
                let place = [x + left * w, y + top * w, side * w, side * w];
                if *shows == super::tiles::Shows::Mosaic && nth == 3 && *many > 4 {
                    pen.plate(place, Corner::Round(place[2] * 0.28), mood.ink(0.16))?;
                    let how = Type::new(place[2] * 0.52, 700).centered();
                    pen.words(&format!("+{}", many - 3), place, how, mood.ink(0.95))?;
                } else if let Some((picture, stand)) = minis.get(nth) {
                    face(pen, picture, stand, place, mood)?;
                }
            }
            if mood.over {
                pen.line(at, round, 2.0, (mood.skin.mark, 0.9))?;
            }
        }
        Look::Way | Look::Pane => {
            let round = Corner::Round(CARD);
            let on = cell.on == Some(true);
            let much = if on || mood.over { 0.09 } else { 0.045 };
            pen.plate(at, round, mood.ink(much))?;
            let line = if on {
                (mood.skin.mark, 1.0)
            } else {
                mood.ink(0.08)
            };
            pen.line(at, round, if on { 2.0 } else { 1.0 }, line)?;
            if cell.look == Look::Pane {
                return Ok(());
            }
            let under = [x + 4.0, y + h - 26.0, w - 8.0, 18.0];
            let how = Type::new(12.0, if on { 600 } else { 400 }).centered();
            pen.words(&cell.name, under, how, mood.ink(0.95))?;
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
            count,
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
                let top = y + 17.0 + side;
                // One line stays by its icon; two have the room.
                let one = pen.wide(&cell.name, Type::new(12.0, 400)) <= w - 12.0
                    || !cell.name.trim().contains([' ', '-']);
                let room = y + h - top - 4.0;
                // The first of two is where the one of the others is, also when
                // it was thought that there would be two and all of it fits.
                how.top = !one;
                let words = match one {
                    true => [x + 5.0, top, w - 10.0, 18.0_f32.min(room)],
                    false => [x + 5.0, top + 1.74, w - 10.0, room - 1.74],
                };
                pen.words(&cell.name, words, how, mood.ink(1.0))?;
                if *dots {
                    let dot = [x + w / 2.0 - 5.0, y + h - 4.0, 10.0, 3.0];
                    pen.plate(dot, Corner::Round(1.5), (mood.skin.mark, 1.0))?;
                }
            }
            if *count > 0 {
                let corner = if *beside {
                    [x + w - 10.0, y + h / 2.0 - 8.0]
                } else {
                    [x + (w + icon) / 2.0 + 7.0, y + 7.0]
                };
                let tint = (draw::RED, [255; 3]);
                draw::count_mark(pen, *count, corner, tint, mood.skin.fill.0)?;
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
        Look::Copied(one) => copied(pen, one, at, mood)?,
        Look::Widget(card) => {
            if card.variant == "solid" || cell.detail.is_empty() {
                draw::card_alone(pen, card, at, mood.skin, mood.find, mood.over)?;
            } else {
                // Its name goes in its own plate, over what it says.
                let round = Corner::Round(10.0);
                let fill = if mood.skin.dark {
                    mood.ink(if mood.over { 0.1 } else { 0.065 })
                } else {
                    ([255; 3], if mood.over { 0.74 } else { 0.56 })
                };
                pen.plate(at, round, fill)?;
                pen.line(at, round, 1.0, mood.ink(0.06))?;
                let mut bare = (**card).clone();
                bare.variant = "minimal".into();
                let inside = [x + 4.0, y + 22.0, w - 8.0, h - 28.0];
                draw::card_alone(pen, &bare, inside, mood.skin, mood.find, false)?;
                let name = [x + 11.0, y + 7.0, w - 22.0, 16.0];
                pen.words(&cell.detail, name, Type::new(12.0, 400), mood.ink(0.72))?;
                return ring(pen, at, mood);
            }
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
                    let caret = from + wide(&field.up_to_caret());
                    let place = [caret, y + 7.0, 1.2, h - 14.0];
                    pen.plate(place, Corner::Round(0.0), mood.ink(1.0))?;
                }
                Ok(())
            })?;
        }
        Look::Sample { style, fill, line } => {
            let box4 = [x, y, w, h - 20.0];
            let round = Corner::Round(6.0);
            stuff(pen, style, (*fill, *line), box4)?;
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
        Look::Side => {
            let mut how = Type::new(12.0, 400);
            how.align = Align::Right;
            pen.words(&cell.name, at, how, mood.ink(0.72))?;
        }
        Look::Chip(glyph) => {
            pen.plate(at, Corner::Round(9.0), mood.ink(0.12))?;
            pen.glyph(glyph, centered(at, w * 0.52), mood.ink(1.0))?;
        }
        Look::Dot => pen.plate(at, Corner::Round(w / 2.0), (mood.skin.mark, 1.0))?,
        Look::Veiled(glyph) => {
            let part = if mood.over { 0.82 } else { 0.55 };
            pen.plate(at, Corner::Round(8.0), ([0; 3], part))?;
            pen.glyph(glyph, centered(at, 13.0), ([255; 3], 1.0))?;
        }
        Look::Round(glyph, quiet) => {
            let side = if mood.pressed { w * 0.92 } else { w };
            let place = centered(at, side);
            let part = match (quiet, mood.over) {
                (true, false) => 0.0,
                (true, true) => 0.1,
                (false, false) => 0.09,
                (false, true) => 0.16,
            };
            pen.plate(place, Corner::Round(side / 2.0), mood.ink(part))?;
            let ink = mood.ink(if *quiet && !mood.over { 0.72 } else { 1.0 });
            pen.glyph(glyph, centered(at, side * 0.47), ink)?;
        }
        Look::Agent {
            glyph,
            colour,
            state,
        } => {
            // A dark colour is lifted where the card is dark.
            let ink = colour.map_or(mood.ink(1.0), |colour| {
                let lift = if mood.skin.dark { 0.3 } else { 0.0 };
                (crate::colour::mix(colour, [255; 3], lift), 1.0)
            });
            pen.glyph(glyph, [x, y + (h - 14.0) / 2.0, 14.0, 14.0], ink)?;
            let how = Type::new(12.0, 600);
            pen.words(&cell.name, [x + 21.0, y, w - 42.0, h], how, mood.ink(1.0))?;
            let dot = [x + w - 12.0, y + h / 2.0 - 3.5, 7.0, 7.0];
            let tint = match state {
                1 => ([232, 163, 23], 1.0),
                2 => mood.danger(),
                _ => (GREEN, 1.0),
            };
            pen.plate(dot, Corner::Round(3.5), tint)?;
        }
        Look::Grip(count) => {
            light(pen, at, CARD, mood)?;
            for dot in 0..6 {
                let (column, row) = ((dot % 2) as f32, (dot / 2) as f32);
                let place = [
                    x + 8.0 + column * 4.5,
                    y + h / 2.0 - 6.0 + row * 4.5,
                    2.5,
                    2.5,
                ];
                pen.plate(place, Corner::Round(1.25), mood.ink(0.5))?;
            }
            let how = Type::new(12.5, 600);
            pen.words(count, [x + 21.0, y, w - 21.0, h], how, mood.ink(0.86))?;
        }
        Look::Small(picture, stand) => {
            light(pen, at, CARD, mood)?;
            let side = if mood.over { 28.0 } else { 26.0 };
            face(pen, picture, stand, centered(at, side), mood)?;
        }
        Look::Sorted => {
            light(pen, at, PRESS, mood)?;
            let mark = [x + 4.0, y + (h - 18.0) / 2.0, 18.0, 18.0];
            pen.glyph("folder", mark, (mood.skin.mark, 1.0))?;
            let folds = cell.on.is_some();
            let end = if folds { 30.0 } else { 10.0 };
            let quiet = Type::new(12.0, 400);
            let long = pen.wide(&cell.detail, quiet) + 4.0;
            let name = [x + 30.0, y, w - 38.0 - end - long, h];
            pen.words(&cell.name, name, Type::new(13.5, 600), mood.ink(1.0))?;
            let count = [x + w - end - long, y, long, h];
            pen.words(&cell.detail, count, quiet, mood.ink(0.7))?;
            if let Some(open) = cell.on {
                let glyph = if open { "chevron-up" } else { "chevron-down" };
                let mark = [x + w - 22.0, y + (h - 12.0) / 2.0, 12.0, 12.0];
                pen.glyph(glyph, mark, mood.ink(0.7))?;
            }
        }
        Look::Sorts(picture, stand) => {
            light(pen, at, PRESS, mood)?;
            let place = [x + 4.0, y + (h - 20.0) / 2.0, 20.0, 20.0];
            let goes = cell.on == Some(true);
            if goes {
                face(pen, picture, stand, place, mood)?;
            } else {
                pen.glyph("file", centered(place, 16.0), mood.ink(0.35))?;
            }
            let ink = mood.ink(if goes { 1.0 } else { 0.45 });
            let words = [x + 32.0, y, w - 40.0, h];
            if cell.detail.is_empty() {
                pen.words(&cell.name, words, Type::new(12.5, 400), ink)?;
            } else {
                // What it will be called, over what it is called.
                let new = [words[0], y + 3.0, words[2], 17.0];
                pen.words(&cell.name, new, Type::new(12.5, 600), ink)?;
                let old = [words[0], y + 20.0, words[2], 15.0];
                let quiet = mood.ink(if goes { 0.65 } else { 0.4 });
                pen.words(&cell.detail, old, Type::new(11.0, 400), quiet)?;
            }
        }
        Look::Hit {
            face: icon,
            glyph,
            kind,
        } => {
            let first = cell.on == Some(true);
            if first || mood.over || mood.focus {
                pen.plate(at, Corner::Round(6.0), mood.ink(0.08))?;
            }
            let place = [x + 8.0, y + (h - 26.0) / 2.0, 26.0, 26.0];
            match (glyph, icon) {
                (Some(glyph), _) => {
                    pen.plate(place, Corner::Round(PRESS), mood.ink(0.08))?;
                    pen.glyph(glyph, centered(place, 15.0), mood.ink(0.9))?;
                }
                (None, Some((picture, stand))) => face(pen, picture, stand, place, mood)?,
                _ => {}
            }
            let says = first || mood.over || mood.focus;
            let end = if says {
                pen.wide(kind, Type::new(11.0, 400)) + 14.0
            } else {
                0.0
            };
            let words = [x + 46.0, y, w - 56.0 - end, h];
            let how = Type::new(14.0, 400);
            if cell.detail.is_empty() {
                pen.words(&cell.name, words, how, mood.ink(1.0))?;
            } else {
                pen.words(
                    &cell.name,
                    [words[0], y + 3.0, words[2], 19.0],
                    how,
                    mood.ink(1.0),
                )?;
                let below = [words[0], y + 21.0, words[2], 15.0];
                pen.words(&cell.detail, below, Type::new(11.0, 400), mood.ink(0.7))?;
            }
            if says {
                let mut how = Type::new(11.0, 400);
                how.align = Align::Right;
                pen.words(kind, [x + w - end - 10.0, y, end, h], how, mood.ink(0.72))?;
            }
        }
        Look::Answer(from, kind) => {
            pen.plate(at, Corner::Round(6.0), mood.ink(0.08))?;
            let quiet = Type::new(12.0, 400);
            let asked = pen.wide(from, quiet).min(w * 0.4);
            pen.words(from, [x + 12.0, y, asked + 2.0, h], quiet, mood.ink(0.72))?;
            let end = pen.wide(kind, Type::new(11.0, 400)) + 14.0;
            let place = [x + asked + 24.0, y, w - asked - end - 40.0, h];
            pen.words(
                &cell.name,
                place,
                Type::new(22.0, 600).display(),
                mood.ink(1.0),
            )?;
            let mut how = Type::new(11.0, 400);
            how.align = Align::Right;
            pen.words(kind, [x + w - end - 10.0, y, end, h], how, mood.ink(0.72))?;
        }
        Look::Plate => {
            let round = Corner::Round(CARD);
            let used = cell.act.is_some();
            let light = match (used && mood.pressed, used && mood.over) {
                (true, _) => 0.06,
                (_, true) => 0.09,
                _ => 0.04,
            };
            pen.plate(at, round, mood.ink(light))?;
            // Just used: it says so for a moment.
            let line = if cell.on == Some(true) {
                (mood.skin.mark, 1.0)
            } else {
                mood.ink(0.07)
            };
            pen.line(at, round, 1.0, line)?;
        }
        Look::Slide(part, muted) => {
            let track = [x, y + h / 2.0 - 2.0, w, 4.0];
            pen.plate(track, Corner::Round(2.0), mood.ink(0.2))?;
            let long = w * part.clamp(0.0, 1.0);
            let tint = if *muted {
                mood.ink(0.45)
            } else {
                (mood.skin.mark, 1.0)
            };
            if long > 0.5 {
                pen.plate([x, track[1], long, 4.0], Corner::Round(2.0), tint)?;
            }
            // As Windows' own: a ring with a point that grows under the hand.
            let knob = (x + long).clamp(x + 8.0, x + w - 8.0);
            let place = |side: f32| [knob - side / 2.0, y + h / 2.0 - side / 2.0, side, side];
            let ground = if mood.skin.dark { [69; 3] } else { [255; 3] };
            pen.plate(place(17.0), Corner::Round(8.5), (ground, 1.0))?;
            pen.line(place(17.0), Corner::Round(8.5), 1.0, mood.ink(0.16))?;
            let point = match (mood.pressed, mood.over) {
                (true, _) => 7.0,
                (_, true) => 11.0,
                _ => 9.0,
            };
            pen.plate(place(point), Corner::Round(point / 2.0), tint)?;
        }
        Look::Trace(points, tone) => {
            pen.area(points, at, (*tone, 0.18), (*tone, 1.0))?;
        }
        Look::Columns(parts) => {
            let step = w / parts.len().max(1) as f32;
            let wide = (step - 12.0).clamp(4.0, 26.0);
            for (nth, part) in parts.iter().enumerate() {
                let left = x + step * nth as f32 + (step - wide) / 2.0;
                let round = Corner::Round((wide / 4.0).min(5.0));
                pen.plate([left, y, wide, h], round, mood.ink(0.05))?;
                let tall = (h * part.clamp(0.0, 1.0)).max(if *part > 0.0 { 4.0 } else { 0.0 });
                let strong = if nth + 1 == parts.len() { 1.0 } else { 0.45 };
                if tall > 0.0 {
                    let place = [left, y + h - tall, wide, tall];
                    pen.plate(place, round, (mood.skin.accent, strong))?;
                }
            }
        }
        Look::Switch => switch(pen, cell.on == Some(true), at, mood)?,
        Look::Tick => {
            let round = Corner::Round(5.0);
            if cell.on == Some(true) {
                pen.plate(at, round, (mood.skin.accent, 1.0))?;
                pen.glyph("check", centered(at, w * 0.7), (mood.skin.on_accent, 1.0))?;
            } else {
                pen.plate(at, round, mood.ink(if mood.over { 0.1 } else { 0.04 }))?;
                pen.line(at, round, 1.0, mood.ink(0.5))?;
            }
        }
        Look::Step(nth, now) => {
            const ROUND: f32 = 24.0;
            let mark = [x, y + (h - ROUND) / 2.0, ROUND, ROUND];
            let round = Corner::Round(ROUND / 2.0);
            let done = cell.on == Some(true);
            let (fill, ink) = match (done, *now) {
                (true, _) => ((mood.skin.accent, 1.0), (mood.skin.on_accent, 1.0)),
                (_, true) => (mood.ink(0.95), (super::skin::text_on(mood.skin.ink), 1.0)),
                _ => (mood.ink(0.09), mood.ink(0.6)),
            };
            pen.plate(mark, round, fill)?;
            if done {
                pen.glyph("check", centered(mark, 14.0), ink)?;
            } else {
                pen.words(&nth.to_string(), mark, Type::new(12.0, 600).centered(), ink)?;
            }
            let says = [x + ROUND + 9.0, y, w - ROUND - 9.0, h];
            let how = Type::new(13.0, if *now { 600 } else { 400 });
            pen.words(
                &cell.name,
                says,
                how,
                mood.ink(if done || *now { 0.95 } else { 0.6 }),
            )?;
        }
        Look::Dial(part, runs) => {
            let middle = [x + w / 2.0, y + h / 2.0];
            let full = (mood.skin.mark, if *runs { 1.0 } else { 0.6 });
            pen.ring(middle, w / 2.0 - 5.0, 7.0, *part, [full, mood.ink(0.1)])?;
            pen.words(
                &cell.name,
                at,
                Type::new(27.0, 600).centered(),
                mood.ink(1.0),
            )?;
        }
        Look::Door(glyph) => {
            pen.plate(at, Corner::Round(CARD), mood.ink(0.05))?;
            light(pen, at, CARD, mood)?;
            let mark = [x + (w - 20.0) / 2.0, y + 13.0, 20.0, 20.0];
            pen.glyph(glyph, mark, (mood.skin.mark, 1.0))?;
            let mut how = Type::new(11.5, 400).centered();
            how.lines = 2;
            let words = [x + 4.0, y + 38.0, w - 8.0, h - 42.0];
            pen.words(&cell.name, words, how, mood.ink(0.95))?;
        }
        Look::Two => {
            light(pen, at, PRESS, mood)?;
            let room = w - 50.0;
            let mut name = [x + 12.0, y + 5.0, room, 18.0];
            if cell.detail.is_empty() {
                name = [x + 12.0, y, room, h];
            }
            pen.words(&cell.name, name, Type::new(13.0, 600), mood.ink(1.0))?;
            let sub = [x + 12.0, y + 23.0, room, 16.0];
            pen.words(&cell.detail, sub, Type::new(11.5, 400), mood.ink(0.7))?;
            if cell.on == Some(true) {
                let mark = [x + w - 28.0, y + (h - 14.0) / 2.0, 14.0, 14.0];
                pen.glyph("check", mark, (mood.skin.mark, 1.0))?;
            }
        }
        Look::Stage(sample) => match super::shows::now() {
            Some(super::shows::Seen::Way(seen)) => pen.inside(at, Corner::Round(CARD), |pen| {
                shown_moving(pen, sample, at, seen, mood)
            })?,
            Some(super::shows::Seen::Pointer(hand)) => {
                pen.inside(at, Corner::Round(CARD), |pen| {
                    shown_under(pen, sample, at, hand, mood)
                })?;
            }
            None => stage(pen, sample, at, false, mood)?,
        },
        Look::Carried(sample, part) => {
            pen.moved([x, y], *part, |pen| rank(pen, sample, &[], mood))?;
        }
        Look::Caption => {
            pen.plate(at, Corner::Round(h / 2.0), ([20; 3], 0.62))?;
            let how = Type::new(12.0, 600).centered();
            pen.words(&cell.name, at, how, ([255; 3], 1.0))?;
        }
        Look::Theme(sample, desk) => {
            let art = [x, y, w, h - 22.0];
            stage(pen, sample, art, false, mood)?;
            light(pen, art, CARD, mood)?;
            if *desk {
                let round = [x + 6.0, y + 6.0, 20.0, 20.0];
                pen.plate(round, Corner::Round(10.0), ([20; 3], 0.55))?;
                pen.glyph("image", centered(round, 11.0), ([255; 3], 1.0))?;
            }
            chosen_one(pen, cell, art, mood)?;
        }
        Look::New => {
            let art = [x, y, w, h - 22.0];
            pen.plate(art, Corner::Round(CARD), mood.ink(0.04))?;
            pen.dashes(art, CARD, 1.0, mood.ink(0.35))?;
            light(pen, art, CARD, mood)?;
            pen.glyph("plus", centered(art, 18.0), mood.ink(0.8))?;
            chosen_one(pen, cell, art, mood)?;
        }
        Look::Off => {
            let part = if mood.over || mood.focus { 0.85 } else { 0.55 };
            pen.plate(at, Corner::Round(h / 2.0), ([20; 3], part))?;
            pen.glyph("x", centered(at, 10.0), ([255; 3], 1.0))?;
        }
        Look::Stuff(sample) => {
            let round = Corner::Round(CARD);
            let on = cell.on == Some(true);
            pen.plate(at, round, mood.ink(0.03))?;
            light(pen, at, CARD, mood)?;
            stage(pen, sample, [x + 8.0, y + 8.0, w - 16.0, 68.0], true, mood)?;
            let (edge, ink) = if on {
                (2.0, (mood.skin.mark, 1.0))
            } else {
                (1.0, mood.ink(0.1))
            };
            pen.line(at, round, edge, ink)?;
            let name = [x + 12.0, y + 81.0, w - 44.0, 20.0];
            pen.words(&cell.name, name, Type::new(13.0, 600), mood.ink(1.0))?;
            if on {
                let mark = [x + w - 27.0, y + 84.0, 14.0, 14.0];
                pen.glyph("check", mark, (mood.skin.mark, 1.0))?;
            }
            let under = [x + 12.0, y + 102.0, w - 24.0, h - 110.0];
            pen.words(&cell.detail, under, many(11.5, h - 110.0), mood.ink(0.72))?;
        }
        Look::Line2 => {
            let round = Corner::Round(6.0);
            if cell.on == Some(true) {
                pen.plate(at, round, (mood.skin.mark, 0.2))?;
            }
            light(pen, at, 6.0, mood)?;
        }
        Look::Bench(bar) => {
            // It goes with the desktop under it, that is moved with the page.
            let bar = &[x + bar[0], y + bar[1], bar[2], bar[3]];
            desktop(pen, at, None, mood)?;
            let round = Corner::Round(15.0);
            match wall(mood, Seen::Frosted) {
                Some(picture) => pen.through(&picture, at, *bar, round)?,
                None => pen.plate(*bar, round, (dusk(mood), 1.0))?,
            }
            let (fill, part) = if mood.skin.dark {
                ([0x1c, 0x1f, 0x22], 0.8)
            } else {
                ([0xf6, 0xf5, 0xf3], 0.82)
            };
            pen.plate(*bar, round, (fill, part))?;
            pen.line(*bar, round, 1.0, mood.ink(0.13))?;
        }
        Look::Inked(glyph, colour, plate) => {
            let far = if mood.skin.dark { 0.42 } else { 0.3 };
            let tint = crate::colour::mix(*colour, mood.skin.ink, far);
            if *plate {
                // As the button at the other end.
                pen.plate(at, Corner::Round(PRESS), (*colour, 0.26))?;
            }
            let side = if *plate { w * 0.52 } else { w };
            pen.glyph(glyph, centered(at, side), (tint, 1.0))?;
        }
        Look::Tinted(glyph, colour) => {
            // As a widget stands on the dock: on a veil, not on a colour.
            let round = Corner::Soft(w * 0.3);
            let (fill, line) = if mood.skin.dark {
                (0.1, 0.09)
            } else {
                (0.62, 0.7)
            };
            pen.plate(at, round, ([255; 3], fill))?;
            pen.line(at, round, 1.0, ([255; 3], line))?;
            let tint = crate::colour::mix(*colour, mood.skin.ink, 0.22);
            pen.glyph(glyph, centered(at, w * 0.52), (tint, 1.0))?;
        }
        Look::Pin(line, lost) => {
            let on = cell.on == Some(true);
            if *line {
                let thin = [x + (w - 2.0) / 2.0, y + h * 0.2, 2.0, h * 0.6];
                let ink = if on {
                    (mood.skin.mark, 1.0)
                } else {
                    mood.ink(if mood.over || mood.focus { 0.75 } else { 0.28 })
                };
                pen.plate(thin, Corner::Round(1.0), ink)?;
            } else if mood.over && !on {
                let part = if mood.pressed { 0.2 } else { 0.12 };
                pen.plate(at, Corner::Round(9.0), ([255; 3], part))?;
            }
            if *lost {
                let dot = [x + w - 10.0, y, 10.0, 10.0];
                pen.plate(dot, Corner::Round(5.0), (DANGER, 1.0))?;
            }
            if on || mood.focus {
                let ring = [x - 3.0, y - 3.0, w + 6.0, h + 6.0];
                let ink = if on {
                    (mood.skin.mark, 1.0)
                } else {
                    mood.ink(0.9)
                };
                pen.line(ring, Corner::Round(11.0), 2.0, ink)?;
            }
        }
        Look::Goes(chip, goes) => {
            // It goes with the row, that is moved with the page.
            let chip = &[x + chip[0], y + chip[1], chip[2], chip[3]];
            let round = Corner::Round(CARD);
            pen.plate(at, round, mood.ink(0.04))?;
            pen.line(at, round, 1.0, mood.ink(0.07))?;
            light(pen, at, CARD, mood)?;
            let room = chip[0] - x - 62.0;
            let name = [x + 52.0, y + 8.0, room, 19.0];
            pen.words(&cell.name, name, Type::new(13.0, 600), mood.ink(1.0))?;
            let says = [x + 52.0, y + 27.0, room, 17.0];
            pen.words(&cell.detail, says, Type::new(11.5, 400), mood.ink(0.62))?;
            let small = Corner::Round(6.0);
            let part = if mood.over { 0.34 } else { 0.18 };
            pen.plate(*chip, small, (mood.skin.mark, part))?;
            pen.line(*chip, small, 1.0, (mood.skin.mark, 0.4))?;
            let [left, top, wide, tall] = *chip;
            let mark = [left + 9.0, top + (tall - 12.0) / 2.0, 12.0, 12.0];
            pen.glyph("plus", mark, mood.ink(0.9))?;
            let words = [left + 27.0, top, wide - 34.0, tall];
            pen.words(goes, words, Type::new(12.5, 600), mood.ink(0.95))?;
        }
        Look::Offer(open) => {
            let round = Corner::Round(CARD);
            pen.plate(at, round, mood.ink(0.04))?;
            pen.line(at, round, 1.0, mood.ink(0.07))?;
            light(pen, at, CARD, mood)?;
            let words = [x + 48.0, y, w - 84.0, h];
            pen.words(&cell.name, words, Type::new(13.0, 400), mood.ink(1.0))?;
            if *open {
                let dot = [x + 22.0, y + h - 6.0, 6.0, 3.0];
                pen.plate(dot, Corner::Round(1.5), (mood.skin.mark, 1.0))?;
            }
            let mark = [x + w - 28.0, y + (h - 14.0) / 2.0, 14.0, 14.0];
            pen.glyph("plus", mark, mood.ink(if mood.over { 1.0 } else { 0.55 }))?;
        }
        Look::Quick(glyph) => {
            let round = Corner::Round(CARD);
            let fill = if mood.skin.dark {
                ([255; 3], 0.045)
            } else {
                ([255; 3], 0.72)
            };
            pen.plate(at, round, fill)?;
            pen.line(at, round, 1.0, mood.ink(0.075))?;
            light(pen, at, CARD, mood)?;
            let mark = [x + 16.0, y + (h - 18.0) / 2.0, 18.0, 18.0];
            pen.glyph(glyph, mark, (mood.skin.mark, 1.0))?;
            let label = [x + 48.0, y + 10.0, w - 58.0, 17.0];
            pen.words(&cell.name, label, Type::new(12.0, 400), mood.ink(0.72))?;
            let value = [x + 48.0, y + 27.0, w - 58.0, 19.0];
            pen.words(&cell.detail, value, Type::new(13.5, 600), mood.ink(1.0))?;
        }
        Look::Bubble(mine) => {
            let fill = if *mine {
                (mood.skin.mark, 0.22)
            } else {
                mood.ink(0.07)
            };
            pen.plate(at, Corner::Round(16.0), fill)?;
        }
        Look::Capy(state) => {
            let grounds = (sky(mood), dusk(mood));
            pond(pen, at, *state, grounds)?;
            pen.line(at, Corner::Round(w.min(h) / 2.0), 1.0, mood.ink(0.1))?;
        }
        Look::Dots => {
            let (t, _) = capy::moment(capy::State::Thinks);
            for nth in 0..3 {
                let beat = (t * 5.2 - nth as f32 * 0.85).sin().max(0.0);
                let side = 7.0;
                let left = x + w / 2.0 - side * 1.5 - 5.0 + nth as f32 * (side + 5.0);
                let dot = [left, y + h / 2.0 - side / 2.0 - beat * 4.0, side, side];
                let ink = mood.ink(0.32 + 0.45 * beat);
                pen.plate(dot, Corner::Round(side / 2.0), ink)?;
            }
        }
        Look::Send(stops) => {
            let round = Corner::Round(w.min(h) / 2.0);
            let lit = cell.act.is_some();
            let fill = if lit {
                (mood.skin.accent, 1.0)
            } else {
                mood.ink(0.08)
            };
            pen.plate(at, round, fill)?;
            if lit && (mood.over || mood.pressed) {
                pen.plate(at, round, ([0; 3], if mood.pressed { 0.18 } else { 0.1 }))?;
            }
            if mood.focus {
                pen.line(at, round, 2.0, mood.ink(1.0))?;
            }
            let ink = if lit {
                (mood.skin.on_accent, 1.0)
            } else {
                mood.ink(0.45)
            };
            if *stops {
                pen.plate(centered(at, 12.0), Corner::Round(3.0), ink)?;
            } else {
                pen.glyph("send", centered(at, 16.0), ink)?;
            }
        }
        Look::Idea(glyph) => {
            let round = Corner::Round(12.0);
            pen.plate(at, round, mood.ink(0.045))?;
            light(pen, at, 12.0, mood)?;
            pen.line(at, round, 1.0, mood.ink(0.08))?;
            let mark = [x + 14.0, y + (h - 16.0) / 2.0, 16.0, 16.0];
            pen.glyph(glyph, mark, (mood.skin.mark, 1.0))?;
            let mut how = Type::new(13.0, 500);
            how.lines = 2;
            let place = [x + 42.0, y + 4.0, w - 54.0, h - 8.0];
            pen.words(&cell.name, place, how, mood.ink(0.95))?;
        }
        Look::Leaf => {
            let round = Corner::Round(CARD);
            let fill = if mood.skin.dark {
                ([255; 3], 0.045)
            } else {
                ([255; 3], 0.72)
            };
            pen.plate(at, round, fill)?;
            if cell.act.is_some() {
                light(pen, at, CARD, mood)?;
            }
            let line = if cell.on == Some(true) {
                (mood.skin.mark, 1.0)
            } else {
                mood.ink(0.075)
            };
            pen.line(at, round, 1.0, line)?;
        }
        Look::Paper => {
            let round = Corner::Round(RADIUS);
            pen.plate(at, round, mood.ink(if mood.focus { 0.035 } else { 0.05 }))?;
            pen.line(at, round, 1.0, mood.ink(0.08))?;
            let Some(field) = mood.field else {
                return Ok(());
            };
            let from = [x + PAPER, y + PAPER];
            let page = pen.page(&field.text(), NOTED, w - PAPER * 2.0)?;
            if field.is_empty() {
                let hint = pen.page(mood.hint, NOTED, w - PAPER * 2.0)?;
                pen.put_page(&hint, from, mood.ink(0.55))?;
            }
            let chosen = field.selection();
            if !chosen.is_empty() {
                for [left, top, wide, tall] in page.boxes(chosen) {
                    let place = [from[0] + left, from[1] + top, wide, tall];
                    pen.plate(place, Corner::Round(2.0), (mood.skin.accent, 0.45))?;
                }
            }
            pen.put_page(&page, from, mood.ink(1.0))?;
            if mood.focus && mood.caret {
                let [left, top, tall] = page.caret(field.caret());
                let place = [from[0] + left, from[1] + top, 1.2, tall];
                pen.plate(place, Corner::Round(0.0), mood.ink(1.0))?;
            }
        }
        Look::Bad => pen.words(&cell.name, at, Type::new(12.0, 600), mood.danger())?,
        Look::Strip(part, stops, now) => {
            let track = [x + 8.0, y + h / 2.0 - 7.0, w - 16.0, 14.0];
            pen.along(track, Corner::Round(PRESS), stops)?;
            let knob = track[0] + track[2] * part.clamp(0.0, 1.0);
            let side = if mood.over || mood.pressed {
                22.0
            } else {
                20.0
            };
            let place = [knob - side / 2.0, y + (h - side) / 2.0, side, side];
            pen.plate(place, Corner::Round(side / 2.0), ([255; 3], 1.0))?;
            pen.line(place, Corner::Round(side / 2.0), 1.0, ([0; 3], 0.25))?;
            let dot = centered(place, side - 7.0);
            pen.plate(dot, Corner::Round(dot[2] / 2.0), (*now, 1.0))?;
        }
        Look::Emblem(glyph, _) if glyph.starts_with("pulso-") => {
            pen.glyph(glyph, at, mood.ink(1.0))?
        }
        Look::Emblem(glyph, hue) => {
            let round = Corner::Round(11.0);
            pen.plate(at, round, (*hue, 1.0))?;
            if crate::colour::luminance(*hue) < 0.06 && mood.skin.dark {
                pen.line(at, round, 1.0, ([255; 3], 0.16))?; // black on black
            }
            pen.glyph_in(glyph, centered(at, w * 0.5), ([255; 3], 1.0))?;
        }
        Look::Nav(glyph, hue) => {
            let round = Corner::Round(6.0);
            let on = cell.on == Some(true);
            if on {
                pen.plate(at, round, mood.ink(0.075))?;
                let mark = [x, y + h / 2.0 - 8.0, 3.0, 16.0];
                pen.plate(mark, Corner::Round(1.5), (mood.skin.mark, 1.0))?;
            }
            light(pen, at, 6.0, mood)?;
            let side = (h - 2.0).min(22.0);
            let tile = [x + 11.0, y + (h - side) / 2.0, side, side];
            if glyph.starts_with("pulso-") {
                pen.glyph(glyph, tile, mood.ink(1.0))?;
            } else {
                pen.plate(tile, Corner::Round(6.0), (*hue, 1.0))?;
                pen.glyph(glyph, centered(tile, 13.0), ([255; 3], 1.0))?;
            }
            let words = [x + 43.0, y, w - 50.0, h];
            let weight = if on { 600 } else { 400 };
            pen.words(&cell.name, words, Type::new(13.5, weight), mood.ink(1.0))?;
        }
        Look::Card => {
            let round = Corner::Round(CARD);
            let fill = if mood.skin.dark {
                ([255; 3], 0.045)
            } else {
                ([255; 3], 0.72)
            };
            pen.plate(at, round, fill)?;
            pen.line(at, round, 1.0, mood.ink(0.075))?;
        }
        Look::Toggle(name) => {
            row_light(pen, at, mood)?;
            said(pen, cell, [x + 16.0, y, w - 88.0, h], *name, mood)?;
            let place = [x + w - 56.0, y + (h - 20.0) / 2.0, 40.0, 20.0];
            switch(pen, cell.on == Some(true), place, mood)?;
        }
        Look::Flag(glyph) => {
            let round = Corner::Round(PRESS);
            let on = cell.on == Some(true);
            if on {
                pen.plate(at, round, (mood.skin.mark, 0.16))?;
                pen.line(at, round, 1.0, (mood.skin.mark, 0.65))?;
            } else {
                pen.plate(at, round, mood.ink(0.04))?;
                pen.line(at, round, 1.0, mood.ink(0.08))?;
            }
            light(pen, at, PRESS, mood)?;
            let tint = if on {
                (mood.skin.mark, 1.0)
            } else {
                mood.ink(0.7)
            };
            pen.glyph(glyph, [x + 12.0, y + (h - 16.0) / 2.0, 16.0, 16.0], tint)?;
            let mut how = Type::new(12.5, 400);
            how.lines = 2;
            let words = [x + 37.0, y, w - 64.0, h];
            pen.words(&cell.name, words, how, mood.ink(1.0))?;
            if on {
                let mark = [x + w - 24.0, y + (h - 13.0) / 2.0, 13.0, 13.0];
                pen.glyph("check", mark, tint)?;
            }
        }
        Look::Tray => {
            pen.plate(at, Corner::Round(CARD), mood.ink(0.06))?;
            pen.line(at, Corner::Round(CARD), 1.0, mood.ink(0.06))?;
            if let Some([left, top, wide, tall]) = mood.slides {
                picked(pen, [x + left, y + top, wide, tall], mood)?;
            }
        }
        Look::Segment => {
            let on = cell.on == Some(true);
            if on {
                // On its way, the tray has it.
                if mood.turn >= 1.0 {
                    picked(pen, at, mood)?;
                }
            } else {
                light(pen, at, 6.0, mood)?;
            }
            let how = Type::new(12.5, if on { 600 } else { 400 }).centered();
            pen.words(&cell.name, at, how, mood.ink(if on { 1.0 } else { 0.8 }))?;
        }
        Look::Drop => {
            let round = Corner::Round(PRESS);
            pen.plate(at, round, mood.ink(0.07))?;
            pen.line(at, round, 1.0, mood.ink(0.08))?;
            light(pen, at, PRESS, mood)?;
            let words = [x + 12.0, y, w - 40.0, h];
            pen.words(&cell.name, words, Type::new(13.0, 400), mood.ink(1.0))?;
            let mark = [x + w - 24.0, y + (h - 12.0) / 2.0, 12.0, 12.0];
            pen.glyph("chevron-down", mark, mood.ink(0.7))?;
        }
        Look::Scene(scene) => {
            let round = Corner::Round(CARD);
            let on = cell.on == Some(true);
            pen.plate(at, round, mood.ink(0.03))?;
            light(pen, at, CARD, mood)?;
            desktop(pen, [x + 8.0, y + 8.0, w - 16.0, 78.0], Some(*scene), mood)?;
            let (edge, ink) = if on {
                (2.0, (mood.skin.mark, 1.0))
            } else {
                (1.0, mood.ink(0.1))
            };
            pen.line(at, round, edge, ink)?;
            let name = [x + 12.0, y + 92.0, w - 44.0, 20.0];
            pen.words(&cell.name, name, Type::new(13.0, 600), mood.ink(1.0))?;
            if on {
                let mark = [x + w - 27.0, y + 95.0, 14.0, 14.0];
                pen.glyph("check", mark, (mood.skin.mark, 1.0))?;
            }
            let under = [x + 12.0, y + 113.0, w - 24.0, h - 119.0];
            pen.words(&cell.detail, under, many(11.5, h - 119.0), mood.ink(0.72))?;
        }
        Look::Fold(_) | Look::Leads => {
            row_light(pen, at, mood)?;
            let name = if cell.detail.is_empty() {
                h - 24.0
            } else {
                19.0
            };
            said(pen, cell, [x + 16.0, y, w - 68.0, h], name, mood)?;
            // What is drawn ends where the buttons do: its box has air.
            let (glyph, air) = match &cell.look {
                Look::Fold(true) => ("chevron-up", 3.0),
                Look::Fold(false) => ("chevron-down", 3.0),
                _ => ("chevron-right", 5.0),
            };
            let mark = [x + w - 30.0 + air, y + (h - 14.0) / 2.0, 14.0, 14.0];
            pen.glyph(glyph, mark, mood.ink(0.7))?;
        }
        Look::Pick => {
            light(pen, at, 6.0, mood)?;
            let words = [x + 38.0, y, w - 76.0, h];
            pen.words(&cell.name, words, Type::new(13.0, 400), mood.ink(1.0))?;
            let mark = [x + w - 26.0, y + (h - 13.0) / 2.0, 13.0, 13.0];
            pen.glyph("plus", mark, mood.ink(if mood.over { 1.0 } else { 0.6 }))?;
        }
        Look::Told(tone) => {
            let (glyph, tint) = match tone {
                1 => ("check", [52, 168, 83]),
                2 => ("alert", [222, 152, 24]),
                3 => ("x", DANGER),
                _ => ("info", mood.skin.mark),
            };
            let round = Corner::Round(CARD);
            pen.plate(at, round, (tint, if mood.skin.dark { 0.16 } else { 0.12 }))?;
            pen.line(at, round, 1.0, (tint, 0.35))?;
            let mark = [x + 14.0, y + (h - 16.0) / 2.0, 16.0, 16.0];
            pen.glyph(glyph, mark, (tint, 1.0))?;
        }
        Look::Shut(text) => {
            let round = Corner::Round(RADIUS);
            pen.plate(at, round, mood.ink(if mood.over { 0.1 } else { 0.07 }))?;
            pen.line(at, round, 1.0, mood.ink(0.1))?;
            let (says, ink) = match text.as_str() {
                "" => (cell.name.as_str(), mood.ink(0.6)),
                text => (text, mood.ink(1.0)),
            };
            pen.words(says, [x + 10.0, y, w - 20.0, h], WRITTEN, ink)?;
        }
        Look::Keys => {
            let round = Corner::Round(PRESS);
            let on = cell.on == Some(true);
            pen.plate(at, round, mood.ink(0.07))?;
            light(pen, at, PRESS, mood)?;
            let (edge, ink) = if on {
                (2.0, (mood.skin.mark, 1.0))
            } else {
                (1.0, mood.ink(0.1))
            };
            pen.line(at, round, edge, ink)?;
            let how = Type::new(13.0, if on { 400 } else { 600 }).centered();
            pen.words(&cell.name, at, how, mood.ink(if on { 0.75 } else { 1.0 }))?;
        }
        Look::Screen => desktop(pen, at, None, mood)?,
        Look::Happens(window, stands) => {
            desktop(pen, at, None, mood)?;
            pen.inside(at, Corner::Round(CARD), |pen| {
                happens(pen, at, *window, *stands, mood)
            })?;
        }
        Look::Sky(kind) => {
            let svg = super::sky_art::sky(kind, mood.skin.dark);
            pen.svg(&svg, centered(at, w.min(h)), 1.0)?;
        }
        Look::Range([from, to]) => {
            let round = Corner::Round(h / 2.0);
            pen.plate(at, round, mood.ink(0.1))?;
            let long = ((to - from) * w).max(h);
            let left = (x + from * w).min(x + w - long);
            // As warm as each end is: from a cold blue to the yellow of the sun.
            let tone = |part: f32| crate::colour::mix([75, 155, 236], [255, 198, 74], part);
            let many = (long / 3.0).ceil().max(1.0) as usize;
            pen.inside([left, y, long, h], round, |pen| {
                for nth in 0..many {
                    let part = from + (to - from) * nth as f32 / many as f32;
                    let step = long / many as f32;
                    let place = [left + nth as f32 * step, y, step + 0.6, h];
                    pen.plate(place, Corner::Round(0.0), (tone(part), 1.0))?;
                }
                Ok(())
            })?;
        }
        Look::Hued(colour) => {
            pen.plate(at, Corner::Round(w.min(h) / 2.0), (*colour, 1.0))?;
        }
        Look::Says(said, scene) => {
            desktop(pen, at, None, mood)?;
            pen.inside(at, Corner::Round(CARD), |pen| {
                says(pen, at, said.as_ref(), *scene, mood)
            })?;
        }
        Look::Spot(along) => {
            let on = cell.on == Some(true);
            if !on && !mood.over && !mood.focus {
                // Where it could go is only hinted.
                let dot = centered(at, 5.0);
                pen.plate(dot, Corner::Round(2.5), ([255; 3], 0.45))?;
                return Ok(());
            }
            let (long, thick) = (92.0_f32, 17.0);
            let place = if *along {
                [
                    x + w / 2.0 - long.min(w) / 2.0,
                    y + (h - thick) / 2.0,
                    long.min(w),
                    thick,
                ]
            } else {
                [
                    x + (w - thick) / 2.0,
                    y + h / 2.0 - (h - 4.0) / 2.0,
                    thick,
                    h - 4.0,
                ]
            };
            little_dock(pen, place, if on { 1.0 } else { 0.45 }, mood)?;
        }
        Look::Logo(name) => pen.glyph(name, at, mood.ink(1.0))?,
        Look::Pond => pen.pond(at, CARD, mood.skin.dark)?,
        Look::Held => {
            let round = Corner::Round(CARD);
            pen.plate(at, round, mood.ink(0.045))?;
            pen.line(at, round, 1.0, mood.ink(0.08))?;
        }
        Look::Lost => {
            let how = Type::new(11.5, 600).centered();
            pen.words(&cell.name, at, how, mood.danger())?;
        }
        Look::Play(glyph) => {
            let side = if mood.pressed { w * 0.94 } else { w };
            let place = centered(at, side);
            pen.plate(place, Corner::Round(side / 2.0), (mood.skin.accent, 1.0))?;
            if mood.over {
                let light = ([255; 3], 0.12);
                pen.plate(place, Corner::Round(side / 2.0), light)?;
            }
            pen.glyph(glyph, centered(at, side * 0.42), (mood.skin.on_accent, 1.0))?;
        }
        Look::Day { today, rings } => {
            let ink = if *today {
                let place = centered(at, h);
                pen.plate(place, Corner::Round(h / 2.0), (mood.skin.accent, 1.0))?;
                (mood.skin.on_accent, 1.0)
            } else {
                mood.ink(1.0)
            };
            let weight = if *today { 600 } else { 400 };
            pen.words(&cell.name, at, Type::new(12.0, weight).centered(), ink)?;
            if *rings {
                let dot = [x + w / 2.0 - 2.0, y + h - 7.0, 4.0, 4.0];
                let ink = if *today { ink } else { (mood.skin.mark, 1.0) };
                pen.plate(dot, Corner::Round(2.0), ink)?;
            }
        }
        Look::Place(glyph) => {
            let on = cell.on == Some(true);
            let round = Corner::Round(16.0);
            let fill = if on {
                (mood.skin.accent, 1.0)
            } else {
                mood.ink(0.06)
            };
            let ink = if on {
                (mood.skin.on_accent, 1.0)
            } else {
                mood.ink(0.86)
            };
            pen.plate(at, round, fill)?;
            let wide = pen.wide(&cell.name, Type::new(13.0, 600)).min(w - 44.0);
            let from = x + (w - wide - 24.0) / 2.0;
            pen.glyph(glyph, [from, y + (h - 16.0) / 2.0, 16.0, 16.0], ink)?;
            let words = [from + 24.0, y, wide + 2.0, h];
            pen.words(&cell.name, words, Type::new(13.0, 600), ink)?;
        }
        Look::Bar(part, colour) => {
            let tall = if mood.over || mood.pressed { 5.0 } else { 3.5 };
            let track = [x, y + (h - tall) / 2.0, w, tall];
            pen.plate(track, Corner::Round(tall / 2.0), mood.ink(0.16))?;
            let full = [x, track[1], w * part.clamp(0.0, 1.0), tall];
            if full[2] > 0.5 {
                let song = cell.act.is_some();
                let plain = if song {
                    mood.ink(0.72).0
                } else {
                    mood.skin.mark
                };
                let tint = colour.unwrap_or(plain);
                pen.plate(full, Corner::Round(tall / 2.0), (tint, 1.0))?;
            }
            if mood.over && cell.act.is_some() {
                let knob = [x + full[2] - 5.0, y + h / 2.0 - 5.0, 10.0, 10.0];
                pen.plate(knob, Corner::Round(5.0), mood.ink(1.0))?;
            }
        }
        Look::Cover(picture) => {
            let own = super::corners::inside(super::panel::ROUND, 14.0, w);
            let round = Corner::Soft(own);
            match picture.as_ref().and_then(|picture| (mood.find)(picture)) {
                Some(pixels) => pen.cover(&pixels, at, round)?,
                None => {
                    pen.plate(at, round, mood.ink(0.08))?;
                    pen.glyph("music", centered(at, w * 0.5), mood.ink(0.7))?;
                }
            }
        }
    }
    if !cell.writes() {
        ring(pen, at, mood)?;
    }
    Ok(())
}

/// The keyboard is on it.
fn ring(pen: &Pen, [x, y, w, h]: Box4, mood: &Mood) -> Result<()> {
    if mood.focus {
        let ring = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
        pen.line(ring, Corner::Round(RADIUS), 2.0, mood.ink(0.92))?;
    }
    Ok(())
}
