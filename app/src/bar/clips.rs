//! What was copied, as a list: found by its words, copied again with a press,
//! kept or forgotten from its own menu.
use super::sense::{self, What};
use super::sheet::{Act, Cell, Kind, Look, Menu};
use super::tiles::{stand, Picture};
use super::words::{Now, Words};
use crate::clipboard::ClipEntry;

/// What is done with one of them, or with all.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Clip {
    Copy(u64),
    /// Copied, and written where somebody was writing.
    Paste(u64),
    /// It stays when the others go; it is never written to the disk.
    Keep(u64, bool),
    Private(u64, bool),
    /// Write in it: what is written is copied, or left.
    Edit(u64),
    Written(bool),
    Forget(u64),
    /// All of them: asked for twice.
    Clear,
    /// What is useful of what it is.
    Open(String),
    Fetch(String),
    /// Copied as this other text.
    As(String),
    Wear(crate::colour::Rgb),
    Note(u64),
    Remind(u64),
    /// Given to OpenCode, and what comes back is shown to be read first.
    Mind(u64, Mind),
}

/// What OpenCode can do with a text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Mind {
    Short,
    Translate,
    Fix,
    Explain,
}
impl Mind {
    pub(crate) const ALL: [(Self, &str, &str); 4] = [
        (Self::Short, "clip.short", "short"),
        (Self::Translate, "clip.translate", "translate"),
        (Self::Fix, "clip.fix", "fix"),
        (Self::Explain, "clip.explain", "explain"),
    ];
    pub(crate) fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(own, ..)| *own == self)
            .map_or("", |(_, _, name)| name)
    }
}

pub(crate) const RULES: &str = "\"do\" says what to do with \"text\", which the person copied: \
    \"short\" sums it up in a few lines with what matters; \"translate\" puts it in the language of \
    \"language\", or in English if it is in that one already, keeping its shape; \"fix\" gives it back \
    with its spelling and grammar right, in its own language, changing nothing else; \"explain\" says in \
    plain words what it is or means. Answer {\"text\": \"the result and nothing else\"}.";

/// One of them, as its menu needs it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Which {
    pub id: u64,
    pub kept: bool,
    pub private: bool,
    /// It can be written in: it is a text, and not a whole book.
    pub writes: bool,
    /// OpenCode may be given it: it is not private, nor written like a secret.
    pub minds: bool,
}

#[derive(Default)]
pub(crate) struct Clips {
    /// None until they are read.
    pub all: Option<Vec<ClipEntry>>,
    pub query: String,
    /// The one that was just copied again.
    pub copied: Option<u64>,
    /// The next press forgets them all.
    pub clearing: bool,
    /// One line each.
    pub compact: bool,
    /// The one that is written in.
    pub editing: Option<u64>,
    /// There is somewhere to paste: who opened it was writing in a window.
    pub pastes: bool,
    /// The one OpenCode is at.
    pub minding: Option<u64>,
}

const IN: f32 = 12.0;
/// Letters that fit in a line, more or less, and the most that are shown.
const LINE: usize = 40;
const MOST: usize = 240;

/// The words of one as they are shown: one after another, whatever the lines
/// they were in, and not the whole book.
fn shown(text: &str) -> String {
    let mut all = String::new();
    // A word can be endless (a picture written as text), and so can the text.
    for word in text.split_whitespace() {
        if !all.is_empty() {
            all.push(' ');
        }
        all.extend(word.chars().take(MOST));
        if all.chars().count() >= MOST {
            break;
        }
    }
    all.chars().take(MOST).collect()
}
fn lines_of(text: &str) -> usize {
    text.chars().count().div_ceil(LINE).clamp(1, 3)
}

fn kind_of(is: &What) -> Option<&'static str> {
    Some(match is {
        What::Link(..) => "clip.kindLink",
        What::Mail(_) => "clip.kindMail",
        What::Colour(_) => "clip.kindColour",
        What::When(..) => "clip.kindWhen",
        What::Path(_) => "clip.kindPath",
        What::Text => return None,
    })
}

