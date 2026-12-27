//! The first steps: the apps that are used the most, how the dock looks and
//! where it goes. The dock itself changes with each thing that is pressed.
use super::super::pins;
use super::super::sheet::{Act, Cell, Kind, Look, Scene};
use super::super::tiles::{stand, Picture};
use super::build::{words, Build};
use super::{Pref, Shelf};
use crate::config::PinnedApp;

/// As many as can be told apart at once.
const MOST: usize = 12;

fn act(what: &'static str, about: &str) -> Act {
    Act::Pref(Pref::Do(what, about.into()))
}

/// The apps that are offered, the most used first: their name, their path and
/// whether they are on the dock. And whether they are known to be the most
/// used.
fn offered(shelf: &Shelf, all: &[PinnedApp]) -> (Vec<(String, String, bool)>, bool) {
    let there = |path: &str| pins::same(all, path, &shelf.keys).is_some();
    let mut apps: Vec<_> = shelf.apps.iter().filter(|one| !one.tool).collect();
    let knows = apps.iter().filter(|one| one.used.is_some()).count() >= 4;
    // By what they are used, and not by whether they are chosen: one that is
    // pressed stays where it is.
    apps.sort_by_key(|one| {
        let used = one.used.unwrap_or(usize::MAX);
        (
            used,
            std::cmp::Reverse(one.minutes),
            !one.open,
            one.name.to_lowercase(),
        )
    });
    let few = apps.into_iter().take(MOST);
    let few = few.map(|one| (one.name.clone(), one.path.clone(), there(&one.path)));
    (few.collect(), knows)
}

/// One more app, after the last one there is before the first line; or away.
pub(crate) fn turn(all: &mut Vec<PinnedApp>, name: &str, path: &str, shelf: &Shelf) {
    if let Some(id) = pins::same(all, path, &shelf.keys) {
        pins::remove(all, &id);
        return;
    }
    let end = all.iter().position(|pin| pin.kind == "separator");
    let end = end.unwrap_or(all.len());
    pins::add(all, None, name, path, "app");
    if let Some(pin) = all.pop() {
        all.insert(end.min(all.len()), pin);
    }
}

pub(super) fn page(to: &mut Build) {
    to.title("sparkles", to.t("start.title"), to.t("start.hint"));
    let step = to.state.step.min(2);
    let part = (to.wide - 16.0) / 3.0;
    for (nth, key) in ["start.apps", "start.look", "start.ready"]
        .into_iter()
        .enumerate()
    {
        let x = to.x + nth as f32 * (part + 8.0);
        let bar = [x, to.y, part, 5.0];
        to.push(Cell::new(
            bar,
            Look::Bar(if nth <= step { 1.0 } else { 0.0 }, None),
            "",
        ));
        let place = [x, to.y + 9.0, part, 18.0];
        let look = Look::Words {
            size: 12.0,
            bold: nth == step,
            quiet: nth != step,
            middle: true,
        };
        to.push(Cell::new(place, look, to.t(key)));
    }
    to.y += 44.0;
    let go = match step {
        0 => apps(to),
        1 => look(to),
        _ => ready(to),
    };
    to.end("");
    let wide = ((to.measure)(&go, 13.0, 600) + 60.0).max(160.0);
    let place = [to.x + to.wide - wide, to.y, wide, 36.0];
    let kind = Kind::Primary;
    let next = Cell::new(place, Look::Button { glyph: "", kind }, go);
    to.push(next.does(act("start-step", &(step + 1).to_string())));
    if step > 0 {
        let says = to.t("start.back");
        let wide = (to.measure)(says, 13.0, 600) + 40.0;
        let kind = Kind::Quiet;
        let back = [to.x, to.y, wide, 36.0];
        let back = Cell::new(back, Look::Button { glyph: "", kind }, says);
        to.push(back.does(act("start-step", &(step - 1).to_string())));
    }
    to.y += 56.0;
}

fn head(to: &mut Build, title: &str, hint: &str) {
    let place = [to.x, to.y, to.wide, 24.0];
    to.push(Cell::new(place, words(17.0, true, false), title));
    to.y += 26.0;
    if !hint.is_empty() {
        let tall = to.tall(hint, 12.5, to.wide);
        let place = [to.x, to.y, to.wide, tall + 2.0];
        to.push(Cell::new(place, words(12.5, false, true), hint));
        to.y += tall + 8.0;
    }
    to.y += 6.0;
}

fn apps(to: &mut Build) -> String {
    let all: Vec<PinnedApp> = serde_json::from_value(to.now["pinned"].clone()).unwrap_or_default();
    let many = all.iter().filter(|pin| pin.kind == "app").count();
    let shelf = to.state.facts.shelf.clone();
    let (offers, knows) = shelf.map_or((Vec::new(), true), |shelf| offered(&shelf, &all));
    let title = to.t(if knows {
        "start.appsTitle"
    } else {
        "start.appsFew"
    });
    head(to, title, to.t("start.appsHint"));
    let row = ((to.wide + 10.0) / 112.0).floor().clamp(3.0, 6.0) as usize;
    let side = (to.wide - 10.0 * (row as f32 - 1.0)) / row as f32;
    // Their places are kept while they are being read.
    let count = if offers.is_empty() {
        MOST
    } else {
        offers.len()
    };
    for nth in 0..count {
        let x = to.x + (nth % row) as f32 * (side + 10.0);
        let y = to.y + (nth / row) as f32 * 102.0;
        let place = [x, y, side, 92.0];
        let Some((name, path, on)) = offers.get(nth) else {
            to.push(Cell::new(place, Look::Way, ""));
            continue;
        };
        let cell = Cell::new(place, Look::Way, &**name).chosen(*on);
        to.push(cell.does(act("start-app", path)));
        let face = [x + (side - 40.0) / 2.0, y + 16.0, 40.0, 40.0];
        let look = Look::Face(Picture::Of(path.clone()), stand(name, path, "app"));
        to.push(Cell::new(face, look, ""));
        if *on {
            let mark = [x + side - 24.0, y + 8.0, 16.0, 16.0];
            to.push(Cell::new(mark, Look::Mark("check", Kind::Primary), ""));
        }
    }
    to.y += count.div_ceil(row) as f32 * 102.0 + 10.0;
    to.words.with("start.go", "n", &many.to_string())
}

