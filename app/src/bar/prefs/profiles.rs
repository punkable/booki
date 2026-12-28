//! The page of the profiles: a dock for each moment, when they change by
//! themselves, and the copies of the settings.
use super::super::sheet::{Act, Cell, Kind, Look, Menu};
use super::build::{at, words, Build, Choice};
use super::Pref;
use crate::keeper::How;
use serde_json::{json, Value};

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Profile {
    pub name: String,
    /// The settings in it, once they are read.
    pub now: Option<Value>,
    pub recovered: bool,
}

/// Settings that are about to take the place of these.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Review {
    /// A profile by its name, or a file by its path.
    pub from: From,
    pub next: Value,
}
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum From {
    Profile(String),
    File(String),
    /// A copy that was shut, already open.
    Copy,
}

pub(super) const LABELS: [(&str, &str); 41] = [
    ("parts", "parts.title"),
    ("menus", "menus.title"),
    ("pinned", "workspace.pinned"),
    ("suggestNext", "learn.title"),
    ("weeklyReview", "learn.title"),
    ("assistantWeekly", "learn.title"),
    ("assistantModel", "assist.title"),
    ("aiHelp", "assist.title"),
    ("assistantGlobal", "assist.title"),
    ("notices", "notices.title"),
    ("theme", "ap.theme"),
    ("colorSource", "themes.title"),
    ("accent", "ap.accent"),
    ("surfaceStyle", "finish.title"),
    ("surfaceColor", "surface.color"),
    ("materialStrength", "dock.intensity"),
    ("iconSize", "ap.iconSize"),
    ("spacing", "ap.spacing"),
    ("cornerRadius", "ap.radius"),
    ("edge", "be.position"),
    ("notchPosition", "be.position"),
    ("autoHideMode", "beh.hide"),
    ("autoHideDelay", "be.hideDelay"),
    ("monitor", "be.monitor"),
    ("monitorName", "be.monitor"),
    ("notchMode", "beh.hidden"),
    ("magnification", "be.magnify"),
    ("appTiles", "look.tiles"),
    ("zoom", "be.zoom"),
    ("showLabels", "be.showLabels"),
    ("showIndicators", "be.showIndicators"),
    ("language", "ap.language"),
    ("autostart", "be.autostart"),
    ("hotkey", "sc.global"),
    ("launcherHotkey", "sc.launcher"),
    ("positionHotkeys", "sc.positions"),
    ("clipboardPersist", "clip.memory"),
    ("usageRecommendationsEnabled", "learn.on"),
    ("animations", "motion.title"),
    ("reduceTransparency", "overhaul.reduceTransparency"),
    ("captureVisible", "gen.captureVisible"),
];
/// What is not told: it is not about how the dock is.
const INSIDE: [&str; 9] = [
    "revision",
    "seenVersion",
    "settingsRev",
    "settingsIntroSeen",
    "onboarded",
    "lastProfile",
    "profileRules",
    "appNotices",
    "autoSaved",
];

pub(super) fn act(what: &'static str, about: &str) -> Act {
    Act::Pref(Pref::Do(what, about.into()))
}

pub(super) fn page(to: &mut Build) {
    if let Some(review) = to.state.review.clone() {
        return compare(to, &review);
    }
    if let Some(came) = to.state.carry.came.clone() {
        return super::carry::arrived(to, &came);
    }
    if let Some(file) = to.state.carry.asks.clone() {
        return super::carry::asks(to, &file);
    }
    if !to.on("parts.profiles", true) {
        // What is left of this page is of everybody.
        to.title("cloud", to.t("system.copies"), to.t("system.copiesHint"));
        super::carry::section(to);
        return copies(to);
    }
    to.title("copy", to.t("tab.profiles"), to.t("prof.pageHint"));
    let all = to.state.facts.profiles.clone();
    let last = to.text("lastProfile", "").to_string();
    let used = all.iter().flatten().any(|one| one.name == last);
    let many = if to.wide < 480.0 { 1 } else { 2 };
    let wide = (to.wide - 12.0 * (many as f32 - 1.0)) / many as f32;
    let mut nth = 0;
    let top = to.y;
    let place = |nth: usize, to: &Build| {
        [
            to.x + (nth % many) as f32 * (wide + 12.0),
            top + (nth / many) as f32 * 214.0,
            wide,
            202.0,
        ]
    };
    if all.is_some() && !used {
        let one = Profile {
            name: to.t("prof.now").into(),
            now: Some(to.now.clone()),
            recovered: false,
        };
        let at = place(nth, to);
        card(to, &one, at, None);
        nth += 1;
    }
    for one in all.iter().flatten() {
        let mut one = one.clone();
        let on = one.name == last;
        if on {
            one.now = Some(to.now.clone());
        }
        let at = place(nth, to);
        card(to, &one, at, Some(on));
        nth += 1;
    }
    if all.is_some() {
        let at = place(nth, to);
        new(to, at, all.iter().flatten());
        nth += 1;
    }
    to.y = top + nth.div_ceil(many) as f32 * 214.0 + 12.0;
    let gone = to.state.facts.deleted.clone();
    if !gone.is_empty() && to.fold("deleted", to.t("integral.deletedProfiles"), "") {
        for (token, name) in &gone {
            let says = to.t("integral.restoreProfile");
            to.button((name, ""), says, Kind::Plain, act("profile-back", token));
        }
    }
    by_itself(to, all.as_deref());
    super::carry::section(to);
    copies(to);
}

