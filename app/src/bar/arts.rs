//! How each shape of a widget is painted (`forms.rs`). The card is quiet; the
//! colour is in what it tells.
use super::draw::{centered, Look};
use super::forms::Art;
use super::paint::{Corner, Pen, Type};
use super::sheet::Box4;
use super::skin::Tint;
use super::sky_art;
use crate::colour::Rgb;
use windows::core::Result;

/// The inks of the card it is on.
pub(super) struct Inks {
    pub ink: Tint,
    pub quiet: Tint,
    pub track: Tint,
    /// A solid card: what is a colour elsewhere is white on it.
    pub solid: bool,
    pub corner: f32,
}
impl Inks {
    fn tint(&self, colour: Rgb) -> Tint {
        (if self.solid { [255; 3] } else { colour }, self.ink.1)
    }
}

/// As large as it fits, and not under three quarters: then its end is cut.
fn fitted(pen: &Pen, text: &str, mut how: Type, room: f32) -> Type {
    let long = pen.wide(text, how);
    if long > room && long > 0.0 {
        how.size *= (room / long).max(0.75);
    }
    how
}

/// A figure over a quieter line, from the left.
fn two(
    pen: &Pen,
    [value, label]: [&str; 2],
    [x, y, w, h]: Box4,
    size: f32,
    inks: &Inks,
) -> Result<()> {
    let large = Type::new(size * 0.37, 700).display();
    let large = fitted(pen, value, large, w);
    let small = Type::new((size * 0.215).max(9.6), 500);
    if label.is_empty() {
        return pen.words(value, [x, y, w, h], large, inks.ink);
    }
    let small = fitted(pen, label, small, w);
    let (first, second) = (size * 0.42, small.size * 1.3);
    let top = y + (h - first - second) / 2.0;
    pen.words(value, [x, top, w, first], large, inks.ink)?;
    pen.words(label, [x, top + first, w, second], small, inks.quiet)
}

/// A text and what is said of it: both are read, and none is a figure.
fn lines(
    pen: &Pen,
    [text, says]: [&str; 2],
    [x, y, w, h]: Box4,
    size: f32,
    inks: &Inks,
) -> Result<()> {
    let large = Type::new(size * 0.27, 600);
    let large = fitted(pen, text, large, w);
    let small = Type::new((size * 0.215).max(9.6), 500);
    let small = fitted(pen, says, small, w);
    if says.is_empty() {
        return pen.words(text, [x, y, w, h], large, inks.ink);
    }
    let (first, second) = (size * 0.35, size * 0.29);
    let top = y + (h - first - second) / 2.0;
    pen.words(text, [x, top, w, first], large, inks.ink)?;
    pen.words(says, [x, top + first, w, second], small, inks.quiet)
}

fn sky(pen: &Pen, kind: &str, at: Box4, look: &Look) -> Result<()> {
    pen.svg(&sky_art::sky(kind, look.skin.dark), at, 1.0)
}

fn hoop(pen: &Pen, ring: &super::cards::Ring, at: Box4, size: f32, inks: &Inks) -> Result<()> {
    let side = at[2].min(at[3]);
    let center = [at[0] + at[2] / 2.0, at[1] + at[3] / 2.0];
    let full = inks.tint(ring.tint);
    let thick = side * 0.095;
    let radius = side / 2.0 - thick / 2.0;
    pen.ring(center, radius, thick, ring.part, [full, inks.track])?;
    let ink = inks.tint(ring.glyph_tint.unwrap_or(ring.tint));
    if ring.text.is_empty() {
        return pen.glyph(&ring.glyph, centered(at, side * 0.46), inks.ink);
    }
    if ring.glyph.is_empty() {
        let how = Type::new(size * 0.27, 700).display().centered();
        let how = fitted(pen, &ring.text, how, side * 0.66);
        return pen.words(&ring.text, at, how, inks.ink);
    }
    let mark = side * 0.27;
    let top = center[1] - side * 0.3;
    let place = [center[0] - mark / 2.0, top, mark, mark];
    pen.glyph(&ring.glyph, place, ink)?;
    let how = Type::new(side * 0.29, 700).display().centered();
    let how = fitted(pen, &ring.text, how, side * 0.62);
    let text = [at[0], top + mark, at[2], side * 0.36];
    pen.words(&ring.text, text, how, inks.ink)
}

