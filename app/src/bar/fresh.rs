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
    /// These, by the names people give them; none is all. They are looked for
    /// first if they were not.
    Named(Vec<String>),
    /// The ones that wait do not begin; the one at work ends.
    Stop,
    /// Not this version.
    Skip(String),
    /// Those that were sent away, offered again.
    Again,
    /// What nobody opens by hand, there or folded away.
    Parts,
    Look,
}

/// It goes on with its panel shut.
#[derive(Default)]
pub(crate) struct Fresh {
    /// None while winget looks; an error when it is not here.
    pub list: Option<Result<Vec<AppUpdate>, String>>,
    /// By their ids. The first one is at work.
    pub queue: VecDeque<String>,
    /// How far the download of that one is; None while it is put in its place.
    pub part: Option<f32>,
    /// By their keys: a newer version of one is told again.
    pub done: HashSet<String>,
    pub failed: HashMap<String, String>,
    pub parts: bool,
    /// Asked for by name while winget still looks.
    pub wants: Option<Vec<String>>,
    /// How many were asked for since nothing was going on.
    pub many: usize,
    /// Of those, the ones that went wrong, and whether Windows is to start
    /// again for one of them.
    pub bad: usize,
    pub restart: bool,
    /// UniGetUI, if this PC has it.
    pub other: Option<String>,
}

pub(crate) fn key(update: &AppUpdate) -> String {
    format!("{}@{}", update.id, update.available)
}

impl Fresh {
    pub(crate) fn named(&self, id: &str) -> Option<&AppUpdate> {
        self.list
            .iter()
            .flatten()
            .flatten()
            .find(|one| one.id == id)
    }

    /// The update of an app of the dock, by what it starts or by its name.
    pub(crate) fn of(&self, path: &str, name: &str, ignored: &[String]) -> Option<&AppUpdate> {
        let slash = |path: &str| path.replace('\\', "/").to_lowercase();
        let its = |one: &&AppUpdate| {
            let same = one.path.as_deref().map(slash) == Some(slash(path)) && !path.is_empty();
            same || one.name.eq_ignore_ascii_case(name.trim())
        };
        let mut all = self
            .list
            .iter()
            .flatten()
            .flatten()
            .filter(|one| !one.component);
        let left =
            |one: &&AppUpdate| !ignored.contains(&key(one)) && !self.done.contains(&key(one));
        all.find(|one| its(one) && left(one))
    }

    /// The ones that are called so: "Chrome" is "Google Chrome" too.
    pub(crate) fn called(&self, names: &[String], ignored: &[String]) -> Vec<String> {
        let words = |name: &str| {
            let plain = name.to_lowercase();
            let all = plain.split(|c: char| !c.is_alphanumeric());
            let all: Vec<String> = all.filter(|one| !one.is_empty()).map(Into::into).collect();
            all
        };
        let its = |one: &&AppUpdate| {
            let there = words(&one.name);
            let mut asked = names.iter().map(|name| words(name));
            names.is_empty()
                || asked
                    .any(|asked| !asked.is_empty() && asked.iter().all(|word| there.contains(word)))
        };
        let all = self.shown(ignored, &HashSet::new()).into_iter();
        all.filter(its).map(|one| one.id.clone()).collect()
    }