fn card(to: &mut Build, one: &Profile, [x, y, w, h]: [f32; 4], on: Option<bool>) {
    to.push(Cell::new([x, y, w, h], Look::Leaf, "").chosen(on == Some(true)));
    let stage = [x + 8.0, y + 8.0, w - 16.0, 104.0];
    match one.now.as_ref().and_then(|now| to.sample(now)) {
        Some(sample) => to.push(Cell::new(stage, Look::Stage(sample), "")),
        None => to.push(Cell::new(stage, Look::Screen, "")),
    }
    let writes =
        to.state.about == one.name && matches!(to.state.writing, "profile.name" | "profile.copy");
    if writes && on.is_some() {
        let copy = to.state.writing == "profile.copy";
        let key = if copy {
            "integral.duplicateProfile"
        } else {
            "integral.renameProfile"
        };
        let label = [x + 14.0, y + 118.0, w - 28.0, 18.0];
        to.push(Cell::new(label, words(12.0, false, true), to.t(key)));
        let field = [x + 12.0, y + 140.0, w - 24.0, 32.0];
        to.push(Cell::new(field, Look::Field, to.t("prof.name")));
        return;
    }
    let name = [x + 14.0, y + 122.0, w - 64.0, 20.0];
    to.push(Cell::new(name, words(14.0, true, false), &*one.name));
    let why = {
        let rules = to.now["profileRules"].clone();
        let rules = serde_json::from_value(rules).unwrap_or_default();
        let why = super::super::menu::why_on(&rules, &one.name, on == Some(true), to.words);
        // What is chosen by hand says better that it keeps itself.
        (why != to.t("prof.byHand") && !why.is_empty()).then_some(why)
    };
    let says = match on {
        _ if one.recovered => to.t("integral.profileRecovered").to_string(),
        Some(_) if why.is_some() => why.unwrap_or_default(),
        None => to.t("prof.unsaved").into(),
        Some(true) => to.t("prof.autoSave").into(),
        Some(false) => one.now.as_ref().map_or(String::new(), |now| {
            let pins = now["pinned"].as_array().map_or(0, Vec::len);
            let edge = now["edge"].as_str().unwrap_or("bottom");
            let edge = to.words.of("edge", edge, "bottom");
            format!("{pins} · {edge}")
        }),
    };
    let under = [x + 14.0, y + 143.0, w - 28.0, 17.0];
    to.push(Cell::new(under, words(12.0, false, true), says));
    let Some(on) = on else { return };
    let more = [x + w - 42.0, y + 116.0, 30.0, 30.0];
    let label = format!("{}: {}", to.t("library.more"), one.name);
    let menu = Act::Menu(Menu::Profile(one.name.clone()));
    to.push(Cell::new(more, Look::Icon("more"), label).does(menu));
    if on {
        let mark = [x + 14.0, y + 173.0, 14.0, 14.0];
        to.push(Cell::new(mark, Look::Mark("check", Kind::Primary), ""));
        let place = [x + 34.0, y + 170.0, w - 48.0, 20.0];
        to.push(Cell::new(
            place,
            words(12.5, true, false),
            to.t("prof.inUse"),
        ));
    } else {
        let says = to.t("prof.use");
        let wide = (to.measure)(says, 13.0, 600) + 34.0;
        let place = [x + 14.0, y + 164.0, wide, 30.0];
        let look = Look::Button {
            glyph: "",
            kind: Kind::Primary,
        };
        let label = format!("{says}: {}", one.name);
        let cell = Cell::new(place, look, says).says(label);
        to.push(cell.does(act("profile-use", &one.name)));
    }
}

