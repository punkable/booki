//! The pages of what Booki tells and of what it learns.
use super::super::sheet::{Act, Cell, Kind, Look};
use super::super::tiles::{stand, Picture};
use super::super::words::Words;
use super::build::{at, words, Build, IN};
use super::pages::chosen_apps;
use super::{Pref, Program};
use serde_json::Value;

/// Something Booki did by itself, as it is said.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Deed {
    pub id: i64,
    pub glyph: &'static str,
    /// The app it is about, by its name and its path.
    pub app: Option<(String, String)>,
    pub title: String,
    pub detail: String,
    pub when: String,
    pub undone: bool,
    pub back: bool,
    /// The person did it, and not Booki.
    pub mine: bool,
}

/// What it has understood of how this PC is used.
#[derive(serde::Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Learned {
    pub days: u32,
    /// An app, its path and the hour it is opened at.
    pub hours: Vec<(String, String, u8)>,
    /// One, or "@headphones", and the one that comes after with its path.
    pub pairs: Vec<(String, String, String)>,
    pub dismissed: usize,
    /// How many of its last suggestions were right, and out of how many.
    pub score: Option<(usize, usize)>,
}

fn face(name: &str, path: &str, place: [f32; 4]) -> Cell {
    let picture = Picture::Of(path.into());
    Cell::new(place, Look::Face(picture, stand(name, path, "app")), "")
}

/// Rows of what it did, each with its way back.
pub(super) fn deeds(to: &mut Build, all: &[Deed]) {
    for one in all {
        let (says, was) = match one.mine {
            true => (to.t("activity.back"), to.t("activity.wentBack")),
            false => (to.t("activity.putBack"), to.t("activity.undone")),
        };
        let button = if one.back && !one.undone {
            (to.measure)(says, 13.0, 600) + 46.0
        } else if one.undone {
            (to.measure)(was, 12.0, 400) + 26.0
        } else {
            0.0
        };
        let when = (to.measure)(&one.when, 12.0, 400) + 14.0;
        let room = to.wide - 62.0 - when - button - 32.0;
        let title = to.tall(&one.title, 13.0, room);
        let under = to.tall(&one.detail, 12.0, room);
        let high = (title + under + 24.0).max(52.0);
        let [x, y, wide, _] = to.row(high);
        let place = [x + 16.0, y + (high - 28.0) / 2.0, 28.0, 28.0];
        match &one.app {
            Some((name, path)) => to.push(face(name, path, place)),
            None => {
                let place = [x + 21.0, y + (high - 18.0) / 2.0, 18.0, 18.0];
                to.push(Cell::new(place, Look::Mark(one.glyph, Kind::Quiet), ""));
            }
        }
        let top = y + (high - title - under) / 2.0;
        let name = [x + 56.0, top, room, title];
        to.push(Cell::new(name, words(13.0, false, false), &*one.title));
        if !one.detail.is_empty() {
            let place = [x + 56.0, top + title, room, under + 1.0];
            to.push(Cell::new(place, words(12.0, false, true), &*one.detail));
        }
        let place = [x + wide - IN - 12.0 - button - when, y, when, high];
        to.push(Cell::new(place, Look::Side, &*one.when));
        let place = [
            x + wide - IN - button,
            y + (high - 32.0) / 2.0,
            button,
            32.0,
        ];
        if one.undone {
            let look = words(12.0, false, true);
            to.push(Cell::new(place, look, was));
        } else if one.back {
            let look = Look::Button {
                glyph: "undo",
                kind: Kind::Plain,
            };
            let act = Act::Pref(Pref::Do("put-back", one.id.to_string()));
            to.push(Cell::new(place, look, says).says(&*one.title).does(act));
        }
    }
}

/// A line in a card with nothing else to say.
/// Nothing yet: she sleeps until there is.
fn asleep(to: &mut Build, says: &str) {
    let tall = to.tall(says, 12.5, to.wide - 104.0);
    let high = (tall + 32.0).max(72.0);
    let [x, y, wide, _] = to.row(high);
    let bed = [x + IN, y + (high - 56.0) / 2.0, 56.0, 56.0];
    to.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
    let place = [x + 88.0, y + (high - tall) / 2.0, wide - 104.0, tall + 2.0];
    to.push(Cell::new(place, words(12.5, false, true), says));
}