    /// Which one is at work: its place among those that were asked for, how
    /// many they are, and how far all of it is.
    pub(crate) fn goes(&self) -> Option<(usize, usize, f32)> {
        self.queue.front()?;
        let many = self.many.max(self.queue.len());
        let nth = many - self.queue.len();
        let part = self.part.map_or(0.85, |part| part * 0.8);
        Some((nth + 1, many, (nth as f32 + part) / many as f32))
    }
    /// The ones to show: first those on the dock, last the components.
    pub(crate) fn shown(&self, ignored: &[String], on_dock: &HashSet<&str>) -> Vec<&AppUpdate> {
        let all = self.list.iter().flatten().flatten();
        let mut all: Vec<&AppUpdate> = all
            .filter(|one| !ignored.contains(&key(one)) && !self.done.contains(&key(one)))
            .collect();
        let rank = |one: &AppUpdate| match &one.path {
            _ if one.component => 2,
            Some(path) if on_dock.contains(path.as_str()) => 0,
            _ => 1,
        };
        // The one at work and those that wait, in their turn, before the rest.
        let turn = |one: &AppUpdate| self.queue.iter().position(|id| *id == one.id);
        all.sort_by_key(|one| {
            let turn = turn(one).unwrap_or(usize::MAX);
            (turn, rank(one), one.name.to_lowercase())
        });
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
            let bed = [PAD + INNER / 2.0 - 56.0, y, 112.0, 112.0];
            cells.push(Cell::new(bed, Look::Logo("brand:thumb"), ""));
            y = nothing(cells, y + 106.0, words.get("up.none"));
            return self.rest(cells, y, ignored, words);
        }
        if let Some((nth, many, part)) = self.goes() {
            // All of it in one look, and the way to stop.
            cells.push(Cell::new([PAD, y, INNER, 62.0], Look::Plate, ""));
            let name = self.queue.front().and_then(|id| self.named(id));
            let name = name.map_or("", |one| one.name.as_str());
            let says = words.with("up.goes", "name", name);
            let room = INNER - 116.0;
            let place = [PAD + 14.0, y + 10.0, room, 18.0];
            cells.push(Cell::new(place, said(13.0, true, false, false), says));
            let of = words.with("up.of", "n", &nth.to_string());
            let of = of.replace("{all}", &many.to_string());
            let place = [PAD + 14.0, y + 28.0, room, 16.0];
            cells.push(Cell::new(place, said(11.5, false, true, false), of));
            if self.queue.len() > 1 {
                let place = [PAD + INNER - 94.0, y + 11.0, 82.0, 30.0];
                let stop = button(place, "", Kind::Plain, words.get("up.stop"));
                cells.push(stop.does(Act::New(New::Stop)));
            }
            let place = [PAD + 14.0, y + 50.0, INNER - 28.0, 4.0];
            cells.push(Cell::new(place, Look::Bar(part, None), ""));
            y += 72.0;
        } else {
            let many = words.with("up.some", "n", &shown.len().to_string());
            let look = said(15.0, true, false, false);
            cells.push(Cell::new([PAD + 2.0, y, INNER - 140.0, 34.0], look, many));
            let place = [PAD + INNER - 132.0, y + 1.0, 132.0, 32.0];
            let all = button(place, "download", Kind::Primary, words.get("up.all"));
            cells.push(all.does(Act::New(New::All)));
            y += 44.0;
        }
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
        self.rest(cells, y, ignored, words)
    }

    /// Those that were sent away, and the program that knows of more.
    fn rest(&self, cells: &mut Vec<Cell>, mut y: f32, ignored: &[String], words: &Words) -> f32 {
        let all = self.list.iter().flatten().flatten();
        let away = all.filter(|one| ignored.contains(&key(one))).count();
        let other = self.other.as_ref().map(|path| {
            let opens = Act::Launch(path.clone(), Vec::new());
            ("external", words.get("up.uniget").to_string(), opens)
        });
        let again = (away > 0).then(|| {
            let says = words.with("up.again", "n", &away.to_string());
            ("eye", says, Act::New(New::Again))
        });
        for (glyph, says, does) in [again, other].into_iter().flatten() {
            let look = Look::Row {
                glyph,
                kind: Kind::Quiet,
                next: false,
            };
            let place = [PAD - 4.0, y, INNER + 8.0, 34.0];
            cells.push(Cell::new(place, look, says).does(does));
            y += 36.0;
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
            _ if at == Some(0) => match self.part {
                Some(part) => {
                    let percent = format!("{:.0}", part * 100.0);
                    words.with("up.downloads", "n", &percent)
                }
                None => words.get("up.installs").to_string(),
            },
            _ if at.is_some() => words.get("up.waits").to_string(),
            Some(why) => why.clone(),
            _ if unknown => words.with("up.newVersion", "v", &one.available),
            _ => format!("{} → {}", one.current, one.available),
        };
        // At work, or waiting, it has no buttons.
        let room = INNER - 48.0 - if at.is_some() { 14.0 } else { 126.0 };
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
        } else if at == Some(0) {
            let bar = Look::Bar(self.part.unwrap_or(1.0), None);
            let place = [PAD + 48.0, y + 45.0, INNER - 62.0, 3.0];
            cells.push(Cell::new(place, bar, ""));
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
        fresh.done.insert("Zed@2.0".into());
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
            many: 2,
            failed: HashMap::from([("C".to_string(), "No network".to_string())]),
            ..Default::default()
        };
        let cells = drawn(&fresh, &[]);
        let says = |text: &str| cells.iter().filter(|cell| cell.name == text).count();
        assert_eq!(
            (
                says("Installing…"),
                says("Update"),
                says("Retry"),
                says("Waiting")
            ),
            (1, 0, 1, 1)
        );
        assert_eq!(
            (says("Updating A"), says("1 of 2"), says("Stop")),
            (1, 1, 1)
        );
        assert_eq!(says("No network"), 1);
    }

    #[test]
    fn an_app_of_the_dock_finds_its_update_and_all_of_it_goes_forward() {
        let mut fresh = Fresh {
            list: Some(Ok(vec![
                update("Zed", false, Some("C:\\Menu\\Zed.lnk")),
                update("Runtime", true, None),
            ])),
            ..Default::default()
        };
        let id = |fresh: &Fresh, path: &str, name: &str, away: &[String]| {
            fresh.of(path, name, away).map(|one| one.id.clone())
        };
        assert_eq!(
            id(&fresh, "c:/menu/zed.lnk", "My editor", &[]).as_deref(),
            Some("Zed")
        );
        assert_eq!(id(&fresh, "C:/zed.exe", "zed", &[]).as_deref(), Some("Zed"));
        assert_eq!(id(&fresh, "", "Runtime", &[]), None, "nobody opens it");
        assert_eq!(id(&fresh, "", "zed", &["Zed@2.0".into()]), None);
        assert!(fresh.goes().is_none());
        fresh.queue = VecDeque::from(["Zed".to_string(), "B".to_string(), "C".to_string()]);
        fresh.many = 4;
        let before = fresh.goes().unwrap();
        fresh.part = Some(0.5);
        let half = fresh.goes().unwrap();
        fresh.queue.pop_front();
        fresh.part = Some(0.0);
        let next = fresh.goes().unwrap();
        assert_eq!((before.0, before.1, next.0), (2, 4, 3));
        assert!(
            half.2 < before.2 && before.2 < next.2,
            "installing is after downloading"
        );
    }
}
