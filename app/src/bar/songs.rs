//! What plays, on the dock. Its cover fills the end of the card, gives it its
//! colour and is its button: there is no round thing over it.
use super::cards::{Body, Card};
use super::draw::{centered, ink_on_veil, Look};
use super::paint::{Corner, Pen, Pixels, Type};
use super::sheet::Box4;
use super::skin::Tint;
use super::tiles::Picture;
use crate::colour::Rgb;
use std::cell::RefCell;
use std::rc::Rc;
use windows::core::Result;

const WHITE: Rgb = [255; 3];

/// The way back and the way on, the last one first, by the size of the bar.
const WAYS: [&str; 2] = ["next", "prev"];
const KEY: f32 = 0.38;
/// Between the song and what is at the end, so that they never touch.
const APART: f32 = 0.16;
/// Less than this, by the size of the bar, says nothing of a song.
const SONG: f32 = 0.9;

/// Where the bars that dance are, and how high at the most.
pub(super) const BARS: usize = 5;
pub(super) const BAR: [f32; 2] = [0.05, 0.4];
const STEP: f32 = 0.085;

/// The cover: a square at the end of the card, from edge to edge.
fn face([x, y, w, _]: Box4, size: f32) -> Box4 {
    [x, y, size.min(w), size]
}

/// What can be pressed: all of its cover, and what is at the other end when it
/// fits (`near`: the pointer is there, or they are always seen).
pub(super) fn buttons(at: Box4, size: f32, near: bool) -> Vec<(&'static str, Box4)> {
    let mut all = vec![("toggle", face(at, size))];
    let side = size * KEY;
    if !near || at[2] < size * (1.0 + 2.0 * KEY + 0.2) {
        return all;
    }
    let mut right = at[0] + at[2] - size * 0.1;
    for way in WAYS {
        right -= side;
        all.push((way, [right, at[1] + (size - side) / 2.0, side, side]));
    }
    all
}

/// Where the first of the bars begins, from the corner of the tile.
pub(super) fn dances_at(at: Box4, size: f32) -> [f32; 2] {
    let long = STEP * size * (BARS - 1) as f32 + BAR[0] * size;
    [at[0] + at[2] - size * 0.2 - long, at[1] + size / 2.0]
}
pub(super) fn step(size: f32) -> f32 {
    STEP * size
}

/// It is wide enough for more than its cover, and it plays.
pub(super) fn dances(card: &Card, wide: f32, size: f32) -> bool {
    let plays = matches!(card.body, Body::Player { playing: true, .. });
    plays && card.form != "buttons" && wide > size * 2.4
}

thread_local! {
    /// The colour of the cover that is on: it is worked out once.
    static COLOUR: RefCell<Option<(String, Rgb)>> = const { RefCell::new(None) };
}
fn colour_of(id: &str, cover: &Pixels) -> Rgb {
    COLOUR.with_borrow_mut(|kept| {
        if let Some((_, colour)) = kept.as_ref().filter(|(own, _)| own == id) {
            return *colour;
        }
        let colour = cover.colour();
        *kept = Some((id.to_string(), colour));
        colour
    })
}
/// The one that is on, or that of the widget.
fn colour(card: &Card, look: &Look) -> Rgb {
    let Body::Player { art_id, .. } = &card.body else {
        return card.tint;
    };
    let cover = cover(art_id, look);
    cover.map_or(card.tint, |cover| colour_of(art_id, &cover))
}
fn cover(id: &str, look: &Look) -> Option<Rc<Pixels>> {
    let picture = Picture::Data(format!("art:{id}"));
    (!id.is_empty()).then(|| (look.find)(&picture)).flatten()
}
/// The bars wear it too, as it is read on the card.
pub(super) fn bars_ink(card: &Card, look: &Look) -> Rgb {
    ink_on_veil(colour(card, look), look.skin.dark)
}

/// The inks of the card it is on.
pub(super) struct Inks {
    pub ink: Rgb,
    pub quiet: Tint,
    pub track: Tint,
    pub mark: Tint,
    /// It has a colour that was chosen for it: the cover does not change it.
    pub solid: bool,
    pub corner: f32,
}

