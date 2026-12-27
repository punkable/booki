//! The page of a folder where it is put in order: how, what would go where,
//! what is left out by hand, and only then the button that does it. What is
//! asked to OpenCode is told whole before it is asked.
use super::flyout::{On, WIDE};
use super::notes::{Button, Note};
use super::sheet::{Act, Cell, Files, Kind, Look, Sheet};
use super::tiles::{stand, Picture};
use super::words::Words;
use crate::clock;
use crate::native_text;
use crate::sorts::{self, By, Done, Goes, No, Seen};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

const PAD: f32 = 12.0;
const INNER: f32 = WIDE - PAD * 2.0;
/// How many of a folder are seen before asking for the rest.
const FEW: usize = 4;
/// From here on it is offered where the folder is, and not only in its menu.
pub(crate) const MESSY: usize = 12;

/// What can be done there.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Sort {
    /// To this page, from the folder that is open.
    Open,
    Leave,
    By(By),
    /// One file, or all of a folder, is moved or not.
    One(usize),
    All(String),
    Unfold(String),
    /// The clearer names, or those they have.
    Names,
    Ask,
    Put,
    /// What was last done in this folder is undone.
    Undo(String),
}

/// How it goes with OpenCode.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) enum Asked {
    #[default]
    Not,
    Thinks,
    Failed(String),
    Told,
}

#[derive(Default, Debug)]
pub(crate) struct Sorting {
    pub by: By,
    pub seen: Option<Result<Seen, No>>,
    pub goes: Vec<Goes>,
    pub asked: Asked,
    /// What OpenCode said, while something else is looked at.
    pub minded: Vec<Goes>,
    /// Which question the answer belongs to.
    pub number: u32,
    pub unfolded: BTreeSet<String>,
    /// The files keep the names they have.
    pub plainly: bool,
    pub last: Option<Done>,
    pub works: bool,
}

const fn said(size: f32, bold: bool, quiet: bool, middle: bool) -> Look {
    Look::Words {
        size,
        bold,
        quiet,
        middle,
    }
}

impl Sorting {
    fn many(&self) -> usize {
        self.goes.iter().filter(|one| one.on).count()
    }
    pub(crate) fn seen(&self) -> Option<&Seen> {
        self.seen.as_ref()?.as_ref().ok()
    }

    /// What would go where, as it is chosen now.
    fn plan(&mut self, words: &Words, offset: i64) {
        self.goes = match (self.by, self.seen()) {
            (_, None) => Vec::new(),
            (By::Kind, Some(seen)) => sorts::by_kind(seen, &|key| words.get(key).to_string()),
            (By::Month, Some(seen)) => {
                sorts::by_month(seen, clock::now_ms().max(0) as u64 / 1_000, offset)
            }
            (By::Names, Some(_)) => self.minded.clone(),
        };
    }

    pub(crate) fn found(&mut self, seen: Result<Seen, No>, words: &Words, offset: i64) {
        self.seen = Some(seen);
        self.plan(words, offset);
    }

    pub(crate) fn answered(&mut self, told: &[String], answer: Result<Value, String>) {
        let goes = answer.and_then(|answer| {
            let seen = self.seen().ok_or("answer")?;
            let goes = sorts::answered(&answer, told, seen);
            (!goes.is_empty()).then_some(goes).ok_or("answer".into())
        });
        match goes {
            Ok(goes) => {
                self.minded = goes;
                self.asked = Asked::Told;
                if self.by == By::Names {
                    self.goes = self.minded.clone();
                }
            }
            Err(error) => self.asked = Asked::Failed(error),
        }
    }

    /// What is done, with the names that were chosen.
    pub(crate) fn chosen(&self) -> Vec<Goes> {
        let goes = self.goes.iter().cloned().map(|mut one| {
            one.called = one.called.filter(|_| !self.plainly);
            one
        });
        goes.collect()
    }