pub(super) fn empty(to: &mut Build, says: &str) {
    let tall = to.tall(says, 12.5, to.wide - 32.0);
    let [x, y, wide, _] = to.row(tall + 32.0);
    let place = [x + 16.0, y + 16.0, wide - 32.0, tall + 2.0];
    to.push(Cell::new(place, words(12.5, false, true), says));
}

/// What Booki has done by itself, with its way back.
pub(super) fn activity(to: &mut Build) {
    to.title("clock", to.t("activity.title"), to.t("activity.desc"));
    to.open();
    let all = to.state.facts.deeds.clone().unwrap_or_default();
    if all.is_empty() {
        asleep(to, to.t("activity.empty"));
    } else {
        deeds(to, &all);
        let says = to.t("activity.clear");
        let wide = (to.measure)(says, 13.0, 600) + 28.0;
        let [x, y, ..] = to.row(48.0);
        let look = Look::Button {
            glyph: "",
            kind: Kind::Plain,
        };
        let act = Act::Pref(Pref::Do("forget-deeds", String::new()));
        to.push(Cell::new([x + IN, y + 8.0, wide, 32.0], look, says).does(act));
    }
    to.end("");
}

/// What other apps say, on the notch and on their icons.
pub(super) fn others(to: &mut Build) {
    let on = to.on("appNotices.enabled", false);
    let badges = to.on("appNotices.badges", false);
    let codes = to.on("appNotices.codes", false);
    to.section("bell", to.t("appNotice.title"));
    for (key, on, name, hint) in [
        ("enabled", on, "appNotice.toggle", "appNotice.hint"),
        ("badges", badges, "appNotice.badges", "appNotice.badgesHint"),
        ("codes", codes, "codes.toggle", "codes.hint"),
    ] {
        let act = Act::Pref(Pref::Do("app-notices", key.into()));
        to.switch(on, act, to.t(name), to.t(hint));
    }
    let access = to.state.facts.access.as_deref().unwrap_or("allowed");
    if (on || badges || codes) && access != "allowed" {
        if access == "denied" {
            let page = "ms-settings:privacy-notifications";
            let act = Act::Launch(page.into(), Vec::new());
            let goes = Some((to.t("appNotice.permit"), act));
            to.notice(2, to.t("appNotice.denied"), goes);
        } else {
            to.notice(2, to.t("appNotice.unavailable"), None);
        }
    }
    if on && access == "allowed" {
        let kept = at(to.now, "appNotices.apps")
            .as_array()
            .into_iter()
            .flatten();
        let kept: Vec<Program> = kept
            .filter_map(|one| {
                let id = one["id"].as_str()?;
                Some(Program {
                    id: id.into(),
                    name: one["name"].as_str().unwrap_or(id).into(),
                    // Windows knows an app by an id that is also where its
                    // icon is.
                    path: format!("shell:AppsFolder\\{id}"),
                })
            })
            .collect();
        let texts = (
            "appNotices",
            to.t("appNotice.which"),
            to.t("appNotice.whichHint"),
            to.t("appNotice.nobody"),
        );
        chosen_apps(to, texts, &kept, &to.state.facts.senders);
        let hint = to.t("appNotice.textHint");
        to.toggle("appNotices.showText", true, to.t("appNotice.text"), hint);
    }
    if on {
        to.end(to.t("appNotice.windowsHint"));
    }
}