/// How far the edge of the card is filled, from the middle of its top.
fn edge(pen: &Pen, at: Box4, corner: f32, part: f32, tint: Tint) -> Result<()> {
    let [_, _, w, h] = at;
    let r = corner.min(h / 2.0) - 1.0;
    let (w, h) = (w - 2.0, h - 2.0);
    let long = 2.0 * (w - 2.0 * r) + 2.0 * (h - 2.0 * r) + std::f32::consts::TAU * r;
    let line = |width: f32| {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M{m} 1H{a}A{r} {r} 0 0 1 {e} {t}V{b}A{r} {r} 0 0 1 {a} {f}H{l}A{r} {r} 0 0 1 1 {b}V{t}A{r} {r} 0 0 1 {l} 1Z\" fill=\"none\" stroke=\"{c}\" stroke-width=\"2\" stroke-dasharray=\"{width} {long}\"/></svg>",
            m = 1.0 + w / 2.0,
            a = 1.0 + w - r,
            e = 1.0 + w,
            t = 1.0 + r,
            b = 1.0 + h - r,
            f = 1.0 + h,
            l = 1.0 + r,
            c = crate::colour::hex(tint.0),
        )
    };
    pen.svg(&line(long * part.clamp(0.0, 1.0)), at, tint.1)
}

/// A button that is always there.
fn button(pen: &Pen, glyph: &str, at: Box4, look: &Look) -> Result<()> {
    // A key: it has an edge, light on it, and it stands on the card.
    let radius = at[3] * 0.32;
    pen.shadow(at, radius, [1.0, 1.5], ([0; 3], 0.3))?;
    pen.plate(at, Corner::Round(radius), (look.skin.accent, 1.0))?;
    pen.polish(at, radius, look.skin)?;
    let ink = (look.skin.on_accent, 1.0);
    pen.glyph(glyph, centered(at, at[3] * 0.44), ink)
}

