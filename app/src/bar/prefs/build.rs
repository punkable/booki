//! What the pages of Settings are made of: a title, cards, and rows with one
//! control each. A page only says what there is; where it goes is told here.
use super::super::sheet::{Act, Box4, Cell, Kind, Look, Menu, Scene};
use super::super::words::Words;
use super::{Eyes, Pref, Prefs};
use serde_json::Value;

/// How wide a text is: its size and its weight.
pub(crate) type Measure<'a> = &'a dyn Fn(&str, f32, i32) -> f32;

pub(crate) const IN: f32 = 16.0;
/// And what is pressed by its drawing alone, which has air around it.
pub(crate) const TIP: f32 = 6.0;

/// One of a few: what is kept, and how it is called.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Choice {
    pub path: &'static str,
    pub all: Vec<(Value, String)>,
    pub now: Value,
}

pub(crate) struct Build<'a> {
    pub cells: Vec<Cell>,
    pub x: f32,
    pub y: f32,
    pub wide: f32,
    pub words: &'a Words,
    /// The settings as they are kept, with what is being changed.
    pub now: &'a Value,
    pub state: &'a Prefs,
    pub measure: Measure<'a>,
    pub eyes: Eyes<'a>,
    /// The card that is open, and how many rows it has.
    card: Option<usize>,
    rows: usize,
    /// How tall the window is, and how much of its page stays at the top.
    pub high: f32,
    pub head: f32,
    /// Where each setting is, by its name, for who looks for it.
    pub places: Vec<(String, f32)>,
    /// In a wide window the parts go in two columns, each this wide.
    pub column: Option<f32>,
    /// Where each part begins: its first cell, and how far down.
    /// True for one under all that came before, in both columns.
    blocks: Vec<(usize, f32, bool)>,
    /// A part has just begun, and this card is its own.
    begun: bool,
    /// What stays at the bottom takes this much.
    pub foot: f32,
}

/// The lines a text takes in a width, broken where words are.
pub(crate) fn lines(text: &str, width: f32, wide: &dyn Fn(&str) -> f32) -> usize {
    let mut many = 1;
    let mut line = String::new();
    for word in text.split_whitespace() {
        let longer = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && wide(&longer) > width {
            many += 1;
            line = word.to_string();
        } else {
            line = longer;
        }
    }
    many
}

/// A value inside others: "notchLive.media".
pub(crate) fn at<'v>(all: &'v Value, path: &str) -> &'v Value {
    path.split('.').fold(all, |value, part| &value[part])
}
pub(crate) fn put(all: &mut Value, path: &str, value: Value) {
    let mut place = all;
    for part in path.split('.') {
        if !place.is_object() {
            *place = Value::Object(serde_json::Map::new());
        }
        place = &mut place[part];
    }
    *place = value;
}

pub(crate) const fn words(size: f32, bold: bool, quiet: bool) -> Look {
    Look::Words {
        size,
        bold,
        quiet,
        middle: false,
    }
}

/// Between two columns.
pub(crate) const GAP: f32 = 28.0;

