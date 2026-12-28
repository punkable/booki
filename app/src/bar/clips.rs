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
    /// Only those of a sort.
    Only(Sort),
    /// One more to be put together with others, or not; and all of them copied
    /// as one, or left.
    Pick(u64),
    Together(bool),
    /// Give it a name; what is written is it, or it is left as it was.
    Name(u64),
    Named(bool),
    /// Given to OpenCode, and what comes back is shown to be read first.
    Mind(u64, Mind),
}

/// What is seen of all of it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Sort {
    #[default]
    All,
    Texts,
    Links,
    Photos,
}
impl Sort {
    const ALL: [(Self, &str); 4] = [
        (Self::All, "clip.all"),
        (Self::Texts, "clip.texts"),
        (Self::Links, "clip.links"),
        (Self::Photos, "clip.photos"),
    ];
    fn has(self, one: &ClipEntry) -> bool {
        match self {
            Self::All => true,
            Self::Photos => one.image.is_some(),
            Self::Links => one.image.is_none() && leads(&one.text),
            Self::Texts => one.image.is_none() && !leads(&one.text),
        }
    }
}
/// It is a link and nothing else.
fn leads(text: &str) -> bool {
    let text = text.trim();
    let web = text.starts_with("https://") || text.starts_with("http://");
    web && !text.contains(char::is_whitespace)
}