fn look(to: &mut Build) -> String {
    head(to, to.t("start.lookTitle"), "");
    super::look::whole_looks(to);
    to.end("");
    head(to, to.t("start.whereTitle"), "");
    to.open();
    super::pages::place(to);
    to.t("start.next").into()
}

fn ready(to: &mut Build) -> String {
    head(to, to.t("start.readyTitle"), to.t("start.readyHint"));
    let now = to.now.clone();
    to.stage(&now, 170.0);
    to.y += 14.0;
    to.open();
    let starts = to.state.facts.autostart == Some(true);
    let (label, hint) = (to.t("be.autostart"), to.t("setup.startHint"));
    to.switch(starts, act("autostart", ""), label, hint);
    let hides = to.text("autoHideMode", "smart");
    let ways = [
        ("off", to.t("beh.never"), to.t("beh.neverHint"), Scene::Dock),
        (
            "smart",
            to.t("beh.covered"),
            to.t("beh.coveredHint"),
            Scene::Covered,
        ),
        (
            "edge",
            to.t("beh.idle"),
            to.t("beh.idleHint"),
            Scene::Attached,
        ),
    ];
    to.scenes("autoHideMode", hides, to.t("beh.hide"), &ways);
    to.end("");
    to.section_that("sparkles", to.t("mind.title"), to.t("mind.hint"));
    super::mind::mind(to);
    head(to, to.t("start.parts"), to.t("start.partsHint"));
    to.open();
    super::parts::flags(to);
    to.t("start.end").into()
}

#[cfg(test)]
mod tests {
    use super::super::apps::Offer;
    use super::super::tests::drawn;
    use super::super::Prefs;
    use super::*;

    fn shelf() -> Shelf {
        let offer = |name: &str, used: Option<usize>, tool: bool| Offer {
            name: name.into(),
            path: format!("C:/{name}.exe"),
            key: name.to_lowercase(),
            used,
            tool,
            ..Default::default()
        };
        let mut apps: Vec<Offer> = (0..20)
            .map(|nth| offer(&format!("App{nth}"), (nth < 9).then(|| 9 - nth), false))
            .collect();
        apps.push(offer("Regedit", Some(0), true));
        let keys = apps.iter().map(|one| (one.path.clone(), one.key.clone()));
        Shelf {
            keys: keys.collect(),
            apps,
            ..Default::default()
        }
    }

    #[test]
    fn the_most_used_go_first_and_stay_in_their_place_when_chosen() {
        let (shelf, mut all) = (shelf(), Vec::new());
        pins::add(&mut all, None, "", "", "separator");
        pins::add(&mut all, None, "", "", "trash");
        let (before, knows) = offered(&shelf, &all);
        assert!(knows && before.len() == MOST);
        assert_eq!((before[0].0.as_str(), before[0].2), ("App8", false));
        turn(&mut all, "App8", "C:/App8.exe", &shelf);
        turn(&mut all, "App3", "C:/App3.exe", &shelf);
        let kinds: Vec<&str> = all.iter().map(|pin| pin.kind.as_str()).collect();
        assert_eq!(kinds, ["app", "app", "separator", "trash"]);
        let (after, _) = offered(&shelf, &all);
        assert!(after[0].2 && after[0].0 == "App8");
        turn(&mut all, "App8", "C:/App8.exe", &shelf);
        assert_eq!(all[0].name, "App3");
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn each_step_fits_and_goes_on() {
        let now = serde_json::to_value(crate::config::Config::default()).unwrap();
        for lang in ["en", "es", "pt", "fr", "de"] {
            for wide in [720.0, 960.0, 1600.0] {
                for step in 0..3 {
                    let mut prefs = Prefs {
                        page: "start",
                        step,
                        ..Default::default()
                    };
                    prefs.facts.shelf = Some(shelf());
                    prefs.facts.autostart = Some(false);
                    let sheet = drawn(&prefs, &now, wide, lang);
                    for cell in &sheet.cells {
                        let [x, _, w, _] = cell.at;
                        assert!(x >= 0.0 && x + w <= wide + 0.5, "{lang} {wide} {cell:?}");
                    }
                    let goes = act("start-step", &(step + 1).to_string());
                    assert!(sheet
                        .cells
                        .iter()
                        .any(|cell| cell.act.as_ref() == Some(&goes)));
                    let ways = sheet.cells.iter().filter(|cell| cell.look == Look::Way);
                    assert_eq!(ways.count(), if step == 0 { MOST } else { 0 });
                }
            }
        }
    }
}