impl<'a> Build<'a> {
    /// How a few things are, one beside another: each leads to its place.
    pub(crate) fn quicks(&mut self, all: Vec<(&'static str, &str, String, Act)>, many: usize) {
        let count = all.len();
        let wide = (self.wide - 10.0 * (many as f32 - 1.0)) / many as f32;
        for (nth, (glyph, label, value, does)) in all.into_iter().enumerate() {
            let place = [
                self.x + (nth % many) as f32 * (wide + 10.0),
                self.y + (nth / many) as f32 * 66.0,
                wide,
                56.0,
            ];
            let cell = Cell::new(place, Look::Quick(glyph), label).says(value);
            self.push(cell.does(does));
        }
        self.y += count.div_ceil(many) as f32 * 66.0 + 14.0;
    }

    pub(crate) fn new(
        [x, y, wide]: [f32; 3],
        (words, now, state): (&'a Words, &'a Value, &'a Prefs),
        (measure, eyes): (Measure<'a>, Eyes<'a>),
    ) -> Self {
        Self {
            cells: Vec::new(),
            x,
            y,
            wide,
            words,
            now,
            state,
            measure,
            eyes,
            card: None,
            rows: 0,
            high: 700.0,
            head: 0.0,
            places: Vec::new(),
            column: None,
            blocks: Vec::new(),
            begun: false,
            foot: 0.0,
        }
    }

    /// All there is until here stays at the top while the rest scrolls.
    pub(crate) fn pin(&mut self) {
        self.cells.iter_mut().for_each(|cell| cell.fixed = true);
        self.head = self.y;
    }

    pub(crate) fn t(&self, key: &str) -> &'a str {
        self.words.get(key)
    }
    pub(crate) fn on(&self, path: &str, usual: bool) -> bool {
        at(self.now, path).as_bool().unwrap_or(usual)
    }
    pub(crate) fn text(&self, path: &str, usual: &'a str) -> &'a str {
        let kept = at(self.now, path).as_str().filter(|text| !text.is_empty());
        kept.unwrap_or(usual)
    }
    pub(crate) fn number(&self, path: &str, usual: f32) -> f32 {
        at(self.now, path).as_f64().map_or(usual, |n| n as f32)
    }
    pub(crate) fn push(&mut self, cell: Cell) {
        self.cells.push(cell);
    }
    pub(crate) fn tall(&self, text: &str, size: f32, width: f32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let wide = |text: &str| (self.measure)(text, size, 400);
        lines(text, width, &wide) as f32 * (size * 1.36).ceil()
    }

    pub(crate) fn title(&mut self, glyph: &'static str, title: &str, hint: &str) {
        if let Some((id, name, ..)) = super::over(self.state.page) {
            // The way back to the page it hangs from.
            let says = self.t(name);
            let long = (self.measure)(says, 13.0, 600) + 40.0;
            let place = [self.x - 6.0, self.y - 12.0, long, 28.0];
            let look = Look::Button {
                glyph: "chevron-left",
                kind: Kind::Quiet,
            };
            self.push(Cell::new(place, look, says).does(Act::Pref(Pref::Go(id))));
            self.y += 26.0;
        }
        let hue = super::hue(self.state.page);
        let tile = [self.x, self.y + 2.0, 40.0, 40.0];
        self.push(Cell::new(tile, Look::Emblem(glyph, hue), ""));
        let (x, wide) = (self.x + 54.0, self.wide - 54.0);
        let name = [x, self.y, wide, 28.0];
        if glyph == "pulso-pulso" && !crate::pulse::AVAILABLE {
            self.push(Cell::new(
                [x, self.y, 80., 25.55],
                Look::Mark("pulso-wordmark", Kind::Plain),
                title,
            ));
        } else {
            self.push(Cell::new(name, words(22.0, true, false), title));
        }
        let tall = self.tall(hint, 12.5, wide);
        let under = [x, self.y + 28.0, wide, tall + 2.0];
        self.push(Cell::new(under, words(12.5, false, true), hint));
        self.places.push((title.into(), self.y));
        self.y += (30.0 + tall).max(44.0) + 22.0;
    }

    /// The pond of Booki with a title and a line on it; under them there is
    /// room for a button, and it says where.
    pub(crate) fn pond(&mut self, title: &str, says: &str, tall: f32) -> [f32; 2] {
        let [x, y, wide] = [self.x, self.y, self.wide];
        // She takes this much of the right, and the words what is left.
        let mut tall = tall;
        let mut room = wide - tall * 1.36 - 34.0;
        let bold = |text: &str| (self.measure)(text, 20.0, 600);
        let first = lines(title, room, &bold) as f32 * 27.0;
        let needs = 22.0 + first + self.tall(says, 12.5, room);
        if needs > tall - 10.0 {
            // In little room she is as large as she was, and the pond deeper.
            tall = needs + 10.0;
            room = (wide - tall * 1.36 - 34.0).max(room * 0.8);
        }
        let first = lines(title, room, &bold) as f32 * 27.0;
        self.push(Cell::new([x, y, wide, tall], Look::Pond, ""));
        let place = [x + 24.0, y + 18.0, room, first];
        self.push(Cell::new(place, words(20.0, true, false), title));
        let second = self.tall(says, 12.5, room);
        let place = [x + 24.0, y + 20.0 + first, room, second + 2.0];
        self.push(Cell::new(place, words(12.5, false, false), says));
        self.y += tall + 14.0;
        [x + 24.0, y + tall - 48.0]
    }

    /// How wide a part is, also before the first one begins.
    pub(crate) fn part(&self) -> f32 {
        self.column.unwrap_or(self.wide)
    }

    /// Another part begins here.
    fn block(&mut self) {
        self.begins(false);
    }
    /// What comes now is another matter: it begins under both columns.
    pub(crate) fn level(&mut self) {
        self.end("");
        self.begins(true);
    }
    fn begins(&mut self, level: bool) {
        let Some(column) = self.column else { return };
        // What was over the parts had all the room.
        self.wide = column;
        self.blocks.push((self.cells.len(), self.y, level));
    }

    /// The parts in two columns, each one where there is more room, in the
    /// order they are read.
    pub(crate) fn settle(&mut self) {
        let Some(column) = self.column.filter(|_| self.blocks.len() > 1) else {
            return;
        };
        let begins = std::mem::take(&mut self.blocks);
        let last = (self.cells.len(), self.y);
        let mut tops = [begins[0].1; 2];
        let mut moved = Vec::new();
        for (nth, (from, y, level)) in begins.iter().copied().enumerate() {
            let next = begins.get(nth + 1).map(|(cell, y, _)| (*cell, *y));
            let (until, end) = next.unwrap_or(last);
            if level {
                tops = [tops[0].max(tops[1]); 2];
            }
            let side = usize::from(tops[1] < tops[0]);
            let by = [side as f32 * (column + GAP), tops[side] - y];
            for cell in &mut self.cells[from..until] {
                debug_assert!(
                    cell.at[0] + cell.at[2] <= self.x + column + 0.5,
                    "wider than its column: {} {:?}",
                    cell.name,
                    cell.at
                );
                cell.at[0] += by[0];
                cell.at[1] += by[1];
            }
            moved.push((y, end, by[1]));
            tops[side] += end - y;
            if level {
                // Its name is over what both columns have of it.
                tops[1] = tops[0];
            }
        }
        for (_, at) in &mut self.places {
            let its = moved.iter().find(|(y, end, _)| *at >= *y && *at < *end);
            *at += its.map_or(0.0, |(_, _, by)| *by);
        }
        self.y = tops[0].max(tops[1]);
    }

    /// The name of a part, over its card.
    pub(crate) fn section(&mut self, glyph: &'static str, title: &str) {
        self.section_that(glyph, title, "");
    }
    pub(crate) fn section_that(&mut self, glyph: &'static str, title: &str, says: &str) {
        self.end("");
        self.block();
        self.begun = true;
        self.places.push((title.into(), self.y));
        let mark = [self.x + 2.0, self.y + 3.0, 16.0, 16.0];
        self.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let name = [self.x + 26.0, self.y, self.wide - 26.0, 22.0];
        self.push(Cell::new(name, words(15.0, true, false), title));
        self.y += 28.0;
        if !says.is_empty() {
            let tall = self.tall(says, 12.0, self.wide - 4.0);
            let place = [self.x + 2.0, self.y - 2.0, self.wide - 4.0, tall + 2.0];
            self.push(Cell::new(place, words(12.0, false, true), says));
            self.y += tall + 6.0;
        }
        self.open();
    }
    pub(crate) fn open(&mut self) {
        if !std::mem::take(&mut self.begun) {
            self.block();
        }
        self.card = Some(self.cells.len());
        self.rows = 0;
        self.push(Cell::new([self.x, self.y, self.wide, 0.0], Look::Card, ""));
    }
    /// The card is done; `hint` goes under it.
    pub(crate) fn end(&mut self, hint: &str) {
        let Some(card) = self.card.take() else { return };
        if self.rows == 0 {
            // Nothing in it: nothing is drawn.
            self.cells.remove(card);
        } else {
            self.cells[card].at[3] = self.y - self.cells[card].at[1];
            self.y += 6.0;
        }
        if !hint.is_empty() {
            let tall = self.tall(hint, 12.0, self.wide - 8.0);
            let place = [self.x + 4.0, self.y, self.wide - 8.0, tall + 2.0];
            self.push(Cell::new(place, words(12.0, false, true), hint));
            self.y += tall + 4.0;
        }
        self.y += 18.0;
    }

    /// Another row of this height, with a line over it unless it is the first.
    pub(crate) fn row(&mut self, tall: f32) -> Box4 {
        if self.rows > 0 {
            let line = [self.x + 1.0, self.y, self.wide - 2.0, 1.0];
            self.push(Cell::new(line, Look::Line, ""));
        }
        self.rows += 1;
        let place = [self.x, self.y, self.wide, tall];
        self.y += tall;
        place
    }

    /// The same, without a line over it.
    pub(crate) fn row_plain(&mut self, tall: f32) -> Box4 {
        let had = std::mem::replace(&mut self.rows, 0);
        let place = self.row(tall);
        self.rows = had + 1;
        place
    }

    /// A row with its name and what it does; the control goes in what is left
    /// at the right, `side` wide and `high`. Says where.
    pub(crate) fn line(&mut self, label: &str, hint: &str, [side, high]: [f32; 2]) -> Box4 {
        self.places.push((label.into(), self.y));
        // What does not fit beside its name goes under it.
        let apart = side > self.wide * 0.56;
        let room = if apart || side <= 0.0 {
            self.wide - IN * 2.0
        } else {
            self.wide - IN * 3.0 - side
        };
        let name = self.tall(label, 13.5, room).max(19.0);
        let under = self.tall(hint, 12.0, room);
        let said = name + if hint.is_empty() { 0.0 } else { under + 2.0 };
        let tall = if apart {
            12.0 + said + 10.0 + high + 14.0
        } else {
            (said + 26.0).max(high + 20.0).max(52.0)
        };
        let [x, y, wide, _] = self.row(tall);
        let top = if apart {
            y + 12.0
        } else {
            y + (tall - said) / 2.0
        };
        let look = words(13.5, false, false);
        self.push(Cell::new([x + IN, top, room, name], look, label));
        if !hint.is_empty() {
            let place = [x + IN, top + name + 1.0, room, under + 2.0];
            self.push(Cell::new(place, words(12.0, false, true), hint));
        }
        if apart {
            let side = side.min(wide - IN * 2.0);
            [x + IN, top + said + 10.0, side, high]
        } else {
            [x + wide - IN - side, y + (tall - high) / 2.0, side, high]
        }
    }

    pub(crate) fn toggle(&mut self, path: &'static str, usual: bool, label: &str, hint: &str) {
        let on = self.on(path, usual);
        let act = Act::Pref(Pref::Set(path, (!on).into()));
        self.switch(on, act, label, hint);
    }
    /// The whole row turns it.
    pub(crate) fn switch(&mut self, on: bool, act: Act, label: &str, hint: &str) {
        self.places.push((label.into(), self.y));
        let room = self.wide - IN * 3.0 - 40.0;
        let name = self.tall(label, 13.5, room).max(19.0);
        let under = self.tall(hint, 12.0, room);
        let tall = (name + under + 26.0).max(52.0);
        let place = self.row(tall);
        let cell = Cell::new(place, Look::Toggle(name), label).says(hint);
        self.push(cell.chosen(on).does(act));
    }

    /// `says` is how its value is told.
    pub(crate) fn slider(
        &mut self,
        path: &'static str,
        (now, range): (f32, [f32; 3]),
        (label, hint, says): (&str, &str, String),
    ) {
        let side = (self.wide * 0.42).clamp(150.0, 270.0);
        let [x, y, w, h] = self.line(label, hint, [side, 32.0]);
        let part = ((now - range[0]) / (range[1] - range[0])).clamp(0.0, 1.0);
        let track = [x, y, w - 60.0, h];
        let slide = Cell::new(track, Look::Slide(part, false), label).says(&*says);
        self.push(slide.does(Act::Pref(Pref::Slide(path, range))));
        self.push(Cell::new([x + w - 56.0, y, 56.0, h], Look::Side, says));
    }

    /// A few options side by side.
    pub(crate) fn segments(
        &mut self,
        path: &'static str,
        now: &str,
        (label, hint): (&str, &str),
        options: &[(&'static str, &str)],
    ) {
        let wide = options
            .iter()
            .map(|(_, says)| (self.measure)(says, 12.5, 600));
        let wide: Vec<f32> = wide.map(|wide| (wide + 28.0).max(56.0)).collect();
        let whole = wide.iter().sum::<f32>() + 6.0;
        // Under its name, one that is nearly as wide as the card is as wide.
        let room = self.wide - IN * 2.0;
        let fills = whole > self.wide * 0.56 && room - whole < 80.0;
        let side = if fills { room } else { whole };
        let [x, y, w, h] = self.line(label, hint, [side, 34.0]);
        let part = (w - 6.0) / (whole - 6.0);
        self.push(Cell::new([x, y, w, h], Look::Tray, ""));
        let mut from = x + 3.0;
        for ((value, says), wide) in options.iter().zip(wide) {
            let place = [from, y + 3.0, wide * part, h - 6.0];
            let act = Act::Pref(Pref::Set(path, (*value).into()));
            let cell = Cell::new(place, Look::Segment, *says).chosen(*value == now);
            self.push(cell.does(act));
            from += wide * part;
        }
    }

    /// One of a list that opens.
    pub(crate) fn choose(&mut self, choice: Choice, label: &str, hint: &str) {
        let place = self.line(
            label,
            hint,
            [self.wide.mul_add(0.36, 0.0).clamp(150.0, 230.0), 32.0],
        );
        let now = choice.all.iter().find(|(value, _)| *value == choice.now);
        let says = now.or(choice.all.first()).map_or("", |(_, says)| says);
        let cell = Cell::new(place, Look::Drop, says).says(label);
        self.push(cell.does(Act::Menu(Menu::Choices(choice.clone()))));
    }

    /// Where something is written: the field itself while it is, and what it
    /// has otherwise.
    pub(crate) fn field(&mut self, id: &'static str, at: Box4, name: &str, has: &str) {
        self.push(if self.state.writing == id {
            Cell::new(at, Look::Field, name)
        } else {
            let cell = Cell::new(at, Look::Shut(has.into()), name).says(has);
            cell.does(Act::Pref(Pref::Write(id)))
        });
    }

    pub(crate) fn button(&mut self, (label, hint): (&str, &str), says: &str, kind: Kind, act: Act) {
        let wide = ((self.measure)(says, 13.0, 600) + 30.0).max(84.0);
        let place = self.line(label, hint, [wide, 32.0]);
        let look = Look::Button { glyph: "", kind };
        self.push(Cell::new(place, look, says).says(label).does(act));
    }

    /// Options told by a picture of what they do.
    pub(crate) fn scenes(
        &mut self,
        path: &'static str,
        now: &str,
        label: &str,
        options: &[(&'static str, &str, &str, Scene)],
    ) {
        self.places.push((label.into(), self.y));
        let many = if self.wide < 420.0 { 1 } else { options.len() };
        let wide = (self.wide - IN * 2.0 - 10.0 * (many as f32 - 1.0)) / many as f32;
        let hints = options
            .iter()
            .map(|(_, _, hint, _)| self.tall(hint, 11.5, wide - 24.0));
        let hint = hints.fold(0.0, f32::max);
        let one = 84.0 + 10.0 + 20.0 + hint + 12.0;
        let rows = options.len().div_ceil(many) as f32;
        let [x, y, ..] = self.row(38.0 + rows * (one + 10.0) + 6.0);
        let name = [x + IN, y + 12.0, self.wide - IN * 2.0, 20.0];
        self.push(Cell::new(name, words(13.5, false, false), label));
        for (nth, (value, says, hint, scene)) in options.iter().enumerate() {
            let place = [
                x + IN + (nth % many) as f32 * (wide + 10.0),
                y + 40.0 + (nth / many) as f32 * (one + 10.0),
                wide,
                one,
            ];
            let act = Act::Pref(Pref::Set(path, (*value).into()));
            let cell = Cell::new(place, Look::Scene(*scene), *says).says(*hint);
            self.push(cell.chosen(*value == now).does(act));
        }
    }

    /// Several switches of one kind: a glyph and a name each.
    /// The same, where one may stand for several that go together: what is told
    /// in a place and in another. It is on while any of them is.
    pub(crate) fn tells(&mut self, all: &[(&[&'static str], bool, &'static str, &'static str)]) {
        let named: Vec<_> = all
            .iter()
            .map(|(paths, usual, glyph, key)| (paths[0], *usual, *glyph, self.t(key)))
            .collect();
        let first = self.cells.len();
        self.flags(&named);
        for (cell, (paths, usual, ..)) in self.cells[first..]
            .iter_mut()
            .filter(|cell| matches!(cell.look, Look::Flag(_)))
            .zip(all)
        {
            let on = |path: &&str| at(self.now, path).as_bool().unwrap_or(*usual);
            cell.on = Some(paths.iter().any(on));
            if paths.len() > 1 {
                let about = format!("{} {}", cell.on != Some(true), paths.join(" "));
                cell.act = Some(Act::Pref(Pref::Do("tell", about)));
            }
        }
    }

    /// Room for some choices in even rows, each as wide as all of it: none is
    /// left by itself with a hole beside it.
    pub(crate) fn even(&mut self, count: usize, least: f32) -> Vec<[f32; 4]> {
        let most = ((self.wide - IN) / least).floor().clamp(1.0, 4.0) as usize;
        let rows = count.div_ceil(most).max(1);
        let [x, y, ..] = self.row(rows as f32 * 48.0 + 20.0);
        let room = self.wide - IN * 2.0;
        let mut all = Vec::with_capacity(count);
        for row in 0..rows {
            let many = count / rows + usize::from(row < count % rows);
            let wide = (room - 8.0 * (many as f32 - 1.0)) / many as f32;
            all.extend((0..many).map(|nth| {
                let left = x + IN + nth as f32 * (wide + 8.0);
                [left, y + 14.0 + row as f32 * 48.0, wide, 40.0]
            }));
        }
        all
    }

    pub(crate) fn flags(&mut self, all: &[(&'static str, bool, &'static str, &str)]) {
        let places = self.even(all.len(), 176.0);
        for ((path, usual, glyph, says), place) in all.iter().zip(places) {
            let y = place[1];
            self.places.push(((*says).into(), y));
            let on = self.on(path, *usual);
            let act = Act::Pref(Pref::Set(path, (!on).into()));
            let cell = Cell::new(place, Look::Flag(glyph), *says);
            self.push(cell.chosen(on).does(act));
        }
    }

    /// What is folded away until it is asked for. True while it is open.
    pub(crate) fn fold(&mut self, id: &'static str, label: &str, hint: &str) -> bool {
        self.end("");
        self.open();
        let open = self.state.open.contains(id);
        self.places.push((label.into(), self.y));
        let under = self.tall(hint, 12.0, self.wide - 70.0);
        let place = self.row((under + 38.0).max(52.0));
        let cell = Cell::new(place, Look::Fold(open), label).says(hint);
        self.push(cell.does(Act::Pref(Pref::Fold(id))));
        open
    }

    /// A row that leads to another page.
    pub(crate) fn leads(&mut self, label: &str, hint: &str, to: &'static str) {
        let under = self.tall(hint, 12.0, self.wide - 70.0);
        let place = self.row((under + 38.0).max(52.0));
        let cell = Cell::new(place, Look::Leads, label).says(hint);
        self.push(cell.does(Act::Pref(Pref::Go(to))));
    }

    /// Something to know, over the cards.
    pub(crate) fn notice(&mut self, tone: u8, says: &str, act: Option<(&str, Act)>) {
        let button = act
            .as_ref()
            .map_or(0.0, |(says, _)| (self.measure)(says, 13.0, 600) + 28.0);
        let inside = self.card.is_some();
        let less = if inside { IN * 2.0 } else { 0.0 };
        let room = self.wide - less - 60.0 - button;
        let tall = self.tall(says, 12.5, room);
        let high = (tall + 24.0).max(48.0);
        let [x, y] = if inside {
            let [x, y, ..] = self.row(high + 16.0);
            [x + IN, y + 8.0]
        } else {
            [self.x, self.y]
        };
        let wide = if inside {
            self.wide - IN * 2.0
        } else {
            self.wide
        };
        self.push(Cell::new([x, y, wide, high], Look::Told(tone), ""));
        let place = [x + 40.0, y + (high - tall) / 2.0 - 1.0, room, tall + 2.0];
        self.push(Cell::new(place, words(12.5, false, false), says));
        if let Some((says, act)) = act {
            let place = [
                x + wide - button - 8.0,
                y + (high - 32.0) / 2.0,
                button,
                32.0,
            ];
            let look = Look::Button {
                glyph: "",
                kind: Kind::Plain,
            };
            self.push(Cell::new(place, look, says).does(act));
        }
        if !inside {
            self.y += high + 16.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_text_is_broken_where_its_words_are() {
        let wide = |text: &str| text.chars().count() as f32;
        assert_eq!(lines("one two three", 7.0, &wide), 2);
        assert_eq!(lines("one two three", 100.0, &wide), 1);
        assert_eq!(lines("averylongword and", 5.0, &wide), 2);
    }

    #[test]
    fn a_value_inside_others_is_read_and_put() {
        let mut all = json!({ "notchLive": { "media": false } });
        put(&mut all, "notchLive.timer", json!(true));
        put(&mut all, "appNotices.enabled", json!(true));
        assert_eq!(at(&all, "notchLive.media"), &json!(false));
        assert_eq!(at(&all, "notchLive.timer"), &json!(true));
        assert_eq!(at(&all, "appNotices.enabled"), &json!(true));
        assert_eq!(at(&all, "nothing.here"), &Value::Null);
    }
}