/// What can be done with it because of what it is, the first the likeliest.
fn useful(id: u64, is: &What) -> Vec<(&'static str, Clip)> {
    match is {
        What::Link(at, film) => {
            let mut all = vec![("clip.open", Clip::Open(at.clone()))];
            if *film {
                all.push(("clip.fetch", Clip::Fetch(at.clone())));
            }
            all.push(("clip.note", Clip::Note(id)));
            all
        }
        What::Mail(at) => vec![("clip.write", Clip::Open(format!("mailto:{at}")))],
        What::Colour(colour) => {
            let [r, g, b] = colour;
            let other = Clip::As(format!("rgb({r}, {g}, {b})"));
            vec![("clip.wear", Clip::Wear(*colour)), ("clip.rgb", other)]
        }
        What::When(..) => vec![
            ("clip.remind", Clip::Remind(id)),
            ("clip.note", Clip::Note(id)),
        ],
        What::Path(at) => vec![("clip.open", Clip::Open(at.clone()))],
        What::Text => Vec::new(),
    }
}

/// How wide what is seen of the one that is chosen is.
pub(crate) const ASIDE: f32 = 236.0;
/// And how high all of it is, at the least.
pub(crate) const HIGH: f32 = 320.0;

impl Clips {
    /// The one Return is for: the one just copied, or the first that is found.
    pub(crate) fn picked(&self, words: &Words) -> Option<&ClipEntry> {
        // While something is looked for, it is what is found.
        let looks = !self.query.trim().is_empty();
        let copied = self.copied.filter(|_| !looks);
        let copied = copied.and_then(|id| self.get(id));
        copied.or_else(|| self.first(words).and_then(|id| self.get(id)))
    }

    /// It in large, beside the list, with what is done with it.
    pub(crate) fn aside(
        &self,
        cells: &mut Vec<Cell>,
        [x, y, wide, tall]: [f32; 4],
        (words, now): (&Words, &Now),
    ) {
        let Some(one) = self.picked(words) else {
            return;
        };
        let foot = if self.pastes { 86.0 } else { 44.0 };
        let room = tall - foot - 10.0;
        let sheet = [x, y, wide, room];
        cells.push(Cell::new(sheet, Look::Plate, "").stays());
        let is = match one.image {
            Some(_) => What::Text,
            None => sense::what(&one.text, now),
        };
        match (&one.image, is) {
            (Some(image), _) => {
                let (w, h) = (image.width.max(1) as f32, image.height.max(1) as f32);
                let fits = ((wide - 20.0) / w).min((room - 20.0) / h).min(1.0);
                let size = [(w * fits).max(28.0), (h * fits).max(28.0)];
                let place = [
                    x + (wide - size[0]) / 2.0,
                    y + (room - size[1]) / 2.0,
                    size[0],
                    size[1],
                ];
                let picture = Picture::Data(format!("copied:{}", image.id));
                let name = words.get("clip.image");
                let look = Look::Photo(picture, stand(name, "", "file"));
                cells.push(Cell::new(place, look, name).stays());
            }
            (None, What::Colour(colour)) => {
                let side = 96.0_f32.min(room - 60.0);
                let place = [
                    x + (wide - side) / 2.0,
                    y + (room - side) / 2.0 - 14.0,
                    side,
                    side,
                ];
                cells.push(Cell::new(place, Look::Hued(colour), "").stays());
                let look = Look::Words {
                    size: 13.0,
                    bold: true,
                    quiet: false,
                    middle: true,
                };
                let under = [x + 10.0, place[1] + side + 12.0, wide - 20.0, 20.0];
                cells.push(Cell::new(under, look, one.text.trim()).stays());
            }
            (None, _) => {
                // As it was written, with its lines, as far as there is room.
                let look = Look::Words {
                    size: 12.5,
                    bold: false,
                    quiet: false,
                    middle: false,
                };
                let text: String = one.text.trim().chars().take(900).collect();
                let place = [x + 12.0, y + 10.0, wide - 24.0, room - 20.0];
                cells.push(Cell::new(place, look, text).stays());
            }
        }
        let y = y + room + 10.0;
        let (glyph, key, act) = if self.pastes {
            ("", "clip.paste", Clip::Paste(one.id))
        } else {
            ("copy", "clip.save", Clip::Copy(one.id))
        };
        let keep = 38.0;
        let look = Look::Button {
            glyph,
            kind: Kind::Primary,
        };
        let place = [x, y, wide - keep * 2.0, 34.0];
        cells.push(
            Cell::new(place, look, words.get(key))
                .does(Act::Clip(act))
                .stays(),
        );
        let other = if self.pastes {
            ("copy", "clip.save", Clip::Copy(one.id))
        } else {
            ("trash", "clip.delete", Clip::Forget(one.id))
        };
        let pin = if one.favorite {
            "clip.unfavorite"
        } else {
            "clip.favorite"
        };
        let both = [other, ("pin", pin, Clip::Keep(one.id, !one.favorite))];
        for (nth, (glyph, key, act)) in both.into_iter().enumerate() {
            let at = [x + wide - keep * (2 - nth) as f32 + 4.0, y, 34.0, 34.0];
            let cell = Cell::new(at, Look::Icon(glyph), words.get(key));
            cells.push(cell.does(Act::Clip(act)).stays());
        }
        if self.pastes {
            let look = Look::Words {
                size: 11.0,
                bold: false,
                quiet: true,
                middle: false,
            };
            let at = [x, y + 40.0, wide, 34.0];
            cells.push(Cell::new(at, look, words.get("clip.keys")).stays());
        }
    }