    /// Only what changes here. False when it is for the stage to do.
    pub(crate) fn change(&mut self, what: &Sort, words: &Words, offset: i64) -> bool {
        match what {
            Sort::By(by) if *by == self.by => {}
            Sort::By(by) => {
                self.by = *by;
                self.unfolded.clear();
                self.plan(words, offset);
            }
            Sort::One(at) => {
                if let Some(one) = self.goes.get_mut(*at) {
                    one.on = !one.on;
                }
            }
            Sort::All(into) => {
                let own = |one: &&mut Goes| one.into == *into;
                let on = !self.goes.iter().any(|one| one.into == *into && one.on);
                self.goes.iter_mut().filter(own).for_each(|one| one.on = on);
            }
            Sort::Unfold(into) => {
                if !self.unfolded.remove(into) {
                    self.unfolded.insert(into.clone());
                }
            }
            Sort::Names => self.plainly = !self.plainly,
            _ => return false,
        }
        true
    }

    /// `path`: where the folder is.
    pub(crate) fn sheet(&self, (path, name): (&str, &str), on: &On) -> Sheet {
        let words = on.words;
        let mut cells = Vec::new();
        let back = [PAD - 4.0, 12.0, 30.0, 32.0];
        let back = Cell::new(
            back,
            Look::Icon("chevron-left"),
            words.get("next.backFolder"),
        );
        cells.push(back.does(Act::Sort(Sort::Leave)).stays());
        let shut = [WIDE - 42.0, 12.0, 32.0, 32.0];
        let shut = Cell::new(shut, Look::Icon("x"), words.get("stack.close"));
        cells.push(shut.does(Act::Close).stays());
        let title = words.with("sort.title", "name", name);
        let at = [PAD + 30.0, 8.0, INNER - 74.0, 22.0];
        cells.push(Cell::new(at, said(15.5, true, false, false), &*title).stays());
        let loose = self.seen().map(|seen| seen.loose.len());
        let says = match loose {
            Some(1) => words.get("sort.looseOne").to_string(),
            Some(many) => words.with("sort.loose", "n", &many.to_string()),
            None => String::new(),
        };
        let at = [PAD + 30.0, 30.0, INNER - 74.0, 17.0];
        cells.push(Cell::new(at, said(12.0, false, true, false), says).stays());
        let mut y = 56.0;

        let open = loose.is_some_and(|many| many > 0);
        if open {
            cells.push(Cell::new([PAD, y, INNER, 34.0], Look::Tray, "").stays());
            let part = (INNER - 6.0) / By::ALL.len() as f32;
            for (nth, by) in By::ALL.into_iter().enumerate() {
                let key = match by {
                    By::Kind => "sort.kind",
                    By::Month => "sort.month",
                    By::Names => "sort.names",
                };
                let at = [PAD + 3.0 + nth as f32 * part, y + 3.0, part, 28.0];
                let one = Cell::new(at, Look::Segment, words.get(key));
                let one = one.chosen(by == self.by).does(Act::Sort(Sort::By(by)));
                cells.push(one.stays());
            }
            y += 44.0;
        }
        let top = y;
        if let Some(done) = &self.last {
            y = self.undoes(&mut cells, y, done, path, on);
        }
        y = match &self.seen {
            None => {
                let look = said(12.5, false, true, true);
                let at = [PAD, y, INNER, 44.0];
                cells.push(Cell::new(at, look, words.get("overhaul.loading")));
                y + 50.0
            }
            Some(Err(no)) => {
                let says = match no {
                    No::System => "sort.noSystem",
                    No::Program => "sort.noProgram",
                    No::Project => "sort.noProject",
                    No::Gone => "overhaul.failed",
                };
                tells(&mut cells, y, words.get(says), on)
            }
            Some(Ok(seen)) if seen.loose.is_empty() => {
                let bed = [PAD + (INNER - 64.0) / 2.0, y, 64.0, 64.0];
                cells.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
                let at = [PAD, y + 60.0, INNER, 40.0];
                let look = said(12.5, false, true, true);
                cells.push(Cell::new(at, look, words.get("sort.nothing")));
                y + 106.0
            }
            Some(Ok(seen)) => match self.by == By::Names && self.asked != Asked::Told {
                true => self.asks(&mut cells, y, seen, on),
                false => self.list(&mut cells, y, seen, (path, on)),
            },
        };
        let long = y - top;
        let known = self.by != By::Names || self.asked == Asked::Told;
        let acts = open && known && !self.goes.is_empty();
        let foot = if acts { 56.0 } else { PAD };
        let tall = (top + long + foot)
            .min(on.tallest.min(520.0))
            .max(180.0)
            .ceil();
        if acts {
            self.foot(&mut cells, tall, on);
        }
        Sheet {
            title,
            size: [WIDE, tall],
            cells,
            view: [top, tall - top - foot],
            long,
            comes: super::sheet::Comes::Unfolds,
            ..Default::default()
        }
    }

