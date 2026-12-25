//! Booki to another PC and from it: what goes in the file, its password, and
//! what one that came has of what there is here.
use super::super::sheet::{Cell, Kind, Look};
use super::build::{words, Build};
use super::profiles::act;
use crate::carry::{Came, Parts};

/// What is being carried, one way or the other.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Carry {
    /// What goes, and what is taken of what came.
    pub parts: Parts,
    /// The password, while it is written and until it is used.
    pub word: String,
    /// A file that is shut, and whether the last password was not its own.
    pub asks: Option<(String, bool)>,
    pub came: Option<Came>,
}
impl Default for Carry {
    fn default() -> Self {
        Self {
            parts: ALL,
            word: String::new(),
            asks: None,
            came: None,
        }
    }
}
pub(crate) const ALL: Parts = Parts {
    look: true,
    dock: true,
    notes: true,
    memory: true,
};
impl Carry {
    pub(crate) fn inside(&self) -> bool {
        self.asks.is_some() || self.came.is_some()
    }
    pub(crate) fn turn(&mut self, part: &str) {
        let parts = &mut self.parts;
        let one = match part {
            "look" => &mut parts.look,
            "dock" => &mut parts.dock,
            "notes" => &mut parts.notes,
            _ => &mut parts.memory,
        };
        *one = !*one;
    }
}