/// How one of them is seen: as what it is.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Face {
    pub photo: Option<(Picture, super::tiles::Stand)>,
    pub colour: Option<crate::colour::Rgb>,
    pub glyph: &'static str,
    pub title: String,
    pub text: String,
    /// When it was copied, and what else is good to know.
    pub info: String,
    /// What pressing it does, or that it was done.
    pub key: String,
    pub done: bool,
    /// Which one it is of those that go together.
    pub nth: Option<usize>,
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
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Which {
    pub id: u64,
    pub kept: bool,
    /// What is useful of what it is, by its word.
    pub useful: Vec<(&'static str, Clip)>,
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
    /// How many it remembers, and whether also after Booki is closed.
    pub most: usize,
    pub stays: bool,
    /// The one that is written in.
    pub editing: Option<u64>,
    pub only: Sort,
    /// Those that will be copied as one, in the order they were chosen.
    pub picks: Vec<u64>,
    /// The one that is given a name.
    pub naming: Option<u64>,
    /// The one OpenCode is at.
    pub minding: Option<u64>,
}

/// The most letters of one that are shown.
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

impl Clips {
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
        let all = self.all.iter().flatten().filter(|one| self.only.has(one));
        let found = all.filter(|one| {
            let called = one.name.to_lowercase().contains(&query);
            query.is_empty() || called || says(one).to_lowercase().contains(&query)
        });
        let (kept, rest) = found.partition(|one| one.favorite);
        [kept, rest]
    }

    /// What Return copies.
    pub(crate) fn first(&self, words: &Words) -> Option<u64> {
        self.found(words).iter().flatten().next().map(|one| one.id)
    }

    /// What there is now, each where it was while it is being looked at: what is
    /// copied again does not jump away from under the hand.
    pub(crate) fn renew(&mut self, mut now: Vec<ClipEntry>) {
        let old = self.all.take().unwrap_or_default();
        let place = |one: &ClipEntry| {
            let same = |had: &ClipEntry| had.text == one.text && had.image == one.image;
            old.iter().position(same)
        };
        // Copied again, it is another one for the history.
        let again = |id: &mut u64| {
            let Some(had) = old.iter().find(|had| had.id == *id) else {
                return;
            };
            let same = |one: &&ClipEntry| one.text == had.text && one.image == had.image;
            if let Some(one) = now.iter().find(same) {
                *id = one.id;
            }
        };
        let own = self.copied.iter_mut().chain(&mut self.picks);
        own.chain(&mut self.naming).for_each(again);
        now.sort_by_key(|one| place(one).map_or(0, |at| at + 1));
        self.picks.retain(|id| now.iter().any(|one| one.id == *id));
        self.all = Some(now);
    }

    /// Those that were chosen, as one text.
    pub(crate) fn together(&self) -> String {
        let all = self.picks.iter().filter_map(|id| self.get(*id));
        let all: Vec<&str> = all.map(|one| one.text.as_str()).collect();
        all.join("\n")
    }

    /// Over the list: which sorts are seen, or what is done with those chosen.
    pub(crate) fn over(&self, cells: &mut Vec<Cell>, [x, y, wide]: [f32; 3], words: &Words) -> f32 {
        if !self.picks.is_empty() {
            let many = words.with("clip.chosen", "n", &self.picks.len().to_string());
            let look = Look::Words {
                size: 12.5,
                bold: true,
                quiet: false,
                middle: false,
            };
            cells.push(Cell::new([x + 4.0, y, 100.0, 32.0], look, many).stays());
            let says = words.get("clip.together");
            let long = says.chars().count() as f32 * 7.2 + 30.0;
            let place = [x + wide - 36.0 - long, y, long, 32.0];
            let look = Look::Button {
                glyph: "",
                kind: Kind::Primary,
            };
            let does = Act::Clip(Clip::Together(true));
            cells.push(Cell::new(place, look, says).does(does).stays());
            let place = [x + wide - 32.0, y, 32.0, 32.0];
            let leaves = Cell::new(place, Look::Icon("x"), words.get("clip.cancel"));
            let leaves = leaves.does(Act::Clip(Clip::Together(false)));
            cells.push(leaves.stays());
            return y + 40.0;
        }
        let all = || self.all.iter().flatten();
        let some = |sort: &&(Sort, &str)| sort.0 == self.only || all().any(|one| sort.0.has(one));
        let sorts: Vec<_> = Sort::ALL.iter().filter(some).collect();
        if sorts.len() < 3 {
            return y; // all of it is of one sort
        }
        cells.push(Cell::new([x, y, wide, 34.0], Look::Tray, "").stays());
        let each = (wide - 6.0) / sorts.len() as f32;
        for (nth, (sort, says)) in sorts.into_iter().enumerate() {
            let place = [x + 3.0 + nth as f32 * each, y + 3.0, each, 28.0];
            let one = Cell::new(place, Look::Segment, words.get(says));
            let one = one.chosen(*sort == self.only);
            cells.push(one.does(Act::Clip(Clip::Only(*sort))).stays());
        }
        y + 42.0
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
            if self.compact {
                for one in part {
                    y = self.row(cells, [x, y, wide], one, (words, now));
                }
                continue;
            }
            y = self.grid(cells, [x, y, wide], part, (words, now));
        }
        // What it remembers and for how long is not to be guessed.
        let key = if self.stays {
            "clip.keepsOn"
        } else {
            "clip.keeps"
        };
        let says = words.with(key, "n", &self.most.to_string());
        cells.push(Cell::new([x, y, wide, 34.0], quiet(11.0, true), says));
        y + 36.0
    }

    /// Cards, two by two; a photo that is wide has all the room.
    fn grid(
        &self,
        cells: &mut Vec<Cell>,
        [x, mut y, wide]: [f32; 3],
        part: &[&ClipEntry],
        on: (&Words, &Now),
    ) -> f32 {
        const GAP: f32 = 8.0;
        const TALL: f32 = 104.0;
        let half = (wide - GAP) / 2.0;
        let mut left = true;
        for (nth, one) in part.iter().enumerate() {
            let wide_photo = one
                .image
                .as_ref()
                .is_some_and(|image| image.width as f32 >= image.height as f32 * 1.2);
            let alone = left && nth + 1 == part.len();
            if left && (wide_photo || alone) {
                let tall = if one.image.is_some() { 128.0 } else { 84.0 };
                self.card(cells, [x, y, wide, tall], one, on);
                y += tall + GAP;
                continue;
            }
            let from = if left { x } else { x + half + GAP };
            self.card(cells, [from, y, half, TALL], one, on);
            if !left {
                y += TALL + GAP;
            }
            left = !left;
        }
        y
    }

    fn which(&self, one: &ClipEntry, is: &What) -> Which {
        Which {
            id: one.id,
            kept: one.favorite,
            useful: useful(one.id, is),
            private: one.private,
            writes: one.image.is_none() && one.text.len() <= crate::clipboard::CLIP_EDIT_MAX,
            minds: !one.private
                && one.image.is_none()
                && one.text.trim().chars().count() > 2
                && !crate::assistant::tells_a_secret(&one.text),
        }
    }

    /// When it was copied, and what else is good to know of it.
    fn info(&self, one: &ClipEntry, is: &What, (words, now): (&Words, &Now)) -> String {
        let ago = words.ago(now.ms, one.ts as i64);
        if self.minding == Some(one.id) {
            return words.get("clip.thinks").into();
        }
        match (&one.image, kind_of(is)) {
            (Some(image), _) => format!("{ago} · {} × {}", image.width, image.height),
            (None, Some(kind)) => format!("{} · {ago}", words.get(kind)),
            _ => ago,
        }
    }

    fn card(&self, cells: &mut Vec<Cell>, at: [f32; 4], one: &ClipEntry, on: (&Words, &Now)) {
        let [x, y, w, h] = at;
        let words = on.0;
        let is = match one.image {
            Some(_) => What::Text,
            None => sense::what(&one.text, on.1),
        };
        let text = shown(&one.text);
        let done = self.copied == Some(one.id);
        let nth = self.picks.iter().position(|id| *id == one.id);
        let key = if done { "clip.copied" } else { "clip.save" };
        let mut face = Face {
            info: match &one.image {
                // Beside another one there is only room for when it was.
                _ if w < 200.0 && self.minding != Some(one.id) => words.ago(on.1.ms, one.ts as i64),
                _ => self.info(one, &is, on),
            },
            key: words.get(key).into(),
            done,
            nth: nth.map(|nth| nth + 1),
            ..Default::default()
        };
        let name = match &one.image {
            Some(image) => {
                let picture = Picture::Data(format!("copied:{}", image.id));
                let name = words.get("clip.image");
                face.photo = Some((picture, stand(name, "", "file")));
                name.to_string()
            }
            None => text.clone(),
        };
        match &is {
            What::Link(..) => {
                let bare = text.split_once("://").map_or(&*text, |(_, rest)| rest);
                let bare = bare.trim_start_matches("www.");
                let (host, rest) = bare.split_once('/').unwrap_or((bare, ""));
                face.glyph = "globe";
                face.title = host.into();
                face.text = rest.trim_end_matches('/').replace('/', " › ");
            }
            What::Colour(colour) => {
                face.colour = Some(*colour);
                face.title = text;
            }
            What::Path(_) => {
                let path = text.trim_matches('"');
                let (on, name) = path.rsplit_once(['\\', '/']).unwrap_or(("", path));
                face.glyph = "folder";
                (face.title, face.text) = (name.into(), on.into());
            }
            _ => face.text = text,
        }
        if !one.name.is_empty() {
            // What it was called goes before what it is.
            if face.text.is_empty() {
                face.text = std::mem::take(&mut face.title);
            }
            face.title = one.name.clone();
            face.glyph = "";
        }
        let which = self.which(one, &is);
        let first = which.useful.first().cloned();
        let does = match self.picks.is_empty() || one.image.is_some() {
            true => Clip::Copy(one.id),
            false => Clip::Pick(one.id),
        };
        let says = format!("{} · {}", face.info, face.key);
        let card = Cell::new(at, Look::Copied(Box::new(face)), name).says(says);
        let card = card.does(Act::Clip(does)).menu(Menu::Clip(which.clone()));
        // It can be dragged into another program.
        cells.push(card.of(one.id.to_string()));
        // What it is good for, and all the rest, at its foot.
        let more = ("more", "library.more", Act::Menu(Menu::Clip(which)));
        let first = first.and_then(|(says, act)| {
            let glyph = match says {
                "clip.open" if matches!(is, What::Path(_)) => "folder",
                "clip.open" => "external",
                "clip.write" => "send",
                "clip.wear" => "palette",
                "clip.remind" => "bell",
                _ => return None,
            };
            Some((glyph, says, Act::Clip(act)))
        });
        let veil = one.image.is_some() || matches!(is, What::Colour(_));
        for (nth, (glyph, says, act)) in std::iter::once(more).chain(first).enumerate() {
            let place = [x + w - 32.0 - nth as f32 * 25.0, y + h - 31.0, 24.0, 24.0];
            let look = if veil {
                Look::Veiled(glyph)
            } else {
                Look::Icon(glyph)
            };
            cells.push(Cell::new(place, look, words.get(says)).does(act));
        }
        if one.favorite || one.private {
            let glyph = if one.private { "lock" } else { "pin" };
            let place = [x + w - 24.0, y + 11.0, 12.0, 12.0];
            cells.push(Cell::new(place, Look::Mark(glyph, Kind::Quiet), ""));
        }
    }

    /// One line, for who copies a lot.
    fn row(
        &self,
        cells: &mut Vec<Cell>,
        [x, y, wide]: [f32; 3],
        one: &ClipEntry,
        on: (&Words, &Now),
    ) -> f32 {
        const TALL: f32 = 38.0;
        let words = on.0;
        let is = match one.image {
            Some(_) => What::Text,
            None => sense::what(&one.text, on.1),
        };
        let mark = [x + 9.0, y + 8.0, 22.0, 22.0];
        let (name, look) = match &one.image {
            Some(image) => {
                let name = words.get("clip.image");
                let picture = Picture::Data(format!("copied:{}", image.id));
                let look = Look::Small(picture, stand(name, "", "file"));
                (format!("{name} · {} × {}", image.width, image.height), look)
            }
            None => {
                let look = match &is {
                    What::Colour(colour) => Look::Swatch(*colour),
                    What::Link(..) => Look::Mark("globe", Kind::Quiet),
                    What::Mail(_) => Look::Mark("send", Kind::Quiet),
                    What::When(..) => Look::Mark("calendar", Kind::Quiet),
                    What::Path(_) => Look::Mark("folder", Kind::Quiet),
                    What::Text => Look::Mark("note", Kind::Quiet),
                };
                (shown(&one.text), look)
            }
        };
        let mark = match look {
            Look::Mark(..) => [mark[0] + 4.0, mark[1] + 4.0, 14.0, 14.0],
            _ => mark,
        };
        let done = self.copied == Some(one.id);
        let chosen = self.picks.contains(&one.id);
        let which = self.which(one, &is);
        let does = match self.picks.is_empty() || one.image.is_some() {
            true => Clip::Copy(one.id),
            false => Clip::Pick(one.id),
        };
        let row = Cell::new([x, y, wide, TALL], Look::Plate, &*name)
            .says(self.info(one, &is, on))
            .does(Act::Clip(does))
            .menu(Menu::Clip(which.clone()));
        cells.push(row.chosen(done || chosen));
        cells.push(Cell::new(mark, look, ""));
        let says = if one.name.is_empty() {
            &name
        } else {
            &one.name
        };
        let look = Look::Words {
            size: 12.5,
            bold: !one.name.is_empty(),
            quiet: false,
            middle: false,
        };
        let end = x + wide - 32.0;
        let place = [x + 40.0, y + 5.0, end - x - 74.0, TALL - 10.0];
        cells.push(Cell::new(place, look, says.as_str()));
        let (glyph, says) = match done {
            true => ("check", "clip.copied"),
            false => ("copy", "clip.save"),
        };
        let copy = [end - 28.0, y + 6.0, 26.0, 26.0];
        let does = Act::Clip(Clip::Copy(one.id));
        cells.push(Cell::new(copy, Look::Icon(glyph), words.get(says)).does(does));
        let more = [end, y + 6.0, 26.0, 26.0];
        let does = Act::Menu(Menu::Clip(which));
        cells.push(Cell::new(more, Look::Icon("more"), words.get("library.more")).does(does));
        y + TALL + 5.0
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
        let cards: Vec<_> = cells.iter().filter(|cell| copy(cell).is_some()).collect();
        // Each says what pressing it does, and the one that was, that it was.
        for card in &cards {
            let Look::Copied(face) = &card.look else {
                panic!("{card:?}");
            };
            let done = copy(card).map(|one| one.0) == clips.copied;
            assert_eq!(
                (face.done, &*face.key),
                (done, if done { "Copied" } else { "Copy" })
            );
        }
        cards.into_iter().filter_map(copy).collect()
    }

    #[test]
    fn what_is_kept_goes_first_and_nothing_overlaps() {
        let all = copies(&clips(""));
        let ids: Vec<_> = all.iter().map(|one| one.0).collect();
        assert_eq!(ids, [2, 1, 3]);
        for (nth, (_, a)) in all.iter().enumerate() {
            for (_, b) in &all[nth + 1..] {
                let beside = a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0];
                assert!(beside || a[1] + a[3] <= b[1], "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn what_is_copied_again_stays_where_it_is_and_says_so() {
        let mut clips = clips("");
        clips.copied = Some(3);
        clips.picks = vec![1, 2];
        // The history puts it the first, as another one.
        let all = json!([
            { "id": 9, "text": "", "ts": 5_000, "private": true, "image": { "id": "p", "width": 1920, "height": 1080, "bytes": 9 } },
            { "id": 1, "text": "Hello  \n\n  world", "ts": 1_000 },
            { "id": 2, "text": "https://example.com", "ts": 1_000, "favorite": true }
        ]);
        clips.renew(serde_json::from_value(all).unwrap());
        let ids =
            |clips: &Clips| -> Vec<u64> { clips.all.iter().flatten().map(|one| one.id).collect() };
        assert_eq!((ids(&clips), clips.copied), (vec![1, 2, 9], Some(9)));
        assert_eq!(clips.together(), "Hello  \n\n  world\nhttps://example.com");
        // Something new goes before them all.
        let mut more = clips.all.clone().unwrap();
        more.insert(
            0,
            ClipEntry {
                id: 10,
                text: "new".into(),
                ..more[0].clone()
            },
        );
        clips.renew(more);
        assert_eq!(ids(&clips), [10, 1, 2, 9]);
    }

    #[test]
    fn each_sort_is_apart_and_only_when_there_are_some() {
        let mut clips = clips("");
        let over = |clips: &Clips| -> Vec<String> {
            let mut cells = Vec::new();
            clips.over(&mut cells, [14.0, 0.0, 292.0], words("en"));
            let acts = cells.into_iter().filter(|cell| cell.act.is_some());
            acts.map(|cell| cell.name).collect()
        };
        assert_eq!(over(&clips), ["All", "Text", "Links", "Photos"]);
        clips.only = Sort::Links;
        assert_eq!(copies(&clips).len(), 1);
        clips.only = Sort::All;
        clips.picks = vec![1];
        assert_eq!(over(&clips), ["Copy as one", "Cancel"]);
        clips.picks.clear();
        clips.all.as_mut().unwrap().truncate(1);
        assert!(over(&clips).is_empty());
    }

    #[test]
    fn a_search_finds_words_and_pictures() {
        let done = Clips {
            copied: Some(1),
            ..clips("")
        };
        assert_eq!(copies(&done).len(), 3);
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
        assert_eq!(shown(&"x".repeat(900)).len(), MOST);
        assert_eq!(words("en").ago(61_000, 1_000), "1 min. ago");
        assert_eq!(words("en").ago(1_000, 1_000), "now");
    }
}
