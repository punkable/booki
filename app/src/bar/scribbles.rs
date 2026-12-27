//! The panel of the notes: several of them, and one to write in. They are
//! kept as the pages keep them: `notes`, `note` (the first) and `activeNote`.
use super::cards::Style;
use super::gauge::{said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::Words;
use serde_json::{json, Value};

const MOST: usize = 50;

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Scribble {
    New,
    /// Write in this one.
    Open(String),
    /// Once to ask, and again to do it.
    Gone,
    /// What was left unsaved by a page: have it back, or not.
    Recover(bool),
}

#[derive(Default)]
pub(crate) struct Scribbles {
    /// Which one is written in.
    pub id: String,
    /// What is written is not kept yet.
    pub unsaved: bool,
    /// Its deletion was asked for once.
    pub sure: bool,
    /// A text that was not saved, and is not what the note says.
    pub lost: Option<String>,
    /// It could not be kept: what is written stays until it can.
    pub failed: bool,
    /// How tall what is written is.
    pub tall: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Note {
    pub id: String,
    pub text: String,
    pub at: i64,
}

pub(crate) fn notes(style: &Value) -> Vec<Note> {
    let text = |value: &Value| value.as_str().unwrap_or("").to_string();
    let all = style["notes"].as_array().into_iter().flatten();
    let all: Vec<Note> = all
        .filter(|one| one["id"].is_string())
        .take(MOST)
        .map(|one| Note {
            id: text(&one["id"]),
            text: text(&one["text"]),
            at: one["at"].as_f64().unwrap_or(0.0) as i64,
        })
        .collect();
    if !all.is_empty() {
        return all;
    }
    // One from before there were several.
    vec![Note {
        id: "main".into(),
        text: text(&style["note"]),
        at: 0,
    }]
}

/// The one that is written in: the chosen one, or the newest.
pub(crate) fn active(style: &Value) -> Note {
    let all = notes(style);
    let chosen = all
        .iter()
        .find(|note| style["activeNote"] == note.id.as_str());
    let newest = || all.iter().rev().max_by_key(|note| note.at);
    chosen.or_else(newest).cloned().unwrap_or(Note {
        id: "main".into(),
        text: String::new(),
        at: 0,
    })
}

/// Its first line.
fn title(text: &str) -> &str {
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).unwrap_or("")
}

/// Under which name its unsaved text is kept.
pub(crate) fn draft_key(widget: &str, note: &str) -> String {
    if note == "main" {
        widget.into()
    } else {
        format!("{widget}:{note}")
    }
}

fn button(at: super::sheet::Box4, glyph: &'static str, kind: Kind, says: &str) -> Cell {
    Cell::new(at, Look::Button { glyph, kind }, says)
}

fn keep(style: &mut Value, all: &[Note], active: &str) {
    if !style.is_object() {
        *style = json!({});
    }
    let one = |note: &Note| json!({ "id": note.id, "text": note.text, "at": note.at });
    style["note"] = all.first().map_or("", |note| note.text.as_str()).into();
    style["notes"] = all.iter().map(one).collect();
    style["activeNote"] = active.into();
}

pub(crate) fn write(style: &mut Value, id: &str, text: &str, now: i64) -> bool {
    let mut all = notes(style);
    let Some(note) = all.iter_mut().find(|note| note.id == id) else {
        return false;
    };
    if note.text == text {
        return false;
    }
    (note.text, note.at) = (text.into(), now);
    keep(style, &all, id);
    true
}

/// One more, with this in it.
pub(crate) fn add(style: &mut Value, text: &str, now: i64) -> bool {
    apply(&Scribble::New, style, now, format!("n{now:x}"))
        && write(style, &active(style).id, text.trim(), now)
}

/// Do it on what the widget keeps. Says whether something changed.
pub(crate) fn apply(what: &Scribble, style: &mut Value, now: i64, id: String) -> bool {
    let mut all = notes(style);
    match what {
        // An empty one is as good as new.
        Scribble::New => match all.iter().find(|note| note.text.trim().is_empty()) {
            Some(empty) => {
                let empty = empty.id.clone();
                keep(style, &all, &empty);
            }
            None if all.len() < MOST => {
                all.push(Note {
                    id: id.clone(),
                    text: String::new(),
                    at: now,
                });
                keep(style, &all, &id);
            }
            None => return false,
        },
        Scribble::Open(id) => keep(style, &all, id),
        Scribble::Gone => {
            let gone = active(style).id;
            all.retain(|note| note.id != gone);
            if all.is_empty() {
                all.push(Note {
                    id: "main".into(),
                    text: String::new(),
                    at: 0,
                });
            }
            let next = all.iter().rev().max_by_key(|note| note.at);
            let next = next.map_or(String::new(), |note| note.id.clone());
            keep(style, &all, &next);
        }
        Scribble::Recover(_) => return false,
    }
    true
}

impl Scribbles {
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        (style, written): (&Style, &str),
        measure: &dyn Fn(&str) -> f32,
        words: &Words,
    ) -> f32 {
        let does = |what: Scribble| Act::Scribble(what);
        let whole = style.whole();
        let all = notes(&whole);
        let now = active(&whole);
        let (mut x, end) = (PAD, PAD + INNER);
        for note in &all {
            let on = note.id == now.id;
            let name = title(if on { written } else { &note.text });
            let name = if name.is_empty() {
                words.get("notes.untitled")
            } else {
                name
            };
            let wide = (measure(name) + 24.0).clamp(48.0, 130.0);
            if x + wide > end {
                (x, y) = (PAD, y + 34.0);
            }
            let kind = if on { Kind::Primary } else { Kind::Plain };
            let cell = button([x, y, wide, 28.0], "", kind, name).chosen(on);
            cells.push(cell.does(does(Scribble::Open(note.id.clone()))));
            x += wide + 6.0;
        }
        y += 38.0;
        if let Some(lost) = &self.lost {
            cells.push(Cell::new([PAD, y, INNER, 96.0], Look::Told(2), ""));
            let place = [PAD + 40.0, y + 8.0, INNER - 50.0, 34.0];
            let look = said(12.0, true, false, false);
            cells.push(Cell::new(place, look, words.get("notes.recoveryFound")));
            let place = [PAD + 40.0, y + 40.0, INNER - 50.0, 17.0];
            cells.push(Cell::new(
                place,
                said(12.0, false, true, false),
                title(lost),
            ));
            let half = (INNER - 56.0) / 2.0;
            for (nth, (key, back)) in [("notes.restoreDraft", true), ("notes.discardDraft", false)]
                .into_iter()
                .enumerate()
            {
                let place = [PAD + 40.0 + nth as f32 * (half + 6.0), y + 60.0, half, 28.0];
                let cell = button(place, "", Kind::Plain, words.get(key));
                cells.push(cell.does(does(Scribble::Recover(back))));
            }
            y += 106.0;
        }
        let tall = (self.tall + 24.0).max(230.0);
        let paper = Cell::new(
            [PAD, y, INNER, tall],
            Look::Paper,
            words.get("w.notesEmpty"),
        );
        cells.push(paper);
        y += tall + 8.0;
        if self.sure || self.failed {
            let place = [PAD + 2.0, y, INNER - 44.0, 30.0];
            let says = if self.failed {
                "status.saveError"
            } else {
                "notes.deleteConfirm"
            };
            cells.push(Cell::new(
                place,
                said(11.5, false, true, false),
                words.get(says),
            ));
        }
        let key = if self.sure {
            "notes.deleteConfirm"
        } else {
            "notes.delete"
        };
        let place = [PAD + INNER - 32.0, y, 30.0, 30.0];
        let gone = Cell::new(place, Look::Icon("trash"), words.get(key));
        cells.push(gone.chosen(self.sure).does(does(Scribble::Gone)));
        y + 36.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(style: &Value) -> Vec<String> {
        notes(style).into_iter().map(|note| note.id).collect()
    }

    #[test]
    fn a_note_from_before_there_were_several_is_the_first() {
        let mut style = json!({ "note": "old", "color": "#fff" });
        assert_eq!(active(&style).text, "old");
        assert!(write(&mut style, "main", "new", 5));
        assert!(!write(&mut style, "main", "new", 6), "it says that already");
        assert_eq!(style["note"], "new");
        assert_eq!(style["color"], "#fff");
        assert!(!write(&mut style, "gone", "x", 7));
    }

    #[test]
    fn notes_are_added_chosen_and_taken_away() {
        let mut style = json!({ "note": "one" });
        assert!(apply(&Scribble::New, &mut style, 10, "b".into()));
        assert_eq!(
            (ids(&style), active(&style).id),
            (vec!["main".into(), "b".into()], "b".to_string())
        );
        assert!(apply(&Scribble::New, &mut style, 11, "c".into()));
        assert_eq!(ids(&style).len(), 2, "the empty one is used");
        apply(&Scribble::Open("main".into()), &mut style, 0, String::new());
        assert_eq!(active(&style).text, "one");
        apply(&Scribble::Gone, &mut style, 0, String::new());
        assert_eq!(ids(&style), ["b"]);
        apply(&Scribble::Gone, &mut style, 0, String::new());
        assert_eq!(
            (ids(&style), active(&style).text),
            (vec!["main".to_string()], String::new())
        );
    }

    #[test]
    fn the_unsaved_text_of_an_old_note_is_found_under_the_widget() {
        assert_eq!(draft_key("w", "main"), "w");
        assert_eq!(draft_key("w", "n1"), "w:n1");
        assert_eq!(title("\n  \n hello \nmore"), "hello");
    }
}