/// One or none of a few, beside each other.
fn choices(to: &mut Build, all: &[(&'static str, bool, &'static str, &'static str)]) {
    let places = to.even(all.len(), 200.0);
    for ((id, on, glyph, key), place) in all.iter().zip(places) {
        let cell = Cell::new(place, Look::Flag(glyph), to.t(key)).chosen(*on);
        to.push(cell.does(act("carry-part", id)));
    }
}

fn word(to: &mut Build, label: &str, hint: &str) {
    let place = to.line(label, hint, [(to.wide * 0.4).min(240.0), 34.0]);
    let dots = "•".repeat(to.state.carry.word.chars().count());
    to.field("carry.word", place, to.t("carry.word"), &dots);
}

/// On the page of the profiles: a file to have it somewhere else.
pub(super) fn section(to: &mut Build) {
    let carry = to.state.carry.clone();
    to.section_that("send", to.t("carry.title"), to.t("carry.hint"));
    let parts = carry.parts;
    choices(
        to,
        &[
            ("look", parts.look, "palette", "carry.look"),
            ("dock", parts.dock, "dock", "carry.dock"),
            ("notes", parts.notes && parts.dock, "note", "carry.notes"),
            ("memory", parts.memory, "sparkles", "carry.memory"),
        ],
    );
    word(to, to.t("carry.word"), to.t("carry.wordHint"));
    let some = parts.look || parts.dock || parts.memory;
    let label = (to.t("carry.save"), to.t("carry.saveHint"));
    if some {
        to.button(
            label,
            to.t("carry.saveDo"),
            Kind::Primary,
            act("carry-out", ""),
        );
    }
    let place = to.row(44.0);
    let opens = Cell::new(place, Look::Leads, to.t("carry.open"));
    to.push(opens.does(act("carry-in", "")));
    to.end(to.t("carry.never"));
}

fn buttons(to: &mut Build, all: &[(&'static str, Kind, &'static str)]) {
    let mut x = to.x;
    for (key, kind, does) in all {
        let says = to.t(key);
        let wide = ((to.measure)(says, 13.0, 600) + 36.0).max(96.0);
        let look = Look::Button {
            glyph: "",
            kind: *kind,
        };
        to.push(Cell::new([x, to.y, wide, 34.0], look, says).does(act(does, "")));
        x += wide + 8.0;
    }
    to.y += 50.0;
}

/// It is shut: its password is asked for.
pub(super) fn asks(to: &mut Build, (file, wrong): &(String, bool)) {
    super::widgets::crumbs(to, to.t("tab.profiles"), to.t("carry.arrives"));
    to.open();
    let name = crate::programs::file_name(file);
    word(to, name, to.t("carry.asks"));
    if *wrong {
        to.notice(3, to.t("carry.wrong"), None);
    }
    to.end("");
    let all = [
        ("carry.openDo", Kind::Primary, "carry-read"),
        ("trash.cancel", Kind::Plain, "back"),
    ];
    buttons(to, &all);
}

/// What it has, and how much of it is on this PC.
pub(super) fn arrived(to: &mut Build, came: &Came) {
    super::widgets::crumbs(to, to.t("tab.profiles"), to.t("carry.arrives"));
    let parts = to.state.carry.parts;
    let mut all = Vec::new();
    if came.look.is_some() {
        all.push(("look", parts.look, "palette", "carry.look"));
    }
    if came.dock.is_some() {
        all.push(("dock", parts.dock, "dock", "carry.dock"));
    }
    if came.notes {
        all.push(("notes", parts.notes && parts.dock, "note", "carry.notes"));
    }
    if came.memory.is_some() {
        all.push(("memory", parts.memory, "sparkles", "carry.memory"));
    }
    if let Some(dock) = &came.dock {
        // It is seen before it is.
        let mut next = to.now.clone();
        if let Some(look) = came.look.as_ref().filter(|_| parts.look) {
            for (key, value) in look {
                next[key] = value.clone();
            }
        }
        if parts.dock {
            next["pinned"] = serde_json::to_value(dock).unwrap_or_default();
        }
        to.stage(&next, 130.0);
        to.y += 18.0;
    }
    to.section_that("tray", to.t("carry.takes"), to.t("carry.takesHint"));
    choices(to, &all);
    to.end("");
    if came.apps > 0 && parts.dock {
        let gone = came.missing.len();
        let here = (came.apps.saturating_sub(gone)).to_string();
        let says = to.words.with("carry.here", "n", &here);
        let says = says.replace("{all}", &came.apps.to_string());
        to.section_that("app", to.t("carry.apps"), &says);
        if gone == 0 {
            to.notice(1, to.t("carry.allHere"), None);
        }
        for (name, group) in came.missing.iter().take(40) {
            let place = to.row(36.0);
            let at = [place[0] + 16.0, place[1] + 9.0, place[2] * 0.6, 18.0];
            to.push(Cell::new(at, words(13.0, false, false), &**name));
            let at = [place[0], place[1], place[2] - 16.0, place[3]];
            to.push(Cell::new(at, Look::Side, &**group));
        }
        to.end(if gone > 0 { to.t("carry.missing") } else { "" });
    }
    let all = [
        ("carry.do", Kind::Primary, "carry-yes"),
        ("trash.cancel", Kind::Plain, "back"),
    ];
    buttons(to, &all);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_goes_and_what_came_fit_and_can_be_chosen() {
        let now = serde_json::to_value(crate::config::Config::default()).unwrap();
        let made = || {
            let mut prefs = super::super::Prefs {
                page: "profiles",
                ..Default::default()
            };
            prefs.facts.profiles = Some(Vec::new());
            prefs
        };
        let mut prefs = made();
        let drawn = |prefs: &super::super::Prefs, wide: f32, lang: &str| {
            let sheet = super::super::tests::drawn(prefs, &now, wide, lang);
            for cell in &sheet.cells {
                assert!(
                    cell.at[0] + cell.at[2] <= wide + 0.5,
                    "{lang} {wide} {cell:?}"
                );
            }
            // The choices fill their rows: none is alone with a hole beside it.
            let flags = sheet.cells.iter();
            let flags = flags.filter(|cell| matches!(cell.look, Look::Flag(_)));
            let ends: Vec<[f32; 2]> = flags.map(|c| [c.at[1], c.at[0] + c.at[2]]).collect();
            let far = ends.iter().map(|end| end[1]).fold(0.0, f32::max);
            for [y, _] in &ends {
                let row = ends.iter().filter(|end| end[0] == *y);
                let end = row.map(|end| end[1]).fold(0.0, f32::max);
                assert!((far - end).abs() < 0.5, "{lang} {wide}: a hole at {y}");
            }
            sheet
        };
        let has = |sheet: &super::super::super::sheet::Sheet, what: &'static str| {
            let does = |cell: &Cell| cell.act == Some(act(what, ""));
            sheet.cells.iter().any(does)
        };
        for wide in [720.0, 1000.0] {
            for lang in ["en", "es", "de", "fr"] {
                let sheet = drawn(&prefs, wide, lang);
                assert!(has(&sheet, "carry-out") && has(&sheet, "carry-in"));
                let mut asks = made();
                asks.carry.asks = Some(("C:/a/Booki.booki".into(), true));
                asks.writing = "carry.word";
                asks.written = "not to be seen".into();
                let sheet = drawn(&asks, wide, lang);
                assert!(has(&sheet, "carry-read"));
                assert!(!sheet
                    .cells
                    .iter()
                    .any(|cell| cell.name.contains("not to be")));
                let mut came = made();
                came.carry.came = Some(Came {
                    look: json!({ "theme": "dark" }).as_object().cloned(),
                    dock: Some(Vec::new()),
                    notes: true,
                    apps: 3,
                    missing: vec![("Rare".into(), "Mine".into())],
                    ..Default::default()
                });
                let sheet = drawn(&came, wide, lang);
                assert!(has(&sheet, "carry-yes"));
                assert!(sheet.cells.iter().any(|cell| cell.name == "Rare"));
            }
        }
        // None of it is no file.
        for part in ["look", "dock", "memory"] {
            prefs.carry.turn(part);
        }
        assert!(!has(&drawn(&prefs, 900.0, "en"), "carry-out"));
    }
}