    /// It was put in order before, and that can be taken back.
    fn undoes(&self, cells: &mut Vec<Cell>, y: f32, done: &Done, path: &str, on: &On) -> f32 {
        let words = on.words;
        cells.push(Cell::new([PAD, y, INNER, 44.0], Look::Told(1), ""));
        let undo = words.get("act.undo");
        let long = (on.measure)(undo, 13.0, 600) + 28.0;
        let when = words.ago(clock::now_ms(), done.at);
        let says = words.with("sort.was", "time", &when);
        let says = says.replace("{n}", &done.moved.len().to_string());
        let at = [PAD + 40.0, y, INNER - long - 56.0, 44.0];
        cells.push(Cell::new(at, said(12.5, false, false, false), says));
        let at = [PAD + INNER - long - 8.0, y + 7.0, long, 30.0];
        let look = Look::Button {
            glyph: "",
            kind: Kind::Plain,
        };
        let does = Act::Sort(Sort::Undo(path.into()));
        cells.push(Cell::new(at, look, undo).does(does));
        y + 54.0
    }

    /// What would be asked, whole, before it is.
    fn asks(&self, cells: &mut Vec<Cell>, mut y: f32, seen: &Seen, on: &On) -> f32 {
        let words = on.words;
        if self.asked == Asked::Thinks {
            cells.push(Cell::new([PAD, y + 14.0, INNER, 26.0], Look::Dots, ""));
            let at = [PAD, y + 46.0, INNER, 22.0];
            let look = said(12.5, false, true, true);
            cells.push(Cell::new(at, look, words.get("sort.thinks")));
            return y + 82.0;
        }
        if let Asked::Failed(error) = &self.asked {
            let key = match error.as_str() {
                "key" | "off" | "secret" | "long" => format!("help.{error}"),
                "answer" => "sort.unsure".into(),
                _ => "help.failed".into(),
            };
            y = tells(cells, y, words.get(&key), on);
        }
        y = lines(cells, y, words.get("sort.namesHint"), (13.0, false), on);
        if !on.mute.is_empty() {
            y = tells(cells, y, words.get(on.mute), on);
        }
        let ready = on.mute.is_empty();
        let (label, does) = match ready {
            true => ("sort.ask", Act::Sort(Sort::Ask)),
            false => ("m.settings", Act::Settings(Some("mind".into()))),
        };
        let look = Look::Button {
            glyph: if ready { "sparkles" } else { "settings" },
            kind: Kind::Primary,
        };
        let long = (on.measure)(words.get(label), 13.0, 600) + 52.0;
        let at = [PAD, y + 4.0, long, 34.0];
        cells.push(Cell::new(at, look, words.get(label)).does(does));
        y += 50.0;
        if !ready {
            return y;
        }
        let (about, told) = sorts::asks(seen, native_text::current());
        let folders = about["folders"].as_array().map_or(0, Vec::len);
        let says = words.with("sort.sends", "n", &told.len().to_string());
        let says = says.replace("{m}", &folders.to_string());
        cells.push(Cell::new(
            [PAD, y, 15.0, 15.0],
            Look::Mark("shield", Kind::Primary),
            "",
        ));
        let room = INNER - 24.0;
        let tall = ((on.measure)(&says, 12.0, 400) / (room - 8.0))
            .ceil()
            .max(1.0)
            * 16.0;
        let at = [PAD + 24.0, y - 1.0, room, tall + 2.0];
        cells.push(Cell::new(at, said(12.0, false, true, false), says));
        y += tall + 10.0;
        let folders = about["folders"].as_array().into_iter().flatten();
        let folders = folders
            .filter_map(Value::as_str)
            .map(|name| format!("{name}\\"));
        for name in told.into_iter().chain(folders) {
            let at = [PAD + 24.0, y, room, 18.0];
            cells.push(Cell::new(at, said(12.0, false, false, false), name));
            y += 19.0;
        }
        y + 4.0
    }

