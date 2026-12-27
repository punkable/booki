//! Where everything goes, in units that Windows' scale turns into pixels.

/// The air between the edge of the bar and what is on it: the same all
/// around, or a widget at its end is seen out of place.
pub(crate) const PAD: f32 = 8.0;
/// Icons do not get smaller than this: past it the bar scrolls.
const LEAST: f32 = 30.0;
/// What the bar keeps free of the screen at its ends.
const FREE: f32 = 60.0;
/// A bar at one end of its edge starts this far in.
const INSET: f32 = 0.12;

/// How long something is along the bar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Length {
    Icon,
    /// The thin line between two parts.
    Line,
    /// As long as that many icons.
    Icons(u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Measures {
    pub size: f32,
    pub gap: f32,
    pub compact: bool,
    pub vertical: bool,
    /// It scrolls instead of shrinking its icons.
    pub scrolls: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Place {
    /// From the start of the bar.
    pub at: f32,
    pub length: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Layout {
    /// The icon's side, once everything fits.
    pub size: f32,
    pub places: Vec<Place>,
    /// Everything there is, and what the screen has room for.
    pub length: f32,
    pub shown: f32,
    pub depth: f32,
    /// Room before the first one, and over the icons.
    pub pad: [f32; 2],
}

/// How a tile is drawn just now, for the hand that points at it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Drawn {
    pub place: Place,
    /// An icon has air around it; a widget fills its place.
    pub whole: bool,
    /// Under the pointer they grow, away from the edge, and push the others.
    pub scale: f32,
    pub push: f32,
}

impl Layout {
    /// Whether a point is right on what is drawn. All the rest is the dock
    /// itself: the gaps, over and under the icons, around the lines.
    /// `[along, off]`: along the bar, and off the edge it stands on.
    pub(crate) fn touches(&self, drawn: Drawn, [along, off]: [f32; 2]) -> bool {
        const ICON: f32 = 0.88;
        const LINE: f32 = 4.0;
        let Place { at, length } = drawn.place;
        let line = length < self.size * 0.75;
        let part = if drawn.whole { 1.0 } else { ICON };
        let half = if line {
            LINE
        } else {
            length * part * drawn.scale / 2.0
        };
        let near = self.pad[1] + self.size * (1.0 - part) / 2.0;
        let far = near + self.size * part * drawn.scale;
        let middle = at + length / 2.0 + drawn.push;
        (along - middle).abs() <= half && (near..=far).contains(&off)
    }

    /// How far it can be scrolled.
    pub(crate) fn beyond(&self) -> f32 {
        (self.length - self.shown).max(0.0)
    }

    /// Of a bar that does not fit, how much is seen of what is at an end
    /// (0–1), and whether it is the one where it begins. What is cut in two is
    /// made as small as the room there is for it.
    pub(crate) fn at_end(&self, from: f32, long: f32, scroll: f32) -> (f32, bool) {
        if self.beyond() <= 0.0 || long <= 0.0 {
            return (1.0, false);
        }
        let edge = self.pad[0].min(PAD);
        let begins = from - scroll;
        let first = (begins + long - edge) / long;
        let last = (self.shown - edge - begins) / long;
        (first.min(last).clamp(0.0, 1.0), first < last)
    }

    /// What is at that point of the bar; the gaps go to their neighbours.
    pub(crate) fn at(&self, x: f32) -> Option<usize> {
        let half = self.places.get(1).map_or(0.0, |next| {
            (next.at - self.places[0].at - self.places[0].length) / 2.0
        });
        self.places
            .iter()
            .position(|place| x >= place.at - half && x < place.at + place.length + half)
    }
}

fn arrange(items: &[Length], how: Measures, size: f32) -> Layout {
    let (gap, pad) = match (how.compact, how.vertical) {
        (false, false) => (how.gap, [PAD, PAD]),
        (false, true) => (how.gap, [6.0, 6.0]),
        (true, false) => (how.gap * 0.6, [6.0, 4.0]),
        (true, true) => (how.gap * 0.6, [6.0, 4.0]),
    };
    // The outline is inside the bar.
    let pad = pad.map(|side| side + 1.0);
    let mut at = pad[0];
    let mut places = Vec::with_capacity(items.len());
    for item in items {
        let length = match item {
            Length::Line => (size * 0.5).round(),
            // Standing up, a widget is as narrow as an icon.
            Length::Icons(cells) if !how.vertical => {
                let cells = f32::from(*cells);
                size * cells + how.gap * (cells - 1.0)
            }
            _ => size,
        };
        places.push(Place { at, length });
        at += length + gap;
    }
    let length = if places.is_empty() {
        pad[0] * 2.0
    } else {
        at - gap + pad[0]
    };
    Layout {
        size,
        places,
        length,
        shown: length,
        depth: size + pad[1] * 2.0,
        pad,
    }
}

/// Everything on a screen edge that is `room` long: with smaller icons if it
/// has to be, then scrolling.
pub(crate) fn layout(items: &[Length], how: Measures, room: f32, slot: &str) -> Layout {
    let aside = if slot == "center" { 0.0 } else { room * INSET };
    let usable = room - FREE - aside;
    let natural = arrange(items, how, how.size);
    if usable <= 0.0 || natural.length <= usable {
        return natural;
    }
    let mut fitted = natural;
    if !how.scrolls {
        // The gaps do not shrink with the icons: the largest size that fits.
        while fitted.length > usable && fitted.size > LEAST {
            fitted = arrange(items, how, (fitted.size - 1.0).floor().max(LEAST));
        }
    }
    fitted.shown = fitted.length.min(usable);
    fitted
}

/// The bar on its screen, in pixels: `[x, y, width, height]`.
pub(crate) fn stand(
    area: [f32; 4],
    edge: &str,
    slot: &str,
    [length, depth]: [f32; 2],
    gap: f32,
) -> [f32; 4] {
    let [x, y, w, h] = area;
    let along = |from: f32, room: f32| match slot {
        "start" => from + room * INSET,
        "end" => from + room * (1.0 - INSET) - length,
        _ => from + (room - length) / 2.0,
    };
    let [x, y, w, h] = match edge {
        "top" => [along(x, w), y + gap, length, depth],
        "left" => [x + gap, along(y, h), depth, length],
        "right" => [x + w - depth - gap, along(y, h), depth, length],
        _ => [along(x, w), y + h - depth - gap, length, depth],
    };
    [x.round(), y.round(), w.round(), h.round()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOW: Measures = Measures {
        size: 48.0,
        gap: 6.0,
        compact: false,
        vertical: false,
        scrolls: false,
    };

    #[test]
    fn what_does_not_fit_shrinks_at_the_end_and_never_crosses_it() {
        let many = [Length::Icons(3); 12];
        let how = Measures {
            scrolls: true,
            ..HOW
        };
        let bar = layout(&many, how, 900.0, "center");
        assert!(bar.beyond() > 0.0);
        for step in 0..=40 {
            let scroll = bar.beyond() * step as f32 / 40.0;
            for one in &bar.places {
                let (part, first) = bar.at_end(one.at, one.length, scroll);
                assert!((0.0..=1.0).contains(&part));
                if part == 0.0 {
                    continue;
                }
                // Held at the side that is on the bar, as small as `part`.
                let begins = one.at - scroll;
                let from = begins
                    + if first {
                        one.length * (1.0 - part)
                    } else {
                        0.0
                    };
                let to = from + one.length * part;
                assert!(from >= bar.pad[0].min(PAD) - 0.01, "{scroll} {from}");
                assert!(
                    to <= bar.shown - bar.pad[0].min(PAD) + 0.01,
                    "{scroll} {to}"
                );
            }
        }
        // At its beginning, the first one is whole; at its end, the last.
        let (one, last) = (bar.places[0], bar.places[11]);
        assert_eq!(bar.at_end(one.at, one.length, 0.0).0, 1.0);
        assert!(bar.at_end(last.at, last.length, bar.beyond()).0 > 0.999);
    }

    #[test]
    fn between_the_icons_and_around_them_is_the_dock() {
        let how = Measures {
            size: 48.0,
            gap: 6.0,
            compact: false,
            vertical: false,
            scrolls: false,
        };
        let bar = arrange(&[Length::Icon, Length::Line, Length::Icons(2)], how, 48.0);
        let drawn = |at: usize| Drawn {
            place: bar.places[at],
            whole: at == 2,
            scale: 1.0,
            push: 0.0,
        };
        let middle = |at: usize| bar.places[at].at + bar.places[at].length / 2.0;
        let across = bar.depth / 2.0;
        for at in 0..3 {
            assert!(bar.touches(drawn(at), [middle(at), across]), "{at}");
            for off in [4.0, bar.depth - 4.0] {
                assert!(!bar.touches(drawn(at), [middle(at), off]), "{at}");
            }
        }
        let gap = bar.places[1].at - 3.0;
        assert!((0..3).all(|at| !bar.touches(drawn(at), [gap, across])));
        assert!(
            !bar.touches(drawn(1), [middle(1) + 8.0, across]),
            "beside a line"
        );
        let grown = Drawn {
            scale: 1.4,
            ..drawn(0)
        };
        assert!(bar.touches(grown, [middle(0), bar.depth + 4.0]));
    }

    #[test]
    fn the_air_around_is_the_same_on_every_side() {
        // Three icons, a line and a clock two icons wide.
        let items = [
            Length::Icon,
            Length::Icon,
            Length::Icon,
            Length::Line,
            Length::Icons(2),
        ];
        let bar = layout(&items, HOW, 1920.0, "center");
        let at: Vec<f32> = bar.places.iter().map(|place| place.at).collect();
        assert_eq!(at, [9.0, 63.0, 117.0, 171.0, 201.0]);
        assert_eq!(bar.places[4].length, 102.0);
        assert_eq!([bar.length, bar.depth], [312.0, 66.0]);
        assert_eq!(bar.pad[0], bar.pad[1]);
        // Standing up everything is one icon wide.
        let tall = Measures {
            vertical: true,
            ..HOW
        };
        let bar = layout(&items, tall, 1000.0, "center");
        assert_eq!(bar.places[4].length, 48.0);
        assert_eq!(bar.depth, 62.0);
    }

    #[test]
    fn a_full_bar_shrinks_first_and_scrolls_after() {
        let some = vec![Length::Icon; 30];
        let bar = layout(&some, HOW, 1280.0, "center");
        assert!(bar.size < 48.0 && bar.size >= LEAST);
        assert!(bar.beyond() == 0.0 && bar.shown <= 1220.0, "{bar:?}");
        let many = vec![Length::Icon; 60];
        let bar = layout(&many, HOW, 1280.0, "center");
        assert_eq!(bar.size, LEAST);
        assert!(bar.beyond() > 0.0 && bar.shown == 1220.0);
        // Asked to scroll, it keeps its icons as they are.
        let scrolls = Measures {
            scrolls: true,
            ..HOW
        };
        assert_eq!(layout(&some, scrolls, 1280.0, "center").size, 48.0);
        assert_eq!(layout(&[], HOW, 1280.0, "center").length, 18.0);
    }

    #[test]
    fn the_pointer_always_has_something_under_it_between_two_icons() {
        let bar = layout(&[Length::Icon, Length::Icon], HOW, 1920.0, "center");
        assert_eq!(bar.at(5.0), None);
        assert_eq!(bar.at(12.0), Some(0));
        assert_eq!(bar.at(59.0), Some(0));
        assert_eq!(bar.at(61.0), Some(1));
        assert_eq!(bar.at(120.0), None);
    }

    #[test]
    fn it_stands_on_every_edge_and_at_both_ends() {
        let area = [100.0, 0.0, 1000.0, 700.0];
        let bar = [300.0, 60.0];
        assert_eq!(
            stand(area, "bottom", "center", bar, 12.0),
            [450.0, 628.0, 300.0, 60.0]
        );
        assert_eq!(
            stand(area, "top", "start", bar, 0.0),
            [220.0, 0.0, 300.0, 60.0]
        );
        assert_eq!(
            stand(area, "bottom", "end", bar, 0.0),
            [680.0, 640.0, 300.0, 60.0]
        );
        assert_eq!(
            stand(area, "left", "center", bar, 8.0),
            [108.0, 200.0, 60.0, 300.0]
        );
        assert_eq!(
            stand(area, "right", "center", bar, 8.0),
            [1032.0, 200.0, 60.0, 300.0]
        );
    }
}
