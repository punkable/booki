//! Where everything goes, with the measures of the page's bar (dock.css), in
//! units that Windows' scale turns into pixels.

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

impl Layout {
    /// How far it can be scrolled.
    pub(crate) fn beyond(&self) -> f32 {
        (self.length - self.shown).max(0.0)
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
        (false, false) => (how.gap, [10.0, 8.0]),
        (false, true) => (how.gap, [8.0, 6.0]),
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
    fn it_measures_what_the_page_measures() {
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
        assert_eq!(at, [11.0, 65.0, 119.0, 173.0, 203.0]);
        assert_eq!(bar.places[4].length, 102.0);
        assert_eq!([bar.length, bar.depth], [316.0, 66.0]);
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
        assert_eq!(layout(&[], HOW, 1280.0, "center").length, 22.0);
    }

    #[test]
    fn the_pointer_always_has_something_under_it_between_two_icons() {
        let bar = layout(&[Length::Icon, Length::Icon], HOW, 1920.0, "center");
        assert_eq!(bar.at(5.0), None);
        assert_eq!(bar.at(12.0), Some(0));
        assert_eq!(bar.at(61.0), Some(0));
        assert_eq!(bar.at(63.0), Some(1));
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
