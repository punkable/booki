//! How clever Booki is: the one choice for all of it, the plan that answers,
//! what it helps in and what goes from here. The key is only handed over: it is
//! kept elsewhere.
use super::super::sheet::{Act, Cell, Kind, Look};
use super::ask::{act, Model};
use super::build::{words, Build, IN};
use super::Pref;
use serde_json::{json, Value};

pub(super) fn page(to: &mut Build) {
    to.title("sparkles", to.t("mind.page"), to.t("mind.hint"));
    if to.state.talk.gone {
        to.notice(1, to.t("assist.disconnected"), None);
    }
    to.open();
    mind(to);
    let used = to.on("parts.assistant", true);
    match to.state.talk.ready {
        None => {}
        Some(true) if wants_ai(to) => {
            plan(to);
            helps(to);
            sends(to);
        }
        // What was just chosen is what is to be done now.
        _ if wants_ai(to) => {
            connect(to);
            sends(to);
        }
        // With no AI all this is there, and it is told where.
        _ if used => {
            to.open();
            to.leads(to.t("assist.title"), to.t("assist.hint"), "assistant");
            to.end("");
        }
        _ => {}
    }
}

/// How it is now, in a line: for the pages that lead here.
pub(super) fn told(to: &Build) -> String {
    match (wants_ai(to), to.state.talk.ready) {
        (true, Some(false)) => format!("{} · {}", to.t("mind.ai"), to.t("mind.noKey")),
        (true, _) => format!("{} · {}", to.t("mind.ai"), to.t("mind.aiSub")),
        _ => format!("{} · {}", to.t("mind.basic"), to.t("mind.basicSub")),
    }
}

/// The AI was chosen, also before there is a key; until somebody says, it is
/// for who gave one.
pub(super) fn wants_ai(to: &Build) -> bool {
    let said = to.now["assistantAi"].as_bool();
    said.unwrap_or(to.state.talk.ready == Some(true))
}

