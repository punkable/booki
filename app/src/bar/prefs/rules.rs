//! What Booki does by itself: said in words, to OpenCode, or made by hand;
//! each rule as it reads, and open, all that can be changed of it.
use super::super::sheet::{Act, Cell, Kind, Look};
use super::build::{at, words, Build, Choice, IN};
use super::Pref;
use crate::rules::{all, Rule, When, DARK};
use serde_json::{json, Value};

/// All that this page does.
pub(crate) const DOES: [&str; 8] = [
    "rule-say",
    "rule-example",
    "rule-new",
    "rule-open",
    "rule-on",
    "rule-weekday",
    "rule-gone",
    "rule-pick",
];
fn act(what: &'static str, about: &str) -> Act {
    debug_assert!(DOES.contains(&what));
    Act::Pref(Pref::Do(what, about.into()))
}

pub(super) fn page(to: &mut Build) {
    to.title("zap", to.t("rules.title"), to.t("rules.hint"));
    say(to);
    let kept = to.now["rules"].as_object().cloned().unwrap_or_default();
    let all = all(&kept);
    if !all.is_empty() {
        to.section("zap", to.t("rules.yours"));
    }
    for (nth, rule) in all.iter().enumerate() {
        // The first is in the card that the title began.
        if nth > 0 {
            to.end("");
            to.open();
        }
        one(to, rule);
    }
    to.end("");
}

/// In their own words, and by hand for who has no OpenCode.
fn say(to: &mut Build) {
    to.section("sparkles", to.t("rules.say"));
    if to.state.talk.ready == Some(true) && super::mind::wants_ai(to) {
        let place = to.line(
            to.t("rules.sayIt"),
            to.t("rules.sayHint"),
            [to.wide - 32.0, 36.0],
        );
        let [x, y, w, h] = place;
        let thinks = to.state.rule_thinks;
        let says = to.t(if thinks { "clip.thinks" } else { "rules.make" });
        let long = ((to.measure)(says, 13.0, 600) + 32.0).max(90.0);
        let written = to.state.written.clone();
        to.field(
            "rule.say",
            [x, y, w - long - 8.0, h],
            to.t("rules.sayIt"),
            &written,
        );
        let look = Look::Button {
            glyph: "",
            kind: Kind::Primary,
        };
        let cell = Cell::new([x + w - long, y, long, h], look, says);
        to.push(if thinks {
            cell
        } else {
            cell.does(act("rule-say", ""))
        });
        if let Some(wrong) = to.state.rule_wrong.clone() {
            to.notice(1, &wrong, None);
        }
        // To begin with: who has one knows how it goes.
        let none = to.now["rules"].as_object().is_none_or(|all| all.is_empty());
        let all = ["rules.eg1", "rules.eg2", "rules.eg3"];
        for key in all.into_iter().filter(|_| none) {
            let says = to.t(key);
            let [x, y, w, h] = to.row(38.0);
            let look = Look::Button {
                glyph: "plus",
                kind: Kind::Quiet,
            };
            let long = ((to.measure)(says, 13.0, 600) + 52.0).min(w - IN * 2.0);
            let place = [x + IN, y + 4.0, long, h - 8.0];
            to.push(Cell::new(place, look, says).does(act("rule-example", says)));
        }
    } else {
        to.leads(to.t("rules.sayIt"), to.t("rules.needs"), "mind");
    }
    let label = (to.t("rules.byHand"), to.t("rules.byHandHint"));
    to.button(label, to.t("rules.new"), Kind::Plain, act("rule-new", ""));
    to.end("");
}

fn one(to: &mut Build, rule: &Rule) {
    let open = to.state.rule.as_deref() == Some(&*rule.id);
    let (waits, told) = (rule.waits(to.words), rule.told(to.words));
    // Without a name of its own, what it waits for is its name.
    let (label, does) = match rule.name.as_str() {
        "" => (waits, told.clone()),
        name => (name.to_string(), format!("{waits}: {told}")),
    };
    let state = match (rule.on, crate::rules::runs(&rule.id)) {
        (false, _) => "rules.off",
        (true, true) => "rules.now",
        _ => "",
    };
    let hint = match state {
        "" => does,
        key => format!("{} · {does}", to.words.get(key)),
    };
    to.places.push((label.clone(), to.y));
    let under = to.tall(&hint, 12.0, to.wide - 70.0);
    let place = to.row((under + 38.0).max(54.0));
    let head = Cell::new(place, Look::Fold(open), &*label).says(hint);
    to.push(head.does(act("rule-open", &rule.id)));
    if open {
        form(to, rule);
    }
}

/// "Leave it", and the ways it can be.
fn leaves(to: &Build, path: &'static str, some: Vec<(Value, String)>) -> Choice {
    let mut all = vec![(Value::Null, to.t("rule.leave").to_string())];
    all.extend(some);
    let now = at(to.now, path).clone();
    // One that is not there any more still shows.
    if !all.iter().any(|(value, _)| *value == now) {
        let says = now.as_str().map_or_else(|| now.to_string(), String::from);
        all.push((now.clone(), says));
    }
    Choice { path, all, now }
}