    /// Each folder that is to be, and what goes in it.
    fn list(&self, cells: &mut Vec<Cell>, mut y: f32, seen: &Seen, of: (&str, &On)) -> f32 {
        let (path, on) = of;
        let words = on.words;
        if self.goes.iter().any(|one| one.called.is_some()) {
            let at = [PAD, y, INNER - 60.0, 26.0];
            let look = said(12.5, false, false, false);
            cells.push(Cell::new(at, look, words.get("sort.clearer")));
            let at = [PAD + INNER - 42.0, y + 2.0, 40.0, 22.0];
            let switch = Cell::new(at, Look::Switch, words.get("sort.clearer"));
            cells.push(switch.chosen(!self.plainly).does(Act::Sort(Sort::Names)));
            y += 36.0;
        }
        for (into, all) in sorts::folders(&self.goes) {
            let some = all.iter().filter(|at| self.goes[**at].on).count();
            let open = self.unfolded.contains(into);
            let there = seen.folders.iter().any(|own| own == into);
            let head = Cell::new([PAD + 28.0, y, INNER - 28.0, 34.0], Look::Sorted, into);
            let head = head.says(match there {
                true => some.to_string(),
                false => format!("{} · {some}", words.get("sort.new")),
            });
            let head = match all.len() > FEW {
                true => head.chosen(open).does(Act::Sort(Sort::Unfold(into.into()))),
                false => head,
            };
            cells.push(head);
            let tick = Cell::new([PAD + 2.0, y + 8.0, 18.0, 18.0], Look::Tick, into);
            let tick = tick.chosen(some > 0);
            cells.push(tick.does(Act::Sort(Sort::All(into.into()))));
            y += 36.0;
            let shown = if open { all.len() } else { all.len().min(FEW) };
            for at in &all[..shown] {
                let one = &self.goes[*at];
                let new = one.called.as_ref().filter(|_| !self.plainly);
                let tall = if new.is_some() { 38.0 } else { 28.0 };
                let itself = Path::new(path).join(&one.name);
                let itself = itself.to_string_lossy().into_owned();
                let face = Look::Sorts(
                    Picture::Of(itself.clone()),
                    stand(&one.name, &itself, "file"),
                );
                let place = [PAD + 28.0, y, INNER - 28.0, tall];
                let row = Cell::new(place, face, new.unwrap_or(&one.name).as_str());
                let row = match new {
                    Some(_) => row.says(&*one.name),
                    None => row,
                };
                let act = Act::Sort(Sort::One(*at));
                cells.push(row.chosen(one.on).does(act.clone()));
                let tick = [PAD + 2.0, y + (tall - 18.0) / 2.0, 18.0, 18.0];
                let tick = Cell::new(tick, Look::Tick, &*one.name);
                cells.push(tick.chosen(one.on).does(act));
                y += tall;
            }
            if shown < all.len() {
                let more = words.with("sort.more", "n", &(all.len() - shown).to_string());
                let at = [PAD + 28.0, y, INNER - 28.0, 26.0];
                let cell = Cell::new(at, Look::Crumb(false), more);
                cells.push(cell.does(Act::Sort(Sort::Unfold(into.into()))));
                y += 28.0;
            }
            y += 6.0;
        }
        let stay = seen.loose.len().saturating_sub(self.goes.len());
        if stay > 0 {
            let says = match (self.goes.is_empty(), stay) {
                (true, _) => words.get("sort.none").to_string(),
                (_, 1) => words.get("sort.stayOne").to_string(),
                _ => words.with("sort.stay", "n", &stay.to_string()),
            };
            y = lines(cells, y, &says, (12.0, true), on);
        }
        y
    }

    /// What does it, always in sight.
    fn foot(&self, cells: &mut Vec<Cell>, tall: f32, on: &On) {
        let words = on.words;
        let y = tall - 46.0;
        let many = self.many();
        let put = match many {
            1 => words.get("sort.putOne").to_string(),
            _ => words.with("sort.put", "n", &many.to_string()),
        };
        let mut end = WIDE - PAD;
        let mut button = |says: &str, kind: Kind, act: Option<Act>| {
            let long = (on.measure)(says, 13.0, 600) + 32.0;
            end -= long;
            let glyph = "";
            let cell = Cell::new([end, y, long, 34.0], Look::Button { glyph, kind }, says);
            cells.push(match act {
                Some(act) => cell.does(act).stays(),
                None => cell.stays(),
            });
            end -= 8.0;
        };
        let does = (many > 0 && !self.works).then_some(Act::Sort(Sort::Put));
        let kind = match does {
            Some(_) => Kind::Primary,
            None => Kind::Plain,
        };
        button(&put, kind, does);
        let leave = Some(Act::Sort(Sort::Leave));
        button(words.get("sort.leave"), Kind::Quiet, leave);
        let at = [PAD + 2.0, y, end - PAD - 6.0, 34.0];
        let says = words.get("sort.safe");
        cells.push(Cell::new(at, said(12.0, false, true, false), says).stays());
    }
}