pub(super) fn learning(to: &mut Build) {
    to.title("lightbulb", to.t("learn.title"), to.t("learn.hint"));
    let learns = to.on("usageRecommendationsEnabled", true);
    to.section("lightbulb", to.t("learn.section"));
    let hint = to.t("learn.onHint");
    to.toggle("usageRecommendationsEnabled", true, to.t("learn.on"), hint);
    if learns {
        to.toggle(
            "suggestNext",
            true,
            to.t("learn.next"),
            to.t("learn.nextHint"),
        );
        let texts = (to.t("learn.week"), to.t("learn.weekHint"));
        to.toggle("weeklyReview", true, texts.0, texts.1);
        // It spends of a plan: only for who has one, and never by itself.
        let has = to.state.talk.ready == Some(true);
        if to.on("weeklyReview", true) && (has || to.on("assistantWeekly", false)) {
            let texts = (to.t("learn.think"), to.t("learn.thinkHint"));
            to.toggle("assistantWeekly", false, texts.0, texts.1);
        }
    }
    let hint = to.t("notchPage.learnHint");
    to.toggle("notchLive.learn", true, to.t("notchPage.learn"), hint);

    let found = to.state.facts.learned.clone();
    if learns {
        to.section("sparkles", to.t("learn.known"));
        known(to, &found);
    }
    to.section("shield", to.t("learn.privacy"));
    let ignored = at(to.now, "ignoredAppSuggestions")
        .as_array()
        .map_or(0, Vec::len);
    let hidden = found.dismissed + ignored;
    if hidden > 0 {
        let says = to.words.with("learn.hiddenHint", "n", &hidden.to_string());
        let act = Act::Pref(Pref::Do("restore-ideas", String::new()));
        let label = (to.t("learn.hidden"), says.as_str());
        to.button(label, to.t("learn.restore"), Kind::Plain, act);
    }
    let (says, kind) = if to.state.armed == Some("forget") {
        (to.t("learn.forgetSure"), Kind::Danger)
    } else {
        (to.t("premium.clearHistory"), Kind::Plain)
    };
    let act = Act::Pref(Pref::Do("forget", String::new()));
    to.button(
        (to.t("learn.forget"), to.t("learn.forgetHint")),
        says,
        kind,
        act,
    );
    to.end(to.t("learn.privacyHint"));
}

fn known(to: &mut Build, found: &Learned) {
    let guess = to.eyes.around.guess.clone();
    let guess = guess.filter(|_| to.on("suggestNext", true));
    let mut all: Vec<(String, String, String)> = Vec::new();
    if let Some(guess) = &guess {
        let title = to.words.with("learn.now", "name", &guess.name);
        let why = super::super::tiles::why(guess, to.words);
        all.push((title, why, guess.path.clone()));
    }
    for (name, path, hour) in &found.hours {
        let time = to.words.hour(*hour);
        let says = to.words.with("learn.hour", "time", &time);
        all.push((name.clone(), says, path.clone()));
    }
    for (before, after, path) in &found.pairs {
        let says = match before.as_str() {
            "@headphones" => to.t("suggest.headphones").to_string(),
            "@screen" => to.t("suggest.screen").to_string(),
            before => to.words.with("learn.after", "name", before),
        };
        all.push((after.clone(), says, path.clone()));
    }
    if found.hours.is_empty() && found.pairs.is_empty() {
        let key = if found.days > 0 {
            "learn.soon"
        } else {
            "learn.nothing"
        };
        let says = to.words.with(key, "n", &found.days.to_string());
        empty(to, &says);
    }
    if let Some((right, all)) = found.score {
        let says = to.words.with("learn.score", "n", &right.to_string());
        let says = says.replace("{all}", &all.to_string());
        let hint = to.t("learn.scoreHint");
        to.line(&says, hint, [0.0, 0.0]);
    }
    // Two beside each other when there is room.
    let many = if to.wide < 480.0 { 1 } else { 2 };
    let wide = to.wide / many as f32;
    for pair in all.chunks(many) {
        let [x, y, ..] = to.row(56.0);
        for (nth, (title, says, path)) in pair.iter().enumerate() {
            let x = x + nth as f32 * wide;
            to.push(face(title, path, [x + 16.0, y + 14.0, 28.0, 28.0]));
            let room = wide - 70.0;
            let name = [x + 56.0, y + 10.0, room, 18.0];
            to.push(Cell::new(name, words(13.0, true, false), &**title));
            let under = [x + 56.0, y + 28.0, room, 17.0];
            to.push(Cell::new(under, words(12.0, false, true), &**says));
        }
    }
}