fn new<'a>(to: &mut Build, [x, y, w, h]: [f32; 4], all: impl Iterator<Item = &'a Profile>) {
    to.push(Cell::new([x, y, w, h], Look::Leaf, ""));
    let mark = [x + 14.0, y + 17.0, 14.0, 14.0];
    to.push(Cell::new(mark, Look::Mark("plus", Kind::Primary), ""));
    let name = [x + 36.0, y + 14.0, w - 50.0, 20.0];
    to.push(Cell::new(name, words(14.0, true, false), to.t("prof.new")));
    let hint = to.t("prof.newHint");
    let under = [x + 14.0, y + 40.0, w - 28.0, 52.0];
    to.push(Cell::new(under, words(12.0, false, true), hint));
    let field = [x + 14.0, y + 100.0, w - 60.0, 34.0];
    to.field("profile.new", field, to.t("prof.name"), "");
    let go = [x + w - 42.0, y + 100.0, 30.0, 34.0];
    let look = Look::Icon("check");
    to.push(Cell::new(go, look, to.t("prof.save")).does(act("profile-new", "")));
    let taken: Vec<String> = all.map(|one| one.name.to_lowercase()).collect();
    let mut left = x + 14.0;
    for idea in ["work", "play", "night"] {
        let says = to.words.get(&format!("prof.idea.{idea}"));
        if taken.contains(&says.to_lowercase()) {
            continue;
        }
        let wide = (to.measure)(says, 13.0, 600) + 26.0;
        if left + wide > x + w - 10.0 {
            break;
        }
        let look = Look::Button {
            glyph: "",
            kind: Kind::Plain,
        };
        let cell = Cell::new([left, y + 148.0, wide, 30.0], look, says);
        to.push(cell.does(act("profile-new", says)));
        left += wide + 6.0;
    }
}

fn by_itself(to: &mut Build, all: Option<&[Profile]>) {
    let on = to.on("profileRules.enabled", false);
    let some = all.is_some_and(|all| !all.is_empty());
    to.section("clock", to.t("autoProf.title"));
    let hint = to.t(if on && !some {
        "autoProf.needProfiles"
    } else {
        "autoProf.hint"
    });
    to.toggle("profileRules.enabled", false, to.t("autoProf.toggle"), hint);
    if !on || !some {
        return;
    }
    let rules = [
        (
            "profileRules.gameProfile",
            "autoProf.game",
            "autoProf.gameHint",
        ),
        (
            "profileRules.monitorProfile",
            "autoProf.monitor",
            "autoProf.monitorHint",
        ),
        (
            "profileRules.headphonesProfile",
            "autoProf.headphones",
            "autoProf.headphonesHint",
        ),
        (
            "profileRules.scheduleProfile",
            "autoProf.schedule",
            "autoProf.scheduleHint",
        ),
        (
            "profileRules.otherProfile",
            "autoProf.other",
            "autoProf.otherHint",
        ),
    ];
    for (path, label, hint) in rules {
        let now = to.text(path, "").to_string();
        let mut names = vec![(json!(""), to.t("autoProf.none").to_string())];
        if path == "profileRules.otherProfile" {
            names.push((json!(":previous"), to.t("autoProf.previous").to_string()));
        }
        names.extend(
            all.into_iter()
                .flatten()
                .map(|one| (json!(one.name), one.name.clone())),
        );
        // One that was deleted still shows: the choice is never lost unseen.
        if !now.is_empty() && !names.iter().any(|(_, name)| *name == now) {
            names.push((json!(now), now.clone()));
        }
        let choice = Choice {
            path,
            all: names,
            now: json!(now),
        };
        to.choose(choice, to.t(label), to.t(hint));
        if path.ends_with("scheduleProfile") && !now.is_empty() {
            hours(to);
        }
    }
    to.end(to.t("autoProf.manualHint"));
}

