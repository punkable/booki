//! Where a tile that is being moved would go.
use super::layout::Place;

/// What letting go would do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Aim {
    /// Go before the tile that is at this place, counted without the moved one.
    Before(usize),
    /// Go in with this one.
    With(usize),
}

/// What the others are to the one that is moved.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Other {
    /// Nothing can go in with it.
    Closed,
    /// The two would make a group.
    Pair,
    Group,
}

/// `along` is on the bar, `others` are the tiles but the moved one, in order.
/// `armed` keeps its place more easily: a still hand trembles.
pub(crate) fn aim(along: f32, others: &[(Place, Other)], armed: Option<usize>) -> Aim {
    for (at, (place, other)) in others.iter().enumerate() {
        let part = (along - place.at) / place.length.max(1.0);
        if !(0.0..=1.0).contains(&part) {
            continue;
        }
        let margin = match other {
            Other::Closed => break,
            _ if armed == Some(at) => 0.1,
            Other::Group => 0.18,
            Other::Pair => 0.26,
        };
        if part >= margin && part <= 1.0 - margin {
            return Aim::With(at);
        }
        break;
    }
    let before = others
        .iter()
        .position(|(place, _)| along < place.at + place.length / 2.0);
    Aim::Before(before.unwrap_or(others.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kinds: &[Other]) -> Vec<(Place, Other)> {
        let place = |at: usize| Place {
            at: at as f32 * 60.0,
            length: 50.0,
        };
        kinds
            .iter()
            .enumerate()
            .map(|(at, kind)| (place(at), *kind))
            .collect()
    }

    #[test]
    fn the_middle_of_a_tile_groups_and_its_sides_make_room() {
        let row = row(&[Other::Pair, Other::Closed, Other::Group]);
        assert_eq!(aim(25.0, &row, None), Aim::With(0));
        assert_eq!(aim(5.0, &row, None), Aim::Before(0));
        assert_eq!(aim(45.0, &row, None), Aim::Before(1));
        assert_eq!(aim(84.0, &row, None), Aim::Before(1), "nothing goes in it");
        assert_eq!(aim(131.0, &row, None), Aim::With(2), "a group is easier");
        assert_eq!(aim(500.0, &row, None), Aim::Before(3));
        assert_eq!(aim(-30.0, &row, None), Aim::Before(0));
    }

    #[test]
    fn a_trembling_hand_does_not_lose_it() {
        let row = row(&[Other::Pair]);
        assert_eq!(aim(8.0, &row, None), Aim::Before(0));
        assert_eq!(aim(8.0, &row, Some(0)), Aim::With(0));
    }
}