/// The one choice of how clever Booki is, for all of it: what each one does,
/// side by side, in the card that was begun.
pub(super) fn mind(to: &mut Build) {
    let ai = wants_ai(to);
    let many = if to.wide < 480.0 { 1.0 } else { 2.0 };
    let part = (to.wide - IN * 2.0 - 10.0 * (many - 1.0)) / many;
    let all = [
        (
            "basic",
            "zap",
            !ai,
            "mind.basic",
            "mind.basicSub",
            ["mind.basic1", "mind.basic2", "mind.basic3"],
        ),
        (
            "ai",
            "sparkles",
            ai,
            "mind.ai",
            "mind.aiSub",
            ["mind.ai1", "mind.ai2", "mind.ai3"],
        ),
    ];
    let room = part - 28.0 - 24.0;
    let height = |to: &Build, lines: [&str; 3]| -> f32 {
        let lines = lines.map(|key| to.tall(to.t(key), 12.5, room) + 6.0);
        66.0 + lines.iter().sum::<f32>() + 10.0
    };
    let high = all.iter().map(|one| height(to, one.5)).fold(0.0, f32::max);
    let rows = if many > 1.0 { 1.0 } else { 2.0 };
    let [x, y, ..] = to.row(rows * (high + 10.0) + 18.0);
    for (nth, (id, glyph, on, name, sub, lines)) in all.into_iter().enumerate() {
        let nth = nth as f32;
        let (left, top) = match many > 1.0 {
            true => (x + IN + nth * (part + 10.0), y + 14.0),
            false => (x + IN, y + 14.0 + nth * (high + 10.0)),
        };
        let title = to.t(name);
        let place = Cell::new([left, top, part, high], Look::Pane, title);
        to.push(place.says(to.t(sub)).chosen(on).does(act("mind", id)));
        let mark = [left + 14.0, top + 16.0, 20.0, 20.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [left + 46.0, top + 10.0, part - 84.0, 19.0];
        to.push(Cell::new(place, words(14.5, true, false), title));
        let place = [left + 46.0, top + 29.0, part - 56.0, 17.0];
        to.push(Cell::new(place, words(12.0, false, true), to.t(sub)));
        if on {
            let mark = [left + part - 30.0, top + 14.0, 16.0, 16.0];
            to.push(Cell::new(mark, Look::Mark("check", Kind::Primary), ""));
        }
        let mut down = top + 58.0;
        for key in lines {
            let says = to.t(key);
            let tall = to.tall(says, 12.5, room);
            let mark = [left + 16.0, down + 2.0, 13.0, 13.0];
            to.push(Cell::new(mark, Look::Mark("check", Kind::Quiet), ""));
            let place = [left + 40.0, down, room, tall + 2.0];
            to.push(Cell::new(place, words(12.5, false, false), says));
            down += tall + 6.0;
        }
    }
    to.end("");
}

/// The parts of Booki its plan may help in, each with what goes from there.
fn helps(to: &mut Build) {
    use crate::assistant::help::Part;
    to.section_that("sparkles", to.t("help.title"), to.t("help.calm"));
    for part in Part::ALL {
        let (path, label, hint) = match part {
            Part::Search => ("aiHelp.search", "help.search", "help.searchHint"),
            Part::Clip => ("aiHelp.clip", "help.clip", "help.clipHint"),
            Part::Day => ("aiHelp.day", "help.day", "help.dayHint"),
            Part::Files => ("aiHelp.files", "help.files", "help.filesHint"),
            Part::Write => ("aiHelp.write", "help.write", "help.writeHint"),
            Part::Ideas => ("aiHelp.ideas", "help.ideas", "help.ideasHint"),
            Part::Mail => ("aiHelp.mail", "help.mail", "help.mailHint"),
            Part::Rules => ("aiHelp.rules", "help.rules", "help.rulesHint"),
        };
        to.toggle(path, true, to.t(label), to.t(hint));
    }
    to.end("");
}

/// What it is for, where the key stays and how it ends, before asking for it.
fn connect(to: &mut Build) {
    let talk = to.state.talk.clone();
    to.section_that("lock", to.t("assist.setup"), to.t("assist.setupHint"));
    let label = (to.t("assist.step1"), to.t("assist.step1Hint"));
    let page = "https://opencode.ai/console";
    let open = Act::Launch(page.into(), Vec::new());
    to.button(label, to.t("assist.getKey"), Kind::Plain, open);
    let wrong = to.state.writing == "key" && {
        let typed = to.state.written.trim();
        typed.chars().count() > 3 && !is_key(typed)
    };
    let hint = match &talk.trouble {
        _ if wrong => to.t("assist.err.shape").to_string(),
        Some(why) => to.words.get(&format!("assist.err.{why}")).into(),
        None => to.t("assist.step2Hint").into(),
    };
    let place = to.line(to.t("assist.step2"), &hint, [to.wide - 32.0, 34.0]);
    let says = to.t(if talk.busy {
        "assist.checking"
    } else {
        "assist.connect"
    });
    let long = (to.measure)(says, 13.0, 600) + 36.0;
    let field = [place[0], place[1], place[2] - long - 8.0, 34.0];
    to.field("key", field, to.t("assist.key"), "");
    let go = [place[0] + place[2] - long, place[1], long, 34.0];
    let look = Look::Button {
        glyph: "",
        kind: Kind::Primary,
    };
    let cell = Cell::new(go, look, says);
    to.push(if talk.busy {
        cell
    } else {
        cell.does(act("key-give", ""))
    });
    for (glyph, fact) in [
        ("lock", "safeKept"),
        ("globe", "safeGoes"),
        ("undo", "safeEnds"),
    ] {
        let (title, says) = (
            to.words.get(&format!("assist.{fact}")),
            to.words.get(&format!("assist.{fact}Hint")),
        );
        let room = to.wide - 64.0;
        let tall = to.tall(says, 12.0, room);
        let [x, y, ..] = to.row(tall + 40.0);
        let mark = [x + 16.0, y + 13.0, 16.0, 16.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [x + 46.0, y + 11.0, room, 18.0];
        to.push(Cell::new(place, words(13.0, true, false), title));
        let place = [x + 46.0, y + 30.0, room, tall + 2.0];
        to.push(Cell::new(place, words(12.0, false, true), says));
    }
    let about = "https://opencode.ai/docs/go/";
    let place = to.row(42.0);
    let cell = Cell::new(place, Look::Leads, to.t("assist.about"));
    to.push(cell.does(Act::Launch(about.into(), Vec::new())));
}

/// How OpenCode writes its keys. Nothing else is ever sent.
pub(crate) fn is_key(text: &str) -> bool {
    let rest = text.strip_prefix("oc_");
    rest.is_some_and(|rest| rest.chars().count() >= 17 && !rest.contains(char::is_whitespace))
}

/// "uses 6 times more" of the plan than the automatic one; nothing when it is
/// about the same.
fn weighs(one: &Model, auto: &Model, words: &super::super::words::Words) -> Option<String> {
    let times = one.takes? / auto.takes?;
    let (key, times) = match times {
        times if times >= 1.5 => ("assist.takesMore", times),
        times if times <= 1.0 / 1.5 => ("assist.takesLess", 1.0 / times),
        _ => return None,
    };
    let n = if times < 3.0 {
        (times * 2.0).round() / 2.0
    } else {
        times.round()
    };
    Some(words.with(key, "n", &n.to_string()))
}

/// The plan that answers, how much of it is used, and which model.
fn plan(to: &mut Build) {
    let talk = to.state.talk.clone();
    to.section("shield", to.t("assist.plan"));
    let label = (to.t("assist.connected"), to.t("assist.keyHint"));
    to.button(
        label,
        to.t("assist.disconnect"),
        Kind::Plain,
        act("key-gone", ""),
    );
    if !talk.quota.is_empty() {
        let part = to.wide / talk.quota.len() as f32;
        let [x, y, ..] = to.row(76.0);
        for (nth, (label, percent, again)) in talk.quota.iter().enumerate() {
            let x = x + nth as f32 * part + 16.0;
            let wide = part - 32.0;
            let says = match label.as_str() {
                "5h" => to.t("assist.quota5h"),
                "week" => to.t("assist.quotaWeek"),
                "month" => to.t("assist.quotaMonth"),
                other => other,
            };
            let place = [x, y + 12.0, wide - 44.0, 18.0];
            to.push(Cell::new(place, words(12.5, true, false), says));
            let place = [x + wide - 44.0, y + 12.0, 44.0, 18.0];
            to.push(Cell::new(place, Look::Side, format!("{percent:.0}%")));
            let red = (*percent >= 90.0).then_some([224, 82, 82]);
            let bar = Look::Bar(percent / 100.0, red);
            to.push(Cell::new([x, y + 34.0, wide, 8.0], bar, ""));
            let place = [x, y + 47.0, wide, 16.0];
            to.push(Cell::new(place, words(11.0, false, true), &**again));
        }
    }
    let far = to.on("assistantGlobal", false);
    let offered: Vec<&Model> = talk.models.iter().filter(|one| far || !one.far).collect();
    if let Some(auto) = offered.iter().find(|one| !one.far) {
        let mut all = vec![(
            json!(""),
            format!("{} · {}", to.t("assist.modelAuto"), auto.name),
        )];
        all.extend(offered.iter().map(|one| {
            let far = one.far.then(|| to.t("assist.far").to_string());
            let mut says = one.name.clone();
            for more in weighs(one, auto, to.words).into_iter().chain(far) {
                says += &format!(" · {more}");
            }
            (json!(one.id), says)
        }));
        let choice = super::build::Choice {
            path: "assistantModel",
            all,
            now: json!(to.text("assistantModel", "")),
        };
        to.choose(choice, to.t("assist.model"), to.t("assist.modelHint"));
    }
    let texts = (to.t("assist.global"), to.t("assist.globalHint"));
    to.switch(far, act("far", ""), texts.0, texts.1);
    if to.state.asks.as_deref() == Some("far") {
        // What is processed far away needs a yes of its own.
        let label = (to.t("assist.globalAsk"), to.t("assist.globalWarn"));
        to.button(
            label,
            to.t("assist.globalYes"),
            Kind::Primary,
            act("far-yes", ""),
        );
        let no = Act::Pref(Pref::Do("terms-no", String::new()));
        let place = to.row(40.0);
        to.push(Cell::new(place, Look::Leads, to.t("clip.cancel")).does(no));
    }
}

/// What goes with a question, first plainly and then exactly as it goes.
fn sends(to: &mut Build) {
    if !to.fold("sends", to.t("assist.sends"), to.t("assist.sendsHint")) {
        return;
    }
    let sent = to.state.talk.sends.clone().unwrap_or(Value::Null);
    let names = |all: &Value| -> String {
        let all = all.as_array().into_iter().flatten();
        let all = all.flat_map(|one| {
            let inside = one["items"].as_array().into_iter().flatten();
            std::iter::once(one).chain(inside)
        });
        let some: Vec<&str> = all
            .filter(|one| one["kind"] != "widget")
            .filter_map(|one| one["name"].as_str())
            .collect();
        let rest = some.len().saturating_sub(12);
        let mut says = some.iter().take(12).copied().collect::<Vec<_>>().join(", ");
        if rest > 0 {
            says += " ";
            says += &to.words.with("assist.sendsRest", "n", &rest.to_string());
        }
        says
    };
    let more = sent["otherApps"].as_u64().unwrap_or(0);
    let mut apps = names(&sent["available"]);
    if more > 0 {
        apps += "\n";
        apps += &to.words.with("assist.sendsMore", "n", &more.to_string());
    }
    let all = [
        ("check", "assist.sendsAsk", String::new()),
        ("check", "assist.sendsDock", names(&sent["dock"])),
        ("check", "assist.sendsApps", apps),
        ("check", "assist.sendsLook", String::new()),
        ("x", "assist.sendsNever", String::new()),
    ];
    for (glyph, key, says) in all {
        let room = to.wide - 64.0;
        let title = to.tall(to.t(key), 13.0, room);
        let lines = says.split('\n').filter(|line| !line.is_empty());
        let tall: f32 = lines.map(|line| to.tall(line, 12.0, room)).sum();
        let [x, y, ..] = to.row(title + tall + 24.0);
        let mark = [x + IN, y + 13.0, 14.0, 14.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [x + 46.0, y + 11.0, room, title + 1.0];
        to.push(Cell::new(place, words(13.0, true, false), to.t(key)));
        if !says.is_empty() {
            let place = [x + 46.0, y + 12.0 + title, room, tall + 2.0];
            to.push(Cell::new(place, words(12.0, false, true), says));
        }
    }
    super::told::empty(to, to.t("assist.privacy"));
    for (key, does) in [
        ("assist.sendsRaw", act("sends-copy", "")),
        (
            "plugins.termsLink",
            Act::Launch(super::tools::TERMS.into(), Vec::new()),
        ),
    ] {
        let place = to.row(42.0);
        to.push(Cell::new(place, Look::Leads, to.t(key)).does(does));
    }
    if to.state.open.contains("sends-raw") {
        let text = serde_json::to_string_pretty(&sent).unwrap_or_default();
        let lines = text.lines().count().min(400);
        let tall = lines as f32 * 15.0;
        let [x, y, wide, _] = to.row(tall + 24.0);
        for (nth, line) in text.lines().take(400).enumerate() {
            let inset = (line.len() - line.trim_start().len()) as f32 * 6.0;
            let place = [
                x + 16.0 + inset,
                y + 12.0 + nth as f32 * 15.0,
                wide - 32.0 - inset,
                15.0,
            ];
            to.push(Cell::new(
                place,
                words(11.0, false, true),
                line.trim_start(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::words::words as words_of;
    use super::super::tests::drawn;
    use super::super::Prefs;
    use super::*;

    #[test]
    fn a_model_says_how_much_more_of_the_plan_it_takes() {
        let model = |takes| Model {
            id: "m".into(),
            name: "M".into(),
            far: false,
            takes,
        };
        let words = words_of("en");
        let says = |takes| weighs(&model(takes), &model(Some(2.0)), words);
        assert_eq!(says(Some(2.4)), None, "about the same");
        assert_eq!(says(None), None, "it is not known");
        assert!(says(Some(12.0)).unwrap().contains('6'));
        assert!(says(Some(5.0)).unwrap().contains("2.5"));
        assert!(says(Some(0.2)).unwrap().contains("10"));
    }

    #[test]
    fn only_what_looks_like_a_key_is_one() {
        assert!(is_key("oc_sk_0123456789abcdef"));
        for text in [
            "",
            "sk-ant-0123456789abcdef",
            "oc_short",
            "oc_sk_0123456789 abcdef",
        ] {
            assert!(!is_key(text), "{text}");
        }
    }

    #[test]
    fn a_key_that_is_written_is_never_shown() {
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["assistantAi"] = json!(true);
        let mut prefs = Prefs {
            page: "mind",
            ..Default::default()
        };
        prefs.talk.ready = Some(false);
        prefs.writing = "key";
        prefs.written = "oc_sk_0123456789abcdef".into();
        let sheet = drawn(&prefs, &now, 900.0, "en");
        let field = sheet.field.as_ref().unwrap();
        assert!(!field.text().contains("oc_"), "{}", field.text());
        assert!(
            !format!("{sheet:?}").contains("oc_sk_0"),
            "not even in a log"
        );
    }
}