pub(super) fn art(pen: &Pen, art: &Art, at: Box4, look: &Look, inks: &Inks) -> Result<()> {
    let size = look.size;
    let [x, y, w, h] = at;
    let pad = size * 0.24;
    let end = x + w - pad;
    // With a sky or a sign, what is written goes after it.
    let after = |side: f32| [x + pad + side + size * 0.16, y];
    match art {
        Art::Dial { minutes, night } => {
            let place = centered(at, size * 0.86);
            pen.svg(
                &sky_art::dial(*minutes, *night, look.skin.accent),
                place,
                1.0,
            )
        }
        Art::Alone(value) if w < size * 1.5 && value.contains(' ') => {
            // "10:41 PM" in the width of an icon: the half of the day goes below.
            let (time, half) = value.split_once(' ').unwrap_or((value, ""));
            let mut how = Type::new(size * 0.36, 700).display().centered();
            let (room, long) = (w - size * 0.16, pen.wide(time, how));
            if long > room {
                how.size *= room / long;
            }
            let (first, second) = (size * 0.36, size * 0.24);
            let top = y + (h - first - second) / 2.0;
            pen.words(time, [x, top, w, first], how, inks.ink)?;
            let how = Type::new(size * 0.19, 600).centered();
            pen.words(half, [x, top + first, w, second], how, inks.quiet)
        }
        Art::Alone(value) => {
            let how = Type::new(size * 0.44, 700).display().centered();
            let room = w - size * 0.2;
            let mut how = how;
            let long = pen.wide(value, how);
            if long > room {
                how.size *= room / long;
            }
            pen.words(value, at, how, inks.ink)
        }
        Art::Two {
            value,
            label,
            aside,
        } => {
            // A glyph goes before; the sky and its degrees, after.
            let (mut from, mut to) = (x + pad, end);
            match aside {
                Some(("", glyph)) => {
                    let side = size * 0.42;
                    let place = [from, y + (h - side) / 2.0, side, side];
                    pen.glyph(glyph, place, inks.ink)?;
                    from += side + size * 0.2;
                }
                Some((sort, warm)) => {
                    let how = Type::new(size * 0.32, 700).display();
                    let long = pen.wide(warm, how).ceil() + 2.0;
                    to -= long;
                    pen.words(warm, [to, y, long, h], how, inks.ink)?;
                    let side = size * 0.56;
                    to -= side + size * 0.08;
                    sky(pen, sort, [to, y + (h - side) / 2.0, side, side], look)?;
                    to -= size * 0.12;
                }
                None => {}
            }
            two(pen, [value, label], [from, y, to - from, h], size, inks)
        }
        Art::Leaf { top, day } => {
            let how = Type::new(size * 0.2, 700).centered();
            let tint = inks.tint(look.skin.mark);
            pen.words(top, [x, y + size * 0.13, w, size * 0.26], how, tint)?;
            let how = Type::new(size * 0.46, 700).display().centered();
            let place = [x, y + size * 0.36, w, size * 0.5];
            pen.words(&day.to_string(), place, how, inks.ink)
        }
        Art::Hoop(ring) => hoop(pen, ring, centered(at, size * 0.82), size, inks),
        Art::Hoops(rings) => {
            let side = size * 0.8;
            let many = rings.len().max(1) as f32;
            let gap = ((w - side * many) / (many + 1.0)).max(1.0);
            for (nth, ring) in rings.iter().enumerate() {
                let left = x + gap + nth as f32 * (side + gap);
                let place = [left, y + (h - side) / 2.0, side, side];
                hoop(pen, ring, place, size, inks)?;
            }
            Ok(())
        }
        Art::Edge {
            part,
            tint,
            value,
            label,
            glyph,
        } => {
            edge(pen, at, inks.corner, *part, inks.tint(*tint))?;
            let side = size * 0.3;
            let place = [end - side, y + (h - side) / 2.0, side, side];
            pen.glyph(glyph, place, inks.quiet)?;
            let room = [x + pad, y, w - pad * 2.0 - side - size * 0.1, h];
            two(pen, [value, label], room, size, inks)
        }
        Art::Go {
            value,
            label,
            glyph,
        } => {
            let [left, top, side, _] = super::cards::go_button(w, size);
            let place = [x + left, y + top, side, side];
            button(pen, glyph, place, look)?;
            let mut until = place[0];
            if let Some([left, top, long, side]) =
                super::cards::go_five(w, size).filter(|_| look.over)
            {
                let place = [x + left, y + top, long, side];
                pen.plate(place, Corner::Round(side * 0.3), inks.track)?;
                let how = Type::new(side * 0.44, 700).centered();
                pen.words("+5", place, how, inks.ink)?;
                until = place[0];
            }
            let room = [x + pad, y, until - x - pad - size * 0.08, h];
            two(pen, [value, label], room, size, inks)
        }
        Art::Sky {
            glyph,
            degrees,
            says,
        } if w < size * 1.5 => {
            let _ = says;
            let side = size * 0.56;
            let place = [x + (w - side) / 2.0, y + size * 0.06, side, side];
            sky(pen, glyph, place, look)?;
            let how = Type::new(size * 0.27, 700).display().centered();
            pen.words(degrees, [x, y + size * 0.56, w, size * 0.36], how, inks.ink)
        }
        Art::Sky {
            glyph,
            degrees,
            says,
        } => {
            let side = size * 0.66;
            if says.is_empty() {
                let how = Type::new(size * 0.42, 700).display();
                let long = pen.wide(degrees, how).ceil() + 2.0;
                let from = x + (w - side - long - size * 0.14).max(0.0) / 2.0;
                sky(pen, glyph, [from, y + (h - side) / 2.0, side, side], look)?;
                let left = from + side + size * 0.14;
                return pen.words(degrees, [left, y, x + w - left, h], how, inks.ink);
            }
            sky(
                pen,
                glyph,
                [x + pad, y + (h - side) / 2.0, side, side],
                look,
            )?;
            let [left, _] = after(side);
            two(pen, [degrees, says], [left, y, end - left, h], size, inks)
        }
        Art::Hours(all) => {
            let part = (w - size * 0.24) / all.len().max(1) as f32;
            let small = Type::new((size * 0.19).max(8.6), 500).centered();
            let warm = Type::new((size * 0.23).max(10.0), 700).display().centered();
            for (nth, (hour, sort, degrees)) in all.iter().enumerate() {
                let left = x + size * 0.12 + nth as f32 * part;
                let place = [left, y + size * 0.08, part, size * 0.24];
                pen.words(hour, place, small, inks.quiet)?;
                let side = size * 0.34;
                let place = [left + (part - side) / 2.0, y + size * 0.31, side, side];
                sky(pen, sort, place, look)?;
                let place = [left, y + size * 0.64, part, size * 0.28];
                pen.words(degrees, place, warm, inks.ink)?;
            }
            Ok(())
        }
        Art::Level { part, glyph, tint } => {
            let corner = Corner::Soft(inks.corner);
            let full = h * part.clamp(0.0, 1.0);
            let (tint, on) = (inks.tint(*tint), 0.85 * inks.ink.1);
            pen.clipped([x, y + h - full, w, full], |pen| {
                pen.plate(at, corner, (tint.0, on))
            })?;
            pen.glyph(glyph, centered(at, size * 0.44), inks.ink)
        }
        Art::Bar {
            part,
            glyph,
            text,
            tint,
        } => {
            let side = size * 0.38;
            let place = [x + pad, y + (h - side) / 2.0, side, side];
            pen.glyph(glyph, place, inks.tint(*tint))?;
            // The figure over its bar, and the bar as long as there is room.
            let how = Type::new(size * 0.31, 700).display();
            let from = x + pad + side + size * 0.2;
            let wide = (end - from).max(4.0);
            let thick = size * 0.1;
            let bar = [from, y + h * 0.66, wide, thick];
            let round = Corner::Round(thick / 2.0);
            pen.plate(bar, round, inks.track)?;
            let full = [bar[0], bar[1], (wide * part).max(thick), thick];
            pen.plate(full, round, inks.tint(*tint))?;
            pen.words(text, [from, y + h * 0.2, wide, h * 0.4], how, inks.ink)
        }
        Art::Graph {
            name,
            text,
            points,
            tint,
        } => {
            let how = Type::new(size * 0.24, 700).display();
            let long = pen.wide("100%", how).ceil() + 2.0;
            let top = [y + size * 0.1, size * 0.3];
            let mut right = how;
            right.align = super::paint::Align::Right;
            pen.words(text, [end - long, top[0], long, top[1]], right, inks.ink)?;
            let small = Type::new((size * 0.21).max(9.4), 500);
            let room = [x + pad, top[0], end - long - x - pad, top[1]];
            pen.words(name, room, small, inks.quiet)?;
            let place = [x + pad, y + size * 0.42, end - x - pad, size * 0.46];
            let tint = inks.tint(*tint);
            pen.area(points, place, (tint.0, 0.2), tint)
        }
        Art::Next {
            tint,
            text,
            says,
            dim,
        } => {
            let wide = size * 0.07;
            let tall = size * 0.58;
            let bar = [x + pad * 0.8, y + (h - tall) / 2.0, wide, tall];
            let (tint, faint) = (inks.tint(*tint), if *dim { 0.4 } else { 1.0 });
            pen.plate(bar, Corner::Round(wide / 2.0), (tint.0, tint.1 * faint))?;
            let from = bar[0] + wide + size * 0.17;
            lines(pen, [text, says], [from, y, end - from, h], size, inks)
        }
        Art::Three(all) => {
            let tall = size * 0.265;
            let whole = tall * all.len() as f32;
            let small = Type::new((size * 0.215).max(9.6), 600);
            let when = Type::new((size * 0.2).max(9.2), 500);
            for (nth, (tint, text, at)) in all.iter().enumerate() {
                let top = y + (h - whole) / 2.0 + nth as f32 * tall;
                let dot = size * 0.1;
                let place = [x + pad * 0.8, top + (tall - dot) / 2.0, dot, dot];
                pen.plate(place, Corner::Round(dot / 2.0), inks.tint(*tint))?;
                let long = match at.as_str() {
                    "" => 0.0,
                    at => pen.wide(at, when).ceil() + 2.0,
                };
                let from = place[0] + dot + size * 0.12;
                let room = end - long - size * 0.08 - from;
                pen.words(text, [from, top, room, tall], small, inks.ink)?;
                pen.words(at, [end - long, top, long, tall], when, inks.quiet)?;
            }
            Ok(())
        }
        Art::Week(days) => {
            let part = (w - size * 0.2) / 7.0;
            // With nothing marked, in the middle.
            let y = match days.iter().any(|(.., marked)| *marked) {
                true => y,
                false => y + size * 0.08,
            };
            let small = Type::new((size * 0.18).max(8.4), 500).centered();
            let number = Type::new((size * 0.24).max(10.0), 700).display().centered();
            for (nth, (letter, day, today, marked)) in days.iter().enumerate() {
                let left = x + size * 0.1 + nth as f32 * part;
                let place = [left, y + size * 0.1, part, size * 0.24];
                pen.words(letter, place, small, inks.quiet)?;
                let place = [left, y + size * 0.36, part, size * 0.34];
                let ink = if *today {
                    let round = [left + 1.0, place[1], part - 2.0, place[3]];
                    pen.plate(round, Corner::Round(size * 0.1), (look.skin.accent, 1.0))?;
                    (look.skin.on_accent, 1.0)
                } else {
                    inks.ink
                };
                pen.words(&day.to_string(), place, number, ink)?;
                if *marked {
                    let dot = size * 0.075;
                    let place = [left + (part - dot) / 2.0, y + size * 0.78, dot, dot];
                    let tint = inks.tint(look.skin.mark);
                    pen.plate(place, Corner::Round(dot / 2.0), tint)?;
                }
            }
            Ok(())
        }
        Art::Sheet(empty) => {
            let corner = Corner::Soft(inks.corner);
            pen.plate(at, corner, ([255, 200, 70], 1.0))?;
            let ink = [92, 62, 4];
            let many = if *empty { 1 } else { 4 };
            for (nth, long) in [0.44, 0.6, 0.52, 0.3].into_iter().take(many).enumerate() {
                let place = [
                    x + size * 0.2,
                    y + size * 0.25 + nth as f32 * size * 0.15,
                    size * long,
                    size * 0.06,
                ];
                let much = if nth == 0 { 0.85 } else { 0.45 };
                pen.plate(place, Corner::Round(place[3] / 2.0), (ink, much))?;
            }
            Ok(())
        }
        Art::Named {
            glyph,
            tint,
            on,
            value,
            label,
        } => {
            let side = size * 0.62;
            let place = [x + size * 0.17, y + (h - side) / 2.0, side, side];
            chip(pen, glyph, place, (*tint, *on), inks)?;
            let from = place[0] + side + size * 0.16;
            lines(pen, [value, label], [from, y, end - from, h], size, inks)
        }
        Art::Icon { glyph, tint, on } => {
            chip(pen, glyph, centered(at, size * 0.7), (*tint, *on), inks)
        }
    }
}

/// A round of its colour while it is on.
fn chip(pen: &Pen, glyph: &str, at: Box4, (tint, on): (Rgb, bool), inks: &Inks) -> Result<()> {
    // The card already follows the dock's radius, material and custom tint.
    if glyph.starts_with("pulso-") {
        return pen.glyph(glyph, centered(at, at[3] * 0.90), inks.ink);
    }
    let round = Corner::Round(at[3] / 2.0);
    let fill = match (on, inks.solid) {
        (true, false) => (tint, 1.0),
        (true, true) => ([255; 3], 0.24),
        _ => inks.track,
    };
    pen.plate(at, round, fill)?;
    let ink = match on && !inks.solid {
        true => super::skin::text_on(tint),
        false => inks.ink.0,
    };
    pen.glyph(
        glyph,
        centered(at, at[3] * 0.54),
        (ink, if on { 1.0 } else { 0.7 }),
    )
}