fn hours(to: &mut Build) {
    let [x, y, w, _] = to.line(to.t("autoProf.hours"), "", [to.wide - 32.0, 74.0]);
    let from = to.text("profileRules.scheduleFrom", "09:00").to_string();
    let until = to.text("profileRules.scheduleTo", "18:00").to_string();
    let half = (w / 2.0 - 10.0).min(150.0);
    let labels = [
        ("hours.from", "autoProf.from", from, x),
        ("hours.to", "autoProf.to", until, x + half + 20.0),
    ];
    for (id, label, now, x) in labels {
        let says = to.t(label);
        let wide = ((to.measure)(says, 12.0, 400) + 8.0).min(60.0);
        to.push(Cell::new(
            [x, y, wide, 32.0],
            words(12.0, false, true),
            says,
        ));
        to.field(id, [x + wide, y, half - wide, 32.0], says, &now);
    }
    let days = at(to.now, "profileRules.scheduleDays").as_array();
    let days: Vec<u64> = days
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .collect();
    let wide = ((w + 6.0) / 7.0).min(64.0);
    for nth in 0..7_u8 {
        let day = (nth + 1) % 7;
        let on = days.contains(&u64::from(day));
        let place = [x + f32::from(nth) * wide, y + 42.0, wide - 6.0, 30.0];
        let look = Look::Button {
            glyph: "",
            kind: if on { Kind::Primary } else { Kind::Plain },
        };
        let name = to.words.weekday_name(day).trim_end_matches('.');
        let cell = Cell::new(place, look, name).chosen(on);
        to.push(cell.does(act("rule-day", &day.to_string())));
    }
}

fn copies(to: &mut Build) {
    to.section("cloud", to.t("prof.copies"));
    let folder = to.text("backupFolder", "").to_string();
    let how = to.state.facts.copy.clone();
    let hint = match how {
        _ if folder.is_empty() => to.t("backup.hint").to_string(),
        How::Waits => to.words.with("backup.waits", "folder", &folder),
        _ => to.words.with("backup.on", "folder", &folder),
    };
    let says = to.t(if folder.is_empty() {
        "backup.choose"
    } else {
        "backup.change"
    });
    to.button(
        (to.t("backup.auto"), &hint),
        says,
        Kind::Plain,
        act("backup-folder", ""),
    );
    if folder.is_empty() {
        return;
    }
    if how == How::Plain {
        to.notice(2, to.t("backup.plain"), None);
    }
    let shut = matches!(how, How::Shut(_));
    let label = to.t(if shut {
        "backup.another"
    } else {
        "backup.word"
    });
    let place = to.line(label, to.t("backup.wordHint"), [250.0, 34.0]);
    let [x, y, w, h] = place;
    let dots = "•".repeat(to.state.copy_word.chars().count());
    to.field("copy.word", [x, y, w - 90.0, h], label, &dots);
    let look = Look::Button {
        glyph: "",
        kind: if shut { Kind::Plain } else { Kind::Primary },
    };
    let cell = Cell::new([x + w - 82.0, y, 82.0, h], look, to.t("backup.lock"));
    to.push(cell.does(act("backup-lock", "")));
    for (key, does) in [
        ("backup.restore", "backup-read"),
        ("backup.off", "backup-off"),
    ] {
        let place = to.row(42.0);
        to.push(Cell::new(place, Look::Leads, to.t(key)).does(act(does, "")));
    }
}

/// What is there now and what would be, before it is.
fn compare(to: &mut Build, review: &Review) {
    super::widgets::crumbs(to, to.t("tab.profiles"), to.t("integral.reviewSnapshot"));
    let now = to.now.clone();
    for (key, one) in [
        ("integral.currentDock", &now),
        ("integral.replacementDock", &review.next),
    ] {
        let place = [to.x + 2.0, to.y, to.wide, 20.0];
        to.push(Cell::new(place, words(13.0, true, false), to.t(key)));
        to.y += 26.0;
        to.stage(one, 130.0);
        to.y += 16.0;
    }
    to.open();
    let mut next = review.next.clone();
    if matches!(review.from, From::Profile(_)) {
        for key in crate::profiles::PERSONS {
            next[key] = now[key].clone();
        }
    }
    for (label, before, after) in changes(&now, &next) {
        let says = match (short(to, &before), short(to, &after)) {
            (Some(before), Some(after)) => format!("{before} → {after}"),
            _ => String::new(),
        };
        let place = to.line(to.t(label), "", [(to.wide * 0.5).min(320.0), 24.0]);
        to.push(Cell::new(place, Look::Side, says));
    }
    to.end("");
    let mut x = to.x;
    for (key, kind, does) in [
        ("prof.apply", Kind::Primary, "review-yes"),
        ("trash.cancel", Kind::Plain, "review-no"),
    ] {
        let says = to.t(key);
        let wide = ((to.measure)(says, 13.0, 600) + 36.0).max(96.0);
        let look = Look::Button { glyph: "", kind };
        to.push(Cell::new([x, to.y, wide, 34.0], look, says).does(act(does, "")));
        x += wide + 8.0;
    }
    to.y += 50.0;
}