fn form(to: &mut Build, rule: &Rule) {
    if rule.on {
        to.switch(true, act("rule-on", &rule.id), to.t("rules.isOn"), "");
    } else {
        let label = (to.t("rules.ready"), "");
        to.button(
            label,
            to.t("rules.turnOn"),
            Kind::Primary,
            act("rule-on", &rule.id),
        );
    }
    let whens = ["game", "app", "headphones", "monitor", "hours", "battery"];
    let now = to.text("rule.when", "game").to_string();
    let all = whens.map(|one| {
        (
            json!(one),
            to.words.get(&format!("rule.pick.{one}")).to_string(),
        )
    });
    let choice = Choice {
        path: "rule.when",
        all: all.to_vec(),
        now: json!(now),
    };
    to.choose(choice, to.t("rule.whenIs"), "");
    match &rule.when {
        When::App(name, _) => {
            let label = (to.t("rule.which"), name.as_str());
            to.button(
                label,
                to.t("rule.choose"),
                Kind::Plain,
                act("rule-pick", "app"),
            );
        }
        When::Hours(_, _, days) => hours(to, days),
        When::Battery(under) => {
            let says = format!("{under}%");
            let range = (f32::from(*under), [5.0, 95.0, 5.0]);
            to.slider("rule.battery", range, (to.t("rule.under"), "", says));
        }
        _ => {}
    }
    let yes = |key: &str| vec![(json!(true), to.t(key).to_string())];
    let quiet = leaves(to, "rule.quiet", yes("rule.do.quiet"));
    let pause = leaves(to, "rule.pause", yes("rule.do.pause"));
    let levels = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
    let volume = levels.map(|level| (json!(level), format!("{level}%")));
    let volume = leaves(to, "rule.volume", volume.to_vec());
    let themes = [("dark", "rule.do.dark"), ("light", "rule.do.light")];
    let theme = themes.map(|(one, key)| (json!(one), to.t(key).to_string()));
    let theme = leaves(to, "rule.theme", theme.to_vec());
    to.choose(quiet, to.t("rule.quiet"), "");
    to.choose(volume, to.t("rule.volume"), "");
    to.choose(pause, to.t("rule.music"), "");
    to.choose(theme, to.t("rule.theme"), "");
    let names = to.state.facts.profiles.iter().flatten();
    let names: Vec<_> = names
        .map(|one| (json!(one.name), one.name.clone()))
        .collect();
    if !names.is_empty() || to.now["rule"]["profile"].is_string() {
        let profile = leaves(to, "rule.profile", names);
        to.choose(profile, to.t("rule.profile"), "");
    }
    let facts = &to.state.facts;
    let (lights, mice) = (facts.lights.clone(), facts.mice);
    if lights.is_some() || to.now["rule"]["lights"].is_string() {
        let mut some = vec![(json!(DARK), to.t("rgb.off").to_string())];
        some.extend(
            lights
                .into_iter()
                .flatten()
                .map(|name| (json!(name), name.clone())),
        );
        let lights = leaves(to, "rule.lights", some);
        to.choose(lights, to.t("rule.lights"), "OpenRGB");
    }
    if mice || to.now["rule"]["pointer"].is_number() {
        let speeds = [400, 800, 1000, 1200, 1600, 2000, 2400, 3200, 4000];
        let speeds = speeds.map(|speed| (json!(speed), format!("{speed} DPI")));
        let pointer = leaves(to, "rule.pointer", speeds.to_vec());
        to.choose(pointer, to.t("rule.pointer"), "OpenLogi");
    }
    let opens = to.text("rule.openName", "").to_string();
    let hint = if opens.is_empty() {
        to.t("rule.leave")
    } else {
        &opens
    };
    let label = (to.t("rule.open"), hint);
    to.button(
        label,
        to.t("rule.choose"),
        Kind::Plain,
        act("rule-pick", "open"),
    );
    if rule.undoes() {
        to.toggle("rule.back", true, to.t("rule.back"), to.t("rule.backHint"));
    }
    let side = (to.wide * 0.5).max(180.0);
    let [x, y, w, h] = to.line(to.t("rule.name"), "", [side, 32.0]);
    to.field("rule.name", [x, y, w, h], to.t("rule.name"), &rule.name);
    let label = (to.t("rule.gone"), "");
    to.button(
        label,
        to.t("clip.delete"),
        Kind::Danger,
        act("rule-gone", &rule.id),
    );
}

fn hours(to: &mut Build, days: &[u8]) {
    let [x, y, w, _] = to.line(to.t("autoProf.hours"), "", [to.wide - 32.0, 74.0]);
    let from = to.text("rule.from", "22:00").to_string();
    let until = to.text("rule.to", "07:00").to_string();
    let half = (w / 2.0 - 10.0).min(150.0);
    for (id, label, now, x) in [
        ("rule.from", "autoProf.from", from, x),
        ("rule.to", "autoProf.to", until, x + half + 20.0),
    ] {
        let says = to.t(label);
        let wide = ((to.measure)(says, 12.0, 400) + 8.0).min(60.0);
        to.push(Cell::new(
            [x, y, wide, 32.0],
            words(12.0, false, true),
            says,
        ));
        to.field(id, [x + wide, y, half - wide, 32.0], says, &now);
    }
    let wide = ((w + 6.0) / 7.0).min(64.0);
    for nth in 0..7_u8 {
        let day = (nth + 1) % 7;
        let on = days.contains(&day);
        let place = [x + f32::from(nth) * wide, y + 42.0, wide - 6.0, 30.0];
        let look = Look::Button {
            glyph: "",
            kind: if on { Kind::Primary } else { Kind::Plain },
        };
        let name = to.words.weekday_name(day).trim_end_matches('.');
        let cell = Cell::new(place, look, name).chosen(on);
        to.push(cell.does(act("rule-weekday", &day.to_string())));
    }
}