/// What was changed, by the names those settings have.
fn changed(keys: &[String], words: &Words) -> String {
    let of = |key: &String| match key.as_str() {
        "pinned" => "activity.pins",
        "rules" => "rules.title",
        key => {
            let mut all = super::profiles::LABELS.iter();
            all.find(|(own, _)| *own == key)
                .map_or("activity.other", |(_, label)| label)
        }
    };
    // A whole look is one thing, and not all that it is made of.
    let look = |key: &&String| super::look::LOOK.contains(&key.as_str());
    let whole = keys.iter().filter(look).count() > 2;
    let mut names: Vec<&str> = Vec::new();
    for key in keys {
        let name = match whole && look(&key) {
            true => words.get("tab.appearance"),
            false => words.get(of(key)),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    // One that has no name of its own is only told when it is alone.
    if names.len() > 1 {
        names.retain(|name| *name != words.get("activity.other"));
    }
    let rest = names.len().saturating_sub(2);
    names.truncate(2);
    let mut all = names.join(", ");
    if rest > 0 {
        all += " ";
        all += &words.with("activity.more", "n", &rest.to_string());
    }
    all
}

/// How something it did is said, and how long ago.
pub(crate) fn deed(one: &crate::activity::Entry, words: &Words, now: i64) -> Deed {
    let first = one.names.first().map_or("", String::as_str);
    let (glyph, title, detail) = match one.kind.as_str() {
        "gone" => {
            let why = if one.names.len() > 1 {
                "activity.goneMany"
            } else {
                "activity.goneOne"
            };
            let names = one.names.join(", ");
            let title = words.with("activity.gone", "names", &names);
            ("trash", title, words.get(why).to_string())
        }
        "set" => {
            let title = changed(&one.names, words);
            let detail = match one.detail.as_str() {
                "on" => words.get("activity.on").into(),
                "off" => words.get("activity.off").into(),
                "" if one.names.iter().any(|key| key == "pinned") => {
                    words.get("activity.order").into()
                }
                detail => detail.into(),
            };
            let pins = one.names.iter().any(|key| key == "pinned");
            (if pins { "dock" } else { "sliders" }, title, detail)
        }
        "profile" => {
            let title = words.with("activity.profile", "name", first);
            ("copy", title, String::new())
        }
        "rule" => ("zap", first.into(), one.detail.clone()),
        "updates" => {
            let title = words.with("up.found", "n", &one.detail);
            ("refresh", title, String::new())
        }
        _ if first.is_empty() => (
            "bell",
            words.get("activity.held").into(),
            one.detail.clone(),
        ),
        _ => ("bell", first.into(), one.detail.clone()),
    };
    let text = |value: &Value| value.as_str().unwrap_or("").to_string();
    let app = match one.pins.as_slice() {
        [only] => Some((text(&only["pin"]["name"]), text(&only["pin"]["path"]))),
        _ => None,
    };
    Deed {
        id: one.id,
        glyph,
        app,
        title,
        detail,
        when: words.ago(now, one.at),
        undone: one.undone,
        back: !one.pins.is_empty() || !one.before.is_null(),
        mine: matches!(one.kind.as_str(), "set" | "profile"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::words::words;
    use super::*;
    use crate::activity::Entry;
    use serde_json::json;

    #[test]
    fn what_it_did_is_said_with_its_way_back() {
        let entry = |more: Value| -> Entry { serde_json::from_value(more).unwrap() };
        let en = words("en");
        let gone = deed(
            &entry(
                json!({ "id": 3, "at": 0, "kind": "gone", "names": ["Paint"],
                "pins": [{ "pin": { "name": "Paint", "path": "C:/p.exe" }, "at": 2 }] }),
            ),
            en,
            120_000,
        );
        assert!(gone.title.contains("Paint") && gone.back && !gone.undone);
        assert_eq!(gone.app, Some(("Paint".into(), "C:/p.exe".into())));
        assert!(gone.when.contains('2'), "{}", gone.when);
        let found = deed(&entry(json!({ "kind": "updates", "detail": "4" })), en, 0);
        assert!(found.title.contains('4') && !found.back);
        let set = |names: Value| entry(json!({ "kind": "set", "names": names, "before": {} }));
        let one = deed(&set(json!(["iconSize"])), en, 0);
        assert_eq!(
            (one.title.as_str(), one.mine, one.back),
            (en.get("ap.iconSize"), true, true)
        );
        let look = deed(&set(json!(["iconSize", "theme", "zoom", "edge"])), en, 0);
        let both = [en.get("tab.appearance"), en.get("be.position")].join(", ");
        assert_eq!(look.title, both);
        let held = deed(&entry(json!({ "kind": "held" })), en, 0);
        assert_eq!(held.title, en.get("activity.held"));
    }
}