    /// The ones the search leaves: those that are kept, and the others.
    fn found(&self, words: &Words) -> [Vec<&ClipEntry>; 2] {
        let query = self.query.trim().to_lowercase();
        // Pictures have no words: they answer to "image" and to their size.
        let says = |entry: &ClipEntry| match &entry.image {
            Some(image) => {
                let name = words.get("clip.image");
                format!("{name} {} × {}", image.width, image.height)
            }
            None => entry.text.clone(),
        };
        let all = self.all.iter().flatten();
        let found = all.filter(|one| query.is_empty() || says(one).to_lowercase().contains(&query));
        let (kept, rest) = found.partition(|one| one.favorite);
        [kept, rest]
    }

    /// What Return copies.
    pub(crate) fn first(&self, words: &Words) -> Option<u64> {
        self.found(words).iter().flatten().next().map(|one| one.id)
    }

    pub(crate) fn get(&self, id: u64) -> Option<&ClipEntry> {
        self.all.iter().flatten().find(|one| one.id == id)
    }

    /// One of them, to be written in: `tall` is how much its text takes.
    pub(crate) fn editor(
        cells: &mut Vec<Cell>,
        [x, y, wide]: [f32; 3],
        tall: f32,
        words: &Words,
    ) -> f32 {
        let tall = (tall + 24.0).max(150.0);
        cells.push(Cell::new(
            [x, y, wide, tall],
            Look::Paper,
            words.get("clip.edit"),
        ));
        let half = (wide - 8.0) / 2.0;
        for (nth, (glyph, key, kind, keep)) in [
            ("copy", "clip.save", Kind::Primary, true),
            ("", "clip.cancel", Kind::Plain, false),
        ]
        .into_iter()
        .enumerate()
        {
            let place = [x + nth as f32 * (half + 8.0), y + tall + 10.0, half, 34.0];
            let cell = Cell::new(place, Look::Button { glyph, kind }, words.get(key));
            cells.push(cell.does(Act::Clip(Clip::Written(keep))));
        }
        y + tall + 52.0
    }