pub(super) fn player(pen: &Pen, card: &Card, at: Box4, look: &Look, inks: &Inks) -> Result<()> {
    let Body::Player {
        title,
        artist,
        playing,
        art_id,
        ..
    } = &card.body
    else {
        return Ok(());
    };
    let size = look.size;
    let [x, y, w, h] = at;
    let small = w < size * 1.5;
    let box4 = face(at, size);
    let shows = look.over || card.form == "buttons";
    let tint = colour(card, look);
    pen.inside(at, Corner::Soft(inks.corner), |pen| {
        if !inks.solid && !small {
            // Its colour goes along the card, and fades.
            let much = if look.skin.dark { 0.4 } else { 0.34 };
            pen.washed(at, (tint, much), [size * 0.6, w * 0.82])?;
        }
        let press = shows || !playing;
        match (cover(art_id, look), &card.player) {
            (Some(pixels), _) => pen.cover(&pixels, box4, Corner::Round(0.0))?,
            (None, player) => {
                pen.plate(box4, Corner::Round(0.0), (tint, 0.9))?;
                let icon = player.as_ref().and_then(|path| (look.find)(path));
                match icon {
                    // With nothing to cover there is only what pressing it does.
                    _ if press => {}
                    Some(icon) => pen.icon(&icon, centered(box4, size * 0.62), false)?,
                    None => pen.glyph("music", centered(box4, size * 0.42), (WHITE, 1.0))?,
                }
            }
        }
        // It says what pressing it does: near, and while nothing sounds.
        if press {
            pen.plate(box4, Corner::Round(0.0), ([0; 3], 0.42))?;
            let glyph = if *playing {
                "media:pause"
            } else {
                "media:play"
            };
            pen.glyph(glyph, centered(box4, size * 0.38), (WHITE, 1.0))?;
        }
        if let Some(part) = card.part.filter(|_| card.form != "track" && !small) {
            let thick = (size * 0.05).max(2.0);
            let line = [x, y + h - thick, w, thick];
            pen.plate(line, Corner::Round(0.0), inks.track)?;
            pen.plate([x, line[1], w * part, thick], Corner::Round(0.0), inks.mark)?;
        }
        Ok(())
    })?;
    if small {
        return Ok(());
    }
    // A hair of light between the cover and the rest.
    let hair = [box4[0] + box4[2], y, 1.0, h];
    pen.plate(hair, Corner::Round(0.0), ([0; 3], 0.16))?;

    let all = buttons(at, size, shows);
    let mut until = x + w - size * APART;
    for (what, place) in &all[1..] {
        let glyph = if *what == "next" {
            "media:next"
        } else {
            "media:prev"
        };
        pen.glyph(glyph, centered(*place, size * 0.27), (inks.ink, 0.92))?;
        until = until.min(place[0] - size * 0.1);
    }
    if all.len() == 1 && dances(card, w, size) {
        let [from, middle] = dances_at(at, size);
        until = from - size * APART;
        if look.still {
            // Somewhere nothing moves: as they are at a moment.
            for (nth, tall) in [0.4, 0.75, 1.0, 0.6, 0.85].into_iter().enumerate() {
                let tall = tall * BAR[1] * size;
                let left = from + nth as f32 * step(size);
                let bar = [left, middle - tall / 2.0, BAR[0] * size, tall];
                pen.plate(
                    bar,
                    Corner::Round(bar[2] / 2.0),
                    (bars_ink(card, look), 1.0),
                )?;
            }
        }
    }
    let left = box4[0] + box4[2] + size * 0.2;
    let wide = until - left;
    if wide < size * SONG {
        return Ok(());
    }
    let (first, second) = (size * 0.36, size * 0.28);
    let top = y + (h - first - second) / 2.0 - size * 0.02;
    let how = Type::new(size * 0.27, 650);
    pen.fading(title, [left, top, wide, first], how, (inks.ink, 1.0))?;
    let how = Type::new((size * 0.21).max(9.6), 500);
    let under = [left, top + first, wide, second];
    match (card.form, card.part, &card.times) {
        ("track", Some(part), Some([gone, whole])) => {
            // Where it is, between what is gone and all of it.
            let [a, b] = [gone, whole].map(|text| pen.wide(text, how).ceil() + 1.0);
            let gap = size * 0.12;
            let long = wide - a - b - gap * 2.0;
            if long < size * 0.5 {
                let both = format!("{gone} / {whole}");
                return pen.fading(&both, under, how, inks.quiet);
            }
            pen.words(gone, under, how, inks.quiet)?;
            let end = [left + wide - b, under[1], b, second];
            pen.words(whole, end, how, inks.quiet)?;
            let thick = (size * 0.075).max(3.0);
            let middle = under[1] + (second - thick) / 2.0;
            let bar = [left + a + gap, middle, long, thick];
            let round = Corner::Round(thick / 2.0);
            pen.plate(bar, round, inks.track)?;
            let full = [bar[0], bar[1], (long * part).max(thick), thick];
            pen.plate(full, round, inks.mark)
        }
        _ => pen.fading(artist, under, how, inks.quiet),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_pressed_never_touches_the_cover_nor_leaves_the_card() {
        for (long, size) in [(156.0, 48.0), (96.0, 32.0), (330.0, 48.0), (250.0, 80.0)] {
            let at = [10.0, 0.0, long, size];
            let all = buttons(at, size, true);
            assert_eq!(all[0], ("toggle", [10.0, 0.0, size, size]));
            for (_, [x, _, w, _]) in &all[1..] {
                assert!(*x >= 10.0 + size && x + w <= 10.0 + long, "{long} {size}");
            }
            assert_eq!(buttons(at, size, false).len(), 1);
        }
        // With one icon of room there is only its cover.
        assert_eq!(buttons([0.0, 0.0, 48.0, 48.0], 48.0, true).len(), 1);
    }
}