fn short(to: &Build, value: &Value) -> Option<String> {
    Some(match value {
        Value::Bool(on) => {
            let key = if *on {
                "integral.enabled"
            } else {
                "integral.disabled"
            };
            to.t(key).into()
        }
        Value::Number(number) => number.to_string(),
        Value::String(text) if text.is_empty() => "—".into(),
        Value::String(text) => text.clone(),
        _ => return None,
    })
}

/// What is different, each thing once.
fn changes(now: &Value, next: &Value) -> Vec<(&'static str, Value, Value)> {
    let mut all: Vec<(&'static str, Value, Value)> = Vec::new();
    for (key, after) in next.as_object().into_iter().flatten() {
        let before = &now[key];
        if before == after || INSIDE.contains(&key.as_str()) {
            continue;
        }
        let label = LABELS.iter().find(|(own, _)| own == key);
        let label = label.map_or("overhaul.system", |(_, label)| label);
        match all.iter_mut().find(|(other, ..)| *other == label) {
            // Several of them: it is said that they change, not how.
            Some(one) => (one.1, one.2) = (Value::Null, Value::Null),
            None => all.push((label, before.clone(), after.clone())),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::super::tests::drawn;
    use super::super::Prefs;
    use super::*;

    #[test]
    fn what_changes_is_told_once_and_without_what_is_inside() {
        let now = json!({ "theme": "dark", "iconSize": 48, "revision": 1, "monitor": 0, "monitorName": "a" });
        let next = json!({ "theme": "light", "iconSize": 48, "revision": 9, "monitor": 1, "monitorName": "b", "compact": true });
        let all = changes(&now, &next);
        let of = |label: &str| {
            let mut some = all.iter().filter(|(own, ..)| *own == label);
            some.next().map(|(_, _, after)| after.clone())
        };
        assert_eq!(all.len(), 3);
        assert_eq!(of("be.monitor"), Some(Value::Null), "two of its parts");
        assert_eq!(of("ap.theme"), Some(json!("light")));
        assert_eq!(of("overhaul.system"), Some(json!(true)));
    }

    #[test]
    fn a_profile_is_used_written_again_and_compared() {
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["lastProfile"] = "Work".into();
        now["profileRules"] =
            json!({ "enabled": true, "scheduleProfile": "Gone", "scheduleDays": [1] });
        let one = |name: &str| Profile {
            name: name.into(),
            now: Some(now.clone()),
            recovered: false,
        };
        let mut prefs = Prefs {
            page: "profiles",
            ..Default::default()
        };
        prefs.facts.profiles = Some(vec![one("Work"), one("Night")]);
        prefs.facts.deleted = vec![("1".into(), "Old".into())];
        prefs.open.insert("deleted");
        let uses = |prefs: &Prefs| {
            let sheet = drawn(prefs, &now, 960.0, "de");
            let some = sheet.cells.iter().filter_map(|cell| match &cell.act {
                Some(Act::Pref(Pref::Do("profile-use", name))) => Some(name.clone()),
                _ => None,
            });
            some.collect::<Vec<_>>()
        };
        assert_eq!(uses(&prefs), ["Night"]);
        prefs.about = "Work".into();
        prefs.writing = "profile.name";
        let fields = |prefs: &Prefs| {
            let sheet = drawn(prefs, &now, 720.0, "fr");
            sheet
                .cells
                .iter()
                .filter(|cell| cell.look == Look::Field)
                .count()
        };
        assert_eq!(fields(&prefs), 1);
        prefs.review = Some(Review {
            from: From::Profile("Night".into()),
            next: now.clone(),
        });
        assert!(uses(&prefs).is_empty());
    }
}