/// Some words, in as many lines as they take.
fn lines(cells: &mut Vec<Cell>, y: f32, says: &str, how: (f32, bool), on: &On) -> f32 {
    let (size, quiet) = how;
    let many = ((on.measure)(says, size, 400) / (INNER - 14.0))
        .ceil()
        .max(1.0);
    let tall = many * (size + 4.5) + 2.0;
    let look = said(size, false, quiet, false);
    cells.push(Cell::new([PAD + 2.0, y, INNER - 4.0, tall], look, says));
    y + tall + 8.0
}

/// Something to know, on its own plate.
fn tells(cells: &mut Vec<Cell>, y: f32, says: &str, on: &On) -> f32 {
    let room = INNER - 58.0;
    let many = ((on.measure)(says, 12.5, 400) / (room - 8.0))
        .ceil()
        .max(1.0);
    let tall = many * 17.0 + 22.0;
    cells.push(Cell::new([PAD, y, INNER, tall], Look::Told(2), ""));
    let at = [PAD + 42.0, y + 11.0, room, tall - 20.0];
    cells.push(Cell::new(at, said(12.5, false, false, false), says));
    y + tall + 10.0
}

/// "34 files in 5 folders", and the way back.
pub(crate) fn told(done: &Done, left: usize, words: &Words) -> Note {
    let folders: BTreeSet<_> = done
        .moved
        .iter()
        .filter_map(|[is, _]| Path::new(is).parent())
        .collect();
    let many = done.moved.len().to_string();
    let says = match done.moved.len() {
        0 => return Note::failed(words.get("files.failed")),
        1 => words.get("sort.doneOne").to_string(),
        _ => words.with("sort.done", "n", &many),
    };
    let detail = match left {
        0 if folders.len() == 1 => String::new(),
        0 => words.with("sort.inFolders", "n", &folders.len().to_string()),
        _ => words.with("sort.left", "n", &left.to_string()),
    };
    let undo = Act::Files(Files::Unsort(done.folder.clone()));
    let undo = Button::new("undo", words.get("act.undo"), undo);
    let mut note = Note::done("check", says).says(detail).with(undo);
    // It can be undone from the folder later, too.
    note.stays = Some(Duration::from_secs(8));
    note
}

#[cfg(test)]
mod tests {
    use super::super::flyout::tests::drawn_with;
    use super::super::words::words;
    use super::*;
    use crate::sorts::Loose;
    use serde_json::json;

    fn sorting(names: &[&str]) -> Sorting {
        let loose = names.iter().map(|name| Loose {
            name: (*name).into(),
            modified: 1_766_000_000,
        });
        let seen = Seen {
            loose: loose.collect(),
            folders: vec!["Images".into()],
        };
        let mut new = Sorting::default();
        new.found(Ok(seen), words("en"), 0);
        new
    }
    fn drawn(sorting: &Sorting) -> Sheet {
        drawn_with(|on| sorting.sheet(("C:/Users/me/Downloads", "Downloads"), on))
    }
    fn says(sheet: &Sheet, text: &str) -> bool {
        sheet
            .cells
            .iter()
            .any(|cell| cell.name.contains(text) || cell.detail.contains(text))
    }