    /// Its cells, from `y` down. Says where they end.
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        [x, mut y, wide]: [f32; 3],
        (words, now): (&Words, &Now),
    ) -> f32 {
        let quiet = |size: f32, middle: bool| Look::Words {
            size,
            bold: false,
            quiet: true,
            middle,
        };
        let found = self.found(words);
        if found.iter().all(Vec::is_empty) {
            let says = match &self.all {
                None => "overhaul.loading",
                Some(all) if all.is_empty() => "clip.empty",
                Some(_) => "clip.noMatches",
            };
            let look = quiet(12.5, true);
            if says == "clip.empty" {
                let bed = [x + (wide - 64.0) / 2.0, y + 2.0, 64.0, 64.0];
                cells.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
                y += 48.0;
            }
            cells.push(Cell::new([x, y, wide, 52.0], look, words.get(says)));
            return y + 56.0;
        }
        let many = self.all.as_ref().map_or(0, Vec::len);
        let compact = self.compact || many > 18;
        let parted = !found[0].is_empty();
        for (part, title) in found
            .iter()
            .zip(["clip.pinnedSection", "clip.recentSection"])
        {
            if part.is_empty() {
                continue;
            }
            if parted {
                cells.push(Cell::new([x, y, wide, 24.0], Look::Label, words.get(title)));
                y += 28.0;
            }
            for one in part {
                y = self.row(cells, [x, y, wide], one, compact, (words, now));
            }
        }
        y
    }

    fn row(
        &self,
        cells: &mut Vec<Cell>,
        [x, y, wide]: [f32; 3],
        one: &ClipEntry,
        compact: bool,
        (words, now): (&Words, &Now),
    ) -> f32 {
        let room = wide - IN * 2.0;
        let mut info = words.ago(now.ms, one.ts as i64);
        let (name, look, place, text) = match &one.image {
            Some(image) => {
                let (w, h) = (image.width.max(1) as f32, image.height.max(1) as f32);
                let most: f32 = if compact { 64.0 } else { 132.0 };
                // Never bigger than it is, and never too thin to be seen.
                let fits = (room / w).min(most / h).min(1.0);
                let size = [(w * fits).max(28.0), (h * fits).max(28.0)];
                let name = words.get("clip.image");
                let picture = Picture::Data(format!("copied:{}", image.id));
                let look = Look::Photo(picture, stand(name, "", "file"));
                info = format!("{info} · {} × {}", image.width, image.height);
                let place = [x + IN, y + 10.0, size[0], size[1]];
                (name.to_string(), look, place, String::new())
            }
            None => {
                let text = shown(&one.text);
                let lines = if compact { 1 } else { lines_of(&text) };
                let look = Look::Words {
                    size: 12.5,
                    bold: false,
                    quiet: false,
                    middle: false,
                };
                let place = [x + IN, y + 8.0, room, 18.0 * lines as f32];
                (text.clone(), look, place, text)
            }
        };
        let is = match one.image {
            Some(_) => What::Text,
            None => sense::what(&one.text, now),
        };
        let mut chips = useful(one.id, &is);
        if compact {
            chips.clear();
        }
        let mut foot = place[1] + place[3] + 2.0;
        let beside = foot + 4.0;
        if !chips.is_empty() {
            foot += 34.0;
        }
        if self.minding == Some(one.id) {
            info = words.get("clip.thinks").into();
        } else if let Some(kind) = kind_of(&is) {
            info = format!("{} · {info}", words.get(kind));
        }
        let tall = foot + 28.0 - y;
        let which = Which {
            id: one.id,
            kept: one.favorite,
            private: one.private,
            writes: one.image.is_none() && one.text.len() <= crate::clipboard::CLIP_EDIT_MAX,
            minds: !one.private
                && one.image.is_none()
                && one.text.trim().chars().count() > 2
                && !crate::assistant::tells_a_secret(&one.text),
        };
        let row = Cell::new([x, y, wide, tall], Look::Plate, name)
            .says(&*info)
            .does(Act::Clip(Clip::Copy(one.id)))
            .menu(Menu::Clip(which));
        cells.push(row.chosen(self.copied == Some(one.id)));
        cells.push(Cell::new(place, look, text));
        let mut left = x + IN;
        if let What::Colour(colour) = is {
            // It is seen, and not only read.
            let at = [x + wide - IN - 22.0, y + 7.0, 22.0, 22.0];
            cells.push(Cell::new(at, Look::Swatch(colour), ""));
        }
        for (nth, (says, act)) in chips.into_iter().enumerate() {
            let says = words.get(says);
            let long = (says.chars().count() as f32 * 7.6 + 22.0).min(room);
            if left + long > x + wide - IN {
                break;
            }
            let kind = if nth == 0 { Kind::Primary } else { Kind::Plain };
            let look = Look::Button { glyph: "", kind };
            let at = [left, beside, long, 26.0];
            cells.push(Cell::new(at, look, says).does(Act::Clip(act)));
            left += long + 6.0;
        }
        let mut from = x + IN;
        if one.private {
            let at = [from, foot + 6.0, 13.0, 13.0];
            cells.push(Cell::new(at, Look::Mark("lock", Kind::Quiet), ""));
            from += 19.0;
        }
        let look = Look::Words {
            size: 11.0,
            bold: false,
            quiet: true,
            middle: false,
        };
        let place = [from, foot, x + wide - 72.0 - from, 24.0];
        cells.push(Cell::new(place, look, info));
        let (glyph, says) = if one.favorite {
            ("pin-off", "clip.unfavorite")
        } else {
            ("pin", "clip.favorite")
        };
        let keeps = Act::Clip(Clip::Keep(one.id, !one.favorite));
        let more = Act::Menu(Menu::Clip(which));
        for (nth, (glyph, says, act)) in [(glyph, says, keeps), ("more", "library.more", more)]
            .into_iter()
            .enumerate()
        {
            let at = [x + wide - 66.0 + nth as f32 * 30.0, foot - 2.0, 28.0, 26.0];
            cells.push(Cell::new(at, Look::Icon(glyph), words.get(says)).does(act));
        }
        y + tall + 6.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;
    use serde_json::json;

    fn clips(query: &str) -> Clips {
        let all = json!([
            { "id": 1, "text": "Hello  \n\n  world", "ts": 1_000 },
            { "id": 2, "text": "https://example.com", "ts": 1_000, "favorite": true },
            { "id": 3, "text": "", "ts": 1_000, "private": true, "image": { "id": "p", "width": 1920, "height": 1080, "bytes": 9 } }
        ]);
        Clips {
            all: serde_json::from_value(all).unwrap(),
            query: query.into(),
            ..Default::default()
        }
    }
    fn copies(clips: &Clips) -> Vec<(u64, [f32; 4])> {
        let mut cells = Vec::new();
        let place = [14.0, 0.0, 292.0];
        let now = Now {
            year: 2026,
            month: 12,
            day: 27,
            ms: 61_000,
            ..Default::default()
        };
        let end = clips.cells(&mut cells, place, (words("en"), &now));
        for cell in &cells {
            let [x, y, w, h] = cell.at;
            assert!(x >= 14.0 && x + w <= 306.1 && y + h <= end, "{cell:?}");
        }
        let copy = |cell: &Cell| match cell.act {
            Some(Act::Clip(Clip::Copy(id))) => Some((id, cell.at)),
            _ => None,
        };
        cells.iter().filter_map(copy).collect()
    }

    #[test]
    fn what_is_kept_goes_first_and_nothing_overlaps() {
        let all = copies(&clips(""));
        let ids: Vec<_> = all.iter().map(|one| one.0).collect();
        assert_eq!(ids, [2, 1, 3]);
        for pair in all.windows(2) {
            assert!(pair[0].1[1] + pair[0].1[3] <= pair[1].1[1]);
        }
    }

    #[test]
    fn a_search_finds_words_and_pictures() {
        let ids =
            |query: &str| -> Vec<u64> { copies(&clips(query)).iter().map(|one| one.0).collect() };
        assert_eq!(ids("WORLD"), [1]);
        assert_eq!(ids("image"), [3]);
        assert_eq!(ids("1920"), [3]);
        assert_eq!(ids("nothing"), [0; 0]);
        assert_eq!(clips("").first(words("en")), Some(2));
    }

    #[test]
    fn each_thing_offers_what_is_useful_of_it() {
        let named = |text: &str| -> Vec<&str> {
            let now = Now {
                year: 2026,
                month: 12,
                day: 27,
                ..Default::default()
            };
            useful(1, &sense::what(text, &now))
                .into_iter()
                .map(|(says, _)| says)
                .collect()
        };
        assert_eq!(
            named("https://youtu.be/x"),
            ["clip.open", "clip.fetch", "clip.note"]
        );
        assert_eq!(named("https://example.com"), ["clip.open", "clip.note"]);
        assert_eq!(named("#3A86FF"), ["clip.wear", "clip.rgb"]);
        assert_eq!(named("Dentist tomorrow 10:00")[0], "clip.remind");
        assert!(named("only words").is_empty());
        for lang in ["en", "es", "pt", "fr", "de"] {
            for (_, says, name) in Mind::ALL {
                assert!(!words(lang).get(says).is_empty() && RULES.contains(name));
            }
        }
    }

    #[test]
    fn long_texts_are_cut_short() {
        assert_eq!(shown("a\n\n  b "), "a b");
        assert_eq!(lines_of("short"), 1);
        assert_eq!(lines_of(&"x".repeat(900)), 3);
        assert_eq!(shown(&"x".repeat(900)).len(), MOST);
        assert_eq!(words("en").ago(61_000, 1_000), "1 min. ago");
        assert_eq!(words("en").ago(1_000, 1_000), "now");
    }
}
