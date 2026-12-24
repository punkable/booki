//! The panel of the programs that have an update: one after another, each
//! with how it goes.
use super::gauge::{button, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::tiles::{stand, Picture};
use super::words::Words;
use crate::plugin_tools::AppUpdate;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum New {
    One(String),
    All,
    /// Not this version.
    Skip(String),
    /// What nobody opens by hand, there or folded away.
    Parts,
    Look,
}

#[derive(Default)]
pub(crate) struct Fresh {
    /// None while winget looks; an error when it is not here.
    pub list: Option<Result<Vec<AppUpdate>, String>>,
    /// By their ids. The first one is at work.
    pub queue: VecDeque<String>,
    pub done: HashSet<String>,
    pub failed: HashMap<String, String>,
    pub parts: bool,
    /// What went wrong while they all were updated.
    pub all: bool,
}

pub(crate) fn key(update: &AppUpdate) -> String {
    format!("{}@{}", update.id, update.available)
}

impl Fresh {
    /// The ones to show: first those on the dock, last the components.
    pub(crate) fn shown(&self, ignored: &[String], on_dock: &HashSet<&str>) -> Vec<&AppUpdate> {
        let all = self.list.iter().flatten().flatten();
        let mut all: Vec<&AppUpdate> = all
            .filter(|one| !ignored.contains(&key(one)) && !self.done.contains(&one.id))
            .collect();
        let rank = |one: &AppUpdate| match &one.path {
            _ if one.component => 2,
            Some(path) if on_dock.contains(path.as_str()) => 0,
            _ => 1,
        };
        all.sort_by_key(|one| (rank(one), one.name.to_lowercase()));
        all
    }

    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        ignored: &[String],
        on_dock: &HashSet<&str>,
        words: &Words,
    ) -> f32 {
        match &self.list {
            None => return nothing(cells, y, words.get("overhaul.loading")),
            Some(Err(_)) => {
                y = nothing(cells, y, words.get("perr.appInstaller"));
                let store = "ms-windows-store://pdp/?ProductId=9NBLGGH4NNS1";
                let place = [PAD, y, INNER, 34.0];
                let says = words.get("plugins.appInstaller");
                let get = Act::Launch(store.into(), Vec::new());
                cells.push(button(place, "", Kind::Primary, says).does(get));
                return y + 42.0;
            }
            Some(Ok(_)) => {}
        }
        let shown = self.shown(ignored, on_dock);
        if shown.is_empty() {
            let mark = [PAD + INNER / 2.0 - 14.0, y + 6.0, 28.0, 28.0];
            cells.push(Cell::new(mark, Look::Mark("check", Kind::Primary), ""));
            return nothing(cells, y + 34.0, words.get("up.none"));
        }
        let many = words.with("up.some", "n", &shown.len().to_string());
        let look = said(13.0, true, false, false);
        cells.push(Cell::new([PAD, y, INNER - 130.0, 34.0], look, many));
        let place = [PAD + INNER - 126.0, y + 1.0, 126.0, 32.0];
        if self.all {
            let look = said(12.5, false, true, true);
            cells.push(Cell::new(place, look, words.get("up.working")));
        } else {
            let all = button(place, "", Kind::Primary, words.get("up.all"));
            cells.push(all.does(Act::New(New::All)));
        }
        y += 42.0;
        let (parts, apps): (Vec<_>, Vec<_>) = shown.into_iter().partition(|one| one.component);
        for one in apps {
            y = self.row(cells, y, one, words);
        }
        if !parts.is_empty() {
            let says = words.with("up.parts", "n", &parts.len().to_string());
            let look = Look::Row {
                glyph: "cpu",
                kind: Kind::Quiet,
                next: !self.parts,
            };
            let place = [PAD - 4.0, y, INNER + 8.0, 34.0];
            cells.push(Cell::new(place, look, says).does(Act::New(New::Parts)));
            y += 38.0;
            for one in parts.into_iter().filter(|_| self.parts) {
                y = self.row(cells, y, one, words);
            }
        }
        y
    }

    fn row(&self, cells: &mut Vec<Cell>, y: f32, one: &AppUpdate, words: &Words) -> f32 {
        cells.push(Cell::new([PAD, y, INNER, 52.0], Look::Plate, ""));
        let icon = [PAD + 10.0, y + 12.0, 28.0, 28.0];
        match &one.path {
            Some(path) => {
                let look = Look::Face(Picture::Of(path.clone()), stand(&one.name, path, "app"));
                cells.push(Cell::new(icon, look, ""));
            }
            None => {
                let glyph = if one.component { "cpu" } else { "app" };
                let place = [PAD + 15.0, y + 17.0, 18.0, 18.0];
                cells.push(Cell::new(place, Look::Mark(glyph, Kind::Quiet), ""));
            }
        }
        let failed = self.failed.get(&one.id);
        let at = self.queue.iter().position(|id| *id == one.id);
        let unknown = one.current.is_empty() || one.current.eq_ignore_ascii_case("unknown");
        let sub = match failed {
            _ if at == Some(0) => words.get("up.working").to_string(),
            Some(why) if at.is_none() => why.clone(),
            _ if unknown => words.with("up.newVersion", "v", &one.available),
            _ => format!("{} → {}", one.current, one.available),
        };
        let room = INNER - 48.0 - 126.0;
        let name = [PAD + 48.0, y + 8.0, room, 18.0];
        cells.push(Cell::new(name, said(13.0, true, false, false), &*one.name));
        let look = said(11.5, false, true, false);
        cells.push(Cell::new([PAD + 48.0, y + 26.0, room, 16.0], look, sub));
        if at.is_none() {
            let again = failed.is_some();
            let says = words.get(if again { "focus.retry" } else { "up.one" });
            let place = [PAD + INNER - 122.0, y + 11.0, 84.0, 30.0];
            let go = button(place, "", Kind::Plain, says).says(&*one.name);
            cells.push(go.does(Act::New(New::One(one.id.clone()))));
            let place = [PAD + INNER - 34.0, y + 11.0, 28.0, 30.0];
            let skip = Cell::new(place, Look::Icon("eye-off"), words.get("up.skip"));
            cells.push(skip.says(&*one.name).does(Act::New(New::Skip(key(one)))));
        } else if at > Some(0) {
            let place = [PAD + INNER - 40.0, y, 30.0, 52.0];
            cells.push(Cell::new(place, Look::Side, "…"));
        }
        y + 58.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn update(id: &str, component: bool, path: Option<&str>) -> AppUpdate {
        AppUpdate {
            name: id.into(),
            id: id.into(),
            current: "1.0".into(),
            available: "2.0".into(),
            component,
            path: path.map(str::to_string),
        }
    }
    fn drawn(fresh: &Fresh, ignored: &[String]) -> Vec<Cell> {
        let mut cells = Vec::new();
        let dock = HashSet::from(["C:/z.exe"]);
        fresh.cells(&mut cells, 0.0, ignored, &dock, words("en"));
        cells
    }

    #[test]
    fn those_on_the_dock_come_first_and_components_are_folded() {
        let mut fresh = Fresh {
            list: Some(Ok(vec![
                update("Lib", true, None),
                update("App", false, None),
                update("Zed", false, Some("C:/z.exe")),
                update("Old", false, None),
            ])),
            ..Default::default()
        };
        let dock = HashSet::from(["C:/z.exe"]);
        let ignored = vec!["Old@2.0".to_string()];
        let names = |fresh: &Fresh| -> Vec<String> {
            let shown = fresh.shown(&ignored, &dock);
            shown.iter().map(|one| one.name.clone()).collect()
        };
        assert_eq!(names(&fresh), ["Zed", "App", "Lib"]);
        let one = |cells: &[Cell], name: &str| cells.iter().any(|cell| cell.name == name);
        assert!(!one(&drawn(&fresh, &ignored), "Lib"));
        fresh.parts = true;
        assert!(one(&drawn(&fresh, &ignored), "Lib"));
        fresh.done.insert("Zed".into());
        assert_eq!(names(&fresh), ["App", "Lib"]);
    }

    #[test]
    fn one_at_work_offers_nothing_and_one_that_failed_says_why() {
        let fresh = Fresh {
            list: Some(Ok(vec![
                update("A", false, None),
                update("B", false, None),
                update("C", false, None),
            ])),
            queue: VecDeque::from(["A".to_string(), "B".to_string()]),
            failed: HashMap::from([("C".to_string(), "No network".to_string())]),
            ..Default::default()
        };
        let cells = drawn(&fresh, &[]);
        let says = |text: &str| cells.iter().filter(|cell| cell.name == text).count();
        assert_eq!(
            (says("Updating…"), says("Update"), says("Retry")),
            (1, 0, 1)
        );
        assert_eq!(says("No network"), 1);
    }
}