    #[test]
    fn what_goes_where_is_seen_and_left_out_before_it_is_done() {
        let names = [
            "a.png", "b.png", "c.png", "d.png", "e.png", "f.pdf", "g.what",
        ];
        let mut one = sorting(&names);
        let sheet = drawn(&one);
        for text in [
            "Images",
            "Documents",
            "New · 1",
            "Put 6 in order",
            "and 1 more",
        ] {
            assert!(says(&sheet, text), "{text}: {:#?}", sheet.cells);
        }
        assert!(!says(&sheet, "g.what") && says(&sheet, "One stays"));
        // With nothing to do there is no button that does nothing.
        let none = drawn(&sorting(&["g.what", "h.what"]));
        assert!(says(&none, "tell apart") && !says(&none, "Put"));
        let change = |one: &mut Sorting, what: Sort| assert!(one.change(&what, words("en"), 0));
        change(&mut one, Sort::All("Images".into()));
        assert!(says(&drawn(&one), "Put it in order"));
        change(&mut one, Sort::One(5));
        let sheet = drawn(&one);
        assert!(!sheet
            .cells
            .iter()
            .any(|cell| cell.act == Some(Act::Sort(Sort::Put))));
        change(&mut one, Sort::All("Images".into()));
        change(&mut one, Sort::Unfold("Images".into()));
        assert!(says(&drawn(&one), "e.png") && one.many() == 5);
    }

    #[test]
    fn nothing_is_asked_before_what_goes_is_told() {
        let mut one = sorting(&["luz_dic.pdf", "oc_sk_0123456789abcdefghij.txt"]);
        one.change(&Sort::By(By::Names), words("en"), 0);
        let sheet = drawn(&one);
        assert!(says(&sheet, "luz_dic.pdf") && says(&sheet, "Images\\"));
        assert!(!says(&sheet, "oc_sk"), "what is not told is not said to be");
        let has =
            |sheet: &Sheet, act: Act| sheet.cells.iter().any(|cell| cell.act == Some(act.clone()));
        assert!(has(&sheet, Act::Sort(Sort::Ask)));
        assert!(!has(&sheet, Act::Sort(Sort::Put)));
        let told = ["luz_dic.pdf".to_string()];
        one.answered(&told, Ok(json!({ "goes": "what" })));
        assert!(matches!(one.asked, Asked::Failed(_)));
        one.answered(
            &told,
            Ok(json!({ "goes": [[0, "Bills", "Light, December"]] })),
        );
        let sheet = drawn(&one);
        assert!(says(&sheet, "Light, December.pdf") && says(&sheet, "luz_dic.pdf"));
        assert!(has(&sheet, Act::Sort(Sort::Put)));
        assert_eq!(
            one.chosen()[0].called.as_deref(),
            Some("Light, December.pdf")
        );
        one.change(&Sort::Names, words("en"), 0);
        assert!(one.chosen()[0].called.is_none() && !says(&drawn(&one), "Light"));
        // What was answered is there after looking at something else.
        one.change(&Sort::By(By::Kind), words("en"), 0);
        one.change(&Sort::By(By::Names), words("en"), 0);
        assert!(one.goes.len() == 1 && one.asked == Asked::Told);
        // Without a key it is told how, and nothing can be sent.
        one.asked = Asked::Not;
        let sheet = drawn_with(|on| {
            let on = On {
                mute: "help.key",
                ..*on
            };
            one.sheet(("C:/D", "D"), &on)
        });
        assert!(has(&sheet, Act::Settings(Some("mind".into()))));
        assert!(!has(&sheet, Act::Sort(Sort::Ask)) && !says(&sheet, "luz_dic"));
    }

    #[test]
    fn a_folder_that_is_not_to_be_touched_says_why() {
        let mut one = Sorting::default();
        one.found(Err(No::Project), words("en"), 0);
        let sheet = drawn(&one);
        assert!(sheet.cells.iter().any(|cell| cell.look == Look::Told(2)));
        assert!(!sheet.cells.iter().any(|cell| cell.look == Look::Segment));
        one.found(Ok(Seen::default()), words("en"), 0);
        assert!(drawn(&one)
            .cells
            .iter()
            .any(|cell| cell.look == Look::Logo("brand:asleep")));
    }

    #[test]
    fn it_is_told_how_many_and_undone_from_there() {
        let done = Done {
            folder: "C:/D".into(),
            moved: vec![["a/x".into(), "x".into()], ["b/y".into(), "y".into()]],
            ..Default::default()
        };
        let note = told(&done, 3, words("en"));
        assert!(note.text.contains('2') && note.detail.contains('3'));
        let undo = Act::Files(Files::Unsort("C:/D".into()));
        assert_eq!(note.buttons[0].act, undo);
        assert!(told(&Done::default(), 3, words("en")).error);
    }
}
