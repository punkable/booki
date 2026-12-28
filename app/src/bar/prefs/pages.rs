//! What each page of Settings has.
use super::super::notes::Tone;
use super::super::pill::{said, Glance, Lets, Said};
use super::super::rests::{own, Rest};
use super::super::sheet::{Act, Cell, Kind, Look, Scene, Stands};
use super::build::{at, words, Build, Choice, IN};
use super::{spoken, Pref, Program, Update};
use serde_json::{json, Value};

const LANGUAGES: [(&str, &str); 5] = [
    ("es", "Español"),
    ("en", "English"),
    ("pt", "Português"),
    ("fr", "Français"),
    ("de", "Deutsch"),
];
const REPO: &str = "https://github.com/punkable/booki";
const COINS: [(&str, &str); 2] = [
    (
        "Bitcoin",
        "bc1pltth9wcqnctc2nqa6he6puqpqs83a2rdkxhyk8gk53uvk6v2mnustsq7t3",
    ),
    ("Solana", "JCRkiVEm5sPBNnna1j16CRu5E4VeNWtoj6TThxmVFB4W"),
];
const ASKED: [&str; 8] = [
    "what",
    "data",
    "where",
    "smartscreen",
    "updates",
    "resources",
    "opensource",
    "uninstall",
];

pub(super) fn page(to: &mut Build) {
    match to.state.page {
        "dock" => dock(to),
        "notch" => notch(to),
        "system" => system(to),
        "updates" => super::update::page(to),
        "home" => super::home::page(to),
        "start" => super::start::page(to),
        "parts" => super::parts::page(to),
        "menus" => super::parts::menus(to),
        "profiles" => super::profiles::page(to),
        "rules" => super::rules::page(to),
        "plugins" => super::tools::page(to),
        "pulso" | "estudio" => super::studio::page(to),
        "mind" => super::mind::page(to),
        "assistant" => super::ask::page(to),
        "about" if to.state.news => super::home::news(to),
        "about" => about(to),
        "apps" => super::apps::page(to),
        "widgets" => super::widgets::page(to),
        "appearance" => super::look::page(to),
        "activity" => super::told::activity(to),
        "learning" => super::told::learning(to),
        page => {
            let (_, name, glyph, _) = super::all_pages()
                .find(|(id, ..)| *id == page)
                .expect("only pages there are");
            let title = to.t(name);
            to.title(glyph, title, "");
        }
    }
}

fn act(what: &'static str) -> Act {
    Act::Pref(Pref::Do(what, String::new()))
}
/// "650 ms" → "0.65 s", with no more than it needs.
fn seconds(ms: f32) -> String {
    let text = format!("{:.2}", ms / 1000.0);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text} s")
}

/// How the notch is.
fn notch_scene(to: &Build) -> Scene {
    match to.text("notchMode", "attached") {
        "floating" => Scene::Floating,
        "smart" => Scene::Dot,
        _ => Scene::Attached,
    }
}

/// What is seen of Booki with that in front, and how it is said.
fn stands(to: &Build, window: u8) -> (Stands, &'static str) {
    let hides = to.text("autoHideMode", "smart");
    let goes = match (window, hides) {
        (2, _) if to.on("hideInFullscreen", true) => return (Stands::Nothing, "happens.gone"),
        (0, "edge") => true,
        (0, _) | (_, "off") => false,
        _ => true,
    };
    if !goes {
        let key = if window == 0 {
            "happens.stays"
        } else {
            "happens.over"
        };
        return (Stands::Dock, key);
    }
    let key = match to.text("notchTrigger", "click") {
        "hover" => "happens.hover",
        _ => "happens.click",
    };
    (Stands::Notch(notch_scene(to)), key)
}

/// A desktop with what one is at, and what the dock does with it as it is set.
fn happens(to: &mut Build) {
    to.section_that("eye", to.t("happens.title"), to.t("happens.hint"));
    let window = to.state.at_what.min(2);
    let (seen, key) = stands(to, window);
    let says = to.t(key);
    let under = to.tall(says, 13.0, to.wide - IN * 2.0);
    let [x, y, w, _] = to.row(14.0 + 34.0 + 10.0 + 150.0 + 12.0 + under + 14.0);
    let part = (w - IN * 2.0 - 16.0) / 3.0;
    let ways = ["happens.free", "happens.window", "happens.full"];
    for (nth, key) in ways.into_iter().enumerate() {
        let place = [x + IN + nth as f32 * (part + 8.0), y + 14.0, part, 34.0];
        let on = nth as u8 == window;
        let kind = if on { Kind::Primary } else { Kind::Plain };
        let cell = Cell::new(place, Look::Button { glyph: "", kind }, to.t(key));
        let does = Act::Pref(Pref::Do("at-what", nth.to_string()));
        to.push(cell.chosen(on).does(does));
    }
    let place = [x + IN, y + 58.0, w - IN * 2.0, 150.0];
    to.push(Cell::new(place, Look::Happens(window, seen), ""));
    let place = [x + IN, y + 220.0, w - IN * 2.0, under + 2.0];
    to.push(Cell::new(place, words(13.0, false, false), says));
    to.end("");
}

/// What the notch would say of each sort of news, with something of its own.
fn hears(to: &Build) -> Option<Said> {
    let heard = to.state.heard.as_str();
    if heard.starts_with("notchLive.rest") {
        return rests(to);
    }
    let film = heard == "notchLive.film";
    if film || heard == "notchLive.song" {
        let song = Glance::Song {
            art: String::new(),
            title: to.t(if film { "hears.film" } else { "hears.song" }).into(),
            film,
        };
        return (lets(to, film) != Lets::Nothing).then(|| said(&song, to.words));
    }
    if !to.on(heard, heard != "notices.updates") {
        return None;
    }
    let glance = |glance: Glance| Some(said(&glance, to.words));
    let note = |glyph: &'static str, tone: Tone, name: &str| {
        Some(Said {
            glyph,
            tone: Some(tone.colour()),
            name: name.into(),
            ..Said::default()
        })
    };
    match heard {
        "notchLive.timer" => glance(Glance::Timer {
            left: 754,
            part: 0.5,
        }),
        "notchLive.battery" => glance(Glance::Battery(12.0)),
        "notchLive.volume" => glance(Glance::Volume {
            level: 40.0,
            muted: false,
        }),
        "notchLive.download" => glance(Glance::Download {
            percent: Some(64.0),
            failed: false,
        }),
        "notchLive.capture" => glance(Glance::Capture {
            names: to.t("hears.app").into(),
            camera: true,
        }),
        "notchLive.tray" => glance(Glance::Tray(3)),
        "notices.devices" => note("headphones", Tone::News, to.t("hears.device")),
        "notices.updates" => note("refresh", Tone::News, to.t("hears.updates")),
        "notchAgents" => note("agent-working", Tone::Done, to.t("hears.ai")),
        _ => None,
    }
}

/// What it would say with nothing going on.
fn rests(to: &Build) -> Option<Said> {
    let rest = |glyph, name: &str, value: &str| Rest {
        glyph,
        name: name.into(),
        value: value.into(),
        more: String::new(),
    };
    let rest = match to.text("notchLive.rest", "none") {
        "text" => own(to.text("notchLive.restText", ""))?,
        "next" => rest("calendar", to.t("hears.next"), "16:30"),
        "weather" => rest("cloud-sun", "19°", ""),
        _ => return None,
    };
    Some(said(&Glance::Rest(rest), to.words))
}

fn lets(to: &Build, film: bool) -> Lets {
    let live = at(to.now, "notchLive").as_object();
    live.map_or(Lets::Keys, |live| Lets::of(live, film))
}

/// What of a song, or of a film, is seen there and can be done.
fn plays(to: &mut Build, film: bool) {
    let now = lets(to, film).name();
    let (path, [label, own, keys, all]) = match film {
        true => (
            "notchLive.film",
            [
                to.t("notch.film"),
                to.t("notch.film.keysHint"),
                to.t("notch.film.keys"),
                to.t("notch.film.all"),
            ],
        ),
        false => (
            "notchLive.song",
            [
                to.t("notch.song"),
                to.t("notch.song.keysHint"),
                to.t("notch.song.keys"),
                to.t("notch.song.all"),
            ],
        ),
    };
    let hint = match now {
        "off" => to.t("notch.plays.offHint"),
        "see" => to.t("notch.plays.seeHint"),
        "all" => to.t("notch.plays.allHint"),
        _ => own,
    };
    let options = [
        ("off", to.t("notch.plays.off")),
        ("see", to.t("notch.plays.see")),
        ("keys", keys),
        ("all", all),
    ];
    to.segments(path, now, (label, hint), &options);
}

/// Something of one's own there, for when nothing happens.
fn at_rest(to: &mut Build) {
    let now = match to.text("notchLive.rest", "none") {
        now @ ("next" | "weather" | "text") => now,
        _ => "none",
    };
    let hint = to.words.get(&format!("notch.rest.{now}Hint"));
    let options = [
        ("none", to.t("notch.rest.none")),
        ("next", to.t("notch.rest.next")),
        ("weather", to.t("notch.rest.weather")),
        ("text", to.t("notch.rest.text")),
    ];
    to.segments("notchLive.rest", now, (to.t("notch.rest"), hint), &options);
    if now == "text" {
        let has = to.text("notchLive.restText", "");
        let side = [(to.wide * 0.5).min(320.0), 34.0];
        let place = to.line(to.t("notch.rest.yours"), "", side);
        to.field("notch.text", place, to.t("notch.rest.write"), has);
    }
}

fn dock(to: &mut Build) {
    to.title("dock", to.t("tab.dock"), to.t("dock.pageHint"));
    happens(to);
    to.section("eye", to.t("dock.behavior"));
    let hides = to.text("autoHideMode", "smart");
    to.scenes(
        "autoHideMode",
        hides,
        to.t("beh.hide"),
        &[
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
        ],
    );
    if hides != "off" {
        let now = to.number("autoHideDelay", 450.0);
        let says = (to.t("be.hideDelay"), to.t("be.hideDelayHint"), seconds(now));
        to.slider("autoHideDelay", (now, [0.0, 2500.0, 50.0]), says);
    }
    to.toggle(
        "hideInFullscreen",
        true,
        to.t("be.hideInFullscreen"),
        to.t("be.hideInFullscreenHint"),
    );
    exceptions(to);

    to.section("app", to.t("be.position"));
    place(to);
    let gap = to.number("edgeGap", 12.0);
    let says = if gap == 0.0 {
        to.t("be.edgeGapFlush").to_string()
    } else {
        format!("{gap:.0} px")
    };
    let texts = (to.t("be.edgeGap"), to.t("be.edgeGapHint"), says);
    to.slider("edgeGap", (gap, [0.0, 72.0, 2.0]), texts);
    if to.state.facts.screens.len() > 1 {
        let now = to.number("monitor", -1.0) as i32;
        let mut all = vec![
            (json!(-1), to.t("mon.auto").to_string()),
            (json!(-2), to.t("mon.follow").to_string()),
        ];
        for one in &to.state.facts.screens {
            let [w, h] = one.size;
            let mut says = format!("{} {} · {w}×{h}", to.t("be.monitor"), one.index + 1);
            if one.primary {
                says += &format!(" · {}", to.t("mon.primary"));
            }
            all.push((json!(one.index), says));
        }
        let choice = Choice {
            path: "monitor",
            all,
            now: json!(now),
        };
        let hint = if now == -2 {
            to.t("mon.followHint")
        } else {
            ""
        };
        to.choose(choice, to.t("be.monitor"), hint);
    }
    gestures(to);
    if to.fold("dock.more", to.t("dock.more"), to.t("dock.interactionHint")) {
        let now = to.text("overflowMode", "adapt");
        let options = [
            ("adapt", to.t("overhaul.adapt")),
            ("scroll", to.t("overhaul.scroll")),
        ];
        to.segments(
            "overflowMode",
            now,
            (to.t("overhaul.overflow"), ""),
            &options,
        );
        for (path, label, hint) in [
            ("focusIfRunning", "be.focusRunning", "be.focusRunningHint"),
            ("alwaysOnTop", "be.alwaysOnTop", "be.alwaysOnTopHint"),
            ("taskbarFollow", "be.taskbarFollow", "be.taskbarFollowHint"),
        ] {
            to.toggle(path, true, to.t(label), to.t(hint));
        }
        let settles = to.number("taskbarSettleMs", 1000.0);
        let follows = to.on("taskbarFollow", true);
        // Only for who changed them before.
        if follows && settles != 1000.0 {
            let says = if settles == 0.0 {
                to.t("be.taskbarSettleOff").to_string()
            } else {
                seconds(settles)
            };
            let texts = (to.t("be.taskbarSettle"), to.t("be.taskbarSettleHint"), says);
            to.slider("taskbarSettleMs", (settles, [0.0, 3000.0, 100.0]), texts);
        }
        if follows && !to.on("taskbarHoldWhileHover", true) {
            to.toggle(
                "taskbarHoldWhileHover",
                true,
                to.t("be.taskbarHoldHover"),
                to.t("be.taskbarHoldHoverHint"),
            );
        }
    }
}

/// All that the mouse does besides pressing, told in one place.
fn gestures(to: &mut Build) {
    to.section_that("mouse", to.t("gesture.title"), to.t("gesture.hint"));
    for (path, name, hint) in [
        (
            "gestures.wheelVolume",
            "gesture.wheelVolume",
            "gesture.wheelVolumeHint",
        ),
        (
            "gestures.wheelLook",
            "gesture.wheelLook",
            "gesture.wheelLookHint",
        ),
        ("gestures.middle", "gesture.middle", "gesture.middleHint"),
        (
            "gestures.doubleEmpty",
            "gesture.doubleEmpty",
            "gesture.doubleEmptyHint",
        ),
        ("gestures.dragOut", "gesture.dragOut", "gesture.dragOutHint"),
        ("gestures.dragBar", "gesture.dragBar", "gesture.dragBarHint"),
    ] {
        let own = path.trim_start_matches("gestures.");
        let all = crate::gestures::GESTURES;
        let usual = all.iter().any(|(gesture, on)| *gesture == own && *on);
        to.toggle(path, usual, to.t(name), to.t(hint));
    }
}

/// One picture of the screen: the dock goes where it is clicked.
pub(super) fn place(to: &mut Build) {
    let tall = (to.wide * 0.36).clamp(150.0, 230.0);
    let hint = to.t("be.positionHint");
    let under = to.tall(hint, 12.0, to.wide - IN * 2.0) + 2.0;
    let [x, y, wide, _] = to.row(tall + 34.0 + under);
    let all = [x + IN, y + 14.0, wide - IN * 2.0, tall];
    let label = to.t("be.position");
    to.places.push((label.into(), y));
    to.push(Cell::new(all, Look::Screen, ""));
    let edge = to.text("edge", "bottom");
    let slot = to.text("notchPosition", "center");
    let [x, y, w, h] = all;
    let mut now = String::new();
    for on_edge in ["top", "bottom", "left", "right"] {
        for (nth, on_slot) in ["start", "center", "end"].into_iter().enumerate() {
            let part = nth as f32;
            // The sides leave the corners to the top and the bottom.
            let place = match on_edge {
                "top" => [
                    x + 8.0 + part * (w - 16.0) / 3.0,
                    y + 6.0,
                    (w - 16.0) / 3.0,
                    26.0,
                ],
                "bottom" => [
                    x + 8.0 + part * (w - 16.0) / 3.0,
                    y + h - 32.0,
                    (w - 16.0) / 3.0,
                    26.0,
                ],
                side => {
                    let tall = (h - 72.0) / 3.0;
                    let x = if side == "left" {
                        x + 6.0
                    } else {
                        x + w - 32.0
                    };
                    [x, y + 36.0 + part * tall, 26.0, tall]
                }
            };
            let end = match on_slot {
                "start" => "be.notchStart",
                "center" => "be.notchCenter",
                _ => "be.notchEnd",
            };
            let side = to.words.of("edge", on_edge, "bottom");
            let name = format!("{side} · {}", to.t(end));
            let on = on_edge == edge && on_slot == slot;
            if on {
                now.clone_from(&name);
            }
            let across = matches!(on_edge, "top" | "bottom");
            let act = Act::Pref(Pref::Do("place", format!("{on_edge} {on_slot}")));
            let cell = Cell::new(place, Look::Spot(across), name);
            to.push(cell.chosen(on).does(act));
        }
    }
    // On its own ground: over a bright picture nothing else is read.
    let long = ((to.measure)(&now, 12.0, 600) + 28.0).min(w - 80.0);
    let place = [x + (w - long) / 2.0, y + h / 2.0 - 13.0, long, 26.0];
    to.push(Cell::new(place, Look::Caption, now));
    let place = [x, y + h + 8.0, w, under];
    to.push(Cell::new(place, words(12.0, false, true), hint));
}

/// Chosen apps, each with a way out, and a search to add more.
pub(super) fn chosen_apps(
    to: &mut Build,
    (id, label, hint, empty): (&'static str, &str, &str, &str),
    chosen: &[Program],
    all: &[Program],
) {
    use super::super::tiles::{stand, Picture};
    let face = |one: &Program, place| {
        let picture = Picture::Of(one.path.clone());
        Cell::new(
            place,
            Look::Face(picture, stand(&one.name, &one.path, "app")),
            "",
        )
    };
    let space = to.line(label, hint, [0.0, 0.0]);
    let _ = space;
    let from = to.x + 16.0;
    let end = to.x + to.wide - 16.0;
    let (mut x, mut y) = (from, to.y - 2.0);
    for one in chosen {
        let wide = (to.measure)(&one.name, 12.5, 400).min(200.0) + 66.0;
        if x + wide > end {
            (x, y) = (from, y + 40.0);
        }
        to.push(Cell::new([x, y, wide, 34.0], Look::Tray, ""));
        to.push(face(one, [x + 8.0, y + 8.0, 18.0, 18.0]));
        let name = [x + 33.0, y, wide - 62.0, 34.0];
        to.push(Cell::new(name, words(12.5, false, false), &*one.name));
        let gone = [x + wide - 29.0, y + 5.0, 24.0, 24.0];
        let act = Act::Pref(Pref::Do("app-gone", format!("{id} {}", one.id)));
        let says = format!("{} {}", to.t("beh.removeApp"), one.name);
        to.push(Cell::new(gone, Look::Icon("x"), says).does(act));
        x += wide + 6.0;
    }
    if chosen.is_empty() {
        let wide = (to.measure)(empty, 12.0, 400) + 16.0;
        to.push(Cell::new(
            [x, y, wide, 34.0],
            words(12.0, false, true),
            empty,
        ));
        x += wide;
    }
    let says = to.t("picker.add");
    let wide = (to.measure)(says, 13.0, 600) + 46.0;
    if x + wide > end {
        (x, y) = (from, y + 40.0);
    }
    let open = to.state.writing == id;
    let look = Look::Button {
        glyph: "plus",
        kind: Kind::Plain,
    };
    let next = if open { "search" } else { id };
    let add = Cell::new([x, y, wide, 34.0], look, says);
    to.push(add.does(Act::Pref(Pref::Write(next))));
    y += 46.0;
    if open {
        let field = [from, y, end - from, 34.0];
        to.push(Cell::new(field, Look::Field, to.t("picker.search")));
        y += 40.0;
        let query = to.state.written.trim().to_lowercase();
        let free = all
            .iter()
            .filter(|one| !chosen.iter().any(|other| other.id == one.id));
        let mut found: Vec<&Program> = free
            .filter(|one| one.name.to_lowercase().contains(&query))
            .collect();
        found.sort_by_key(|one| {
            let name = one.name.to_lowercase();
            (!name.starts_with(&query), name)
        });
        if found.is_empty() {
            let says = to.t("picker.none");
            to.push(Cell::new(
                [from, y, end - from, 34.0],
                words(12.5, false, true),
                says,
            ));
            y += 38.0;
        }
        for one in found.into_iter().take(8) {
            let act = Act::Pref(Pref::Do("app-add", format!("{id} {}", one.id)));
            to.push(Cell::new([from, y, end - from, 36.0], Look::Pick, &*one.name).does(act));
            to.push(face(one, [from + 10.0, y + 9.0, 18.0, 18.0]));
            y += 38.0;
        }
        y += 8.0;
    }
    to.y = y;
}

/// The programs in front of which the dock is always away.
fn exceptions(to: &mut Build) {
    for (key, label, hint) in [
        ("hideForApps", "beh.apps", "beh.appsHint"),
        ("alwaysGames", "games.always", "games.hint"),
        ("neverGames", "games.never", "games.hint"),
    ] {
        let kept = at(to.now, key).as_array().into_iter().flatten();
        let kept: Vec<Program> = kept
            .filter_map(Value::as_str)
            .map(|exe| {
                let open = to.state.facts.programs.iter().find(|one| one.id == exe);
                open.cloned().unwrap_or_else(|| {
                    let name = exe.trim_end_matches(".exe");
                    let mut letters = name.chars();
                    let first = letters.next().into_iter().flat_map(char::to_uppercase);
                    Program {
                        id: exe.into(),
                        name: first.chain(letters).collect(),
                        path: String::new(),
                    }
                })
            })
            .collect();
        let texts = (key, to.t(label), to.t(hint), to.t("beh.noApps"));
        chosen_apps(to, texts, &kept, &to.state.facts.programs);
    }
}

fn notch(to: &mut Build) {
    to.title("notch", to.t("notch.section"), to.t("notchPage.hint"));
    if to.text("autoHideMode", "smart") == "off" {
        let goes = (to.t("notchPage.toDock"), Act::Pref(Pref::Go("dock")));
        to.notice(0, to.t("notchPage.idle"), Some(goes));
    }
    to.section("notch", to.t("notchPage.shape"));
    let mode = to.text("notchMode", "attached");
    to.scenes(
        "notchMode",
        mode,
        to.t("beh.hidden"),
        &[
            (
                "attached",
                to.t("beh.attached"),
                to.t("beh.attachedHint"),
                Scene::Attached,
            ),
            (
                "floating",
                to.t("beh.floating"),
                to.t("beh.floatingHint"),
                Scene::Floating,
            ),
            ("smart", to.t("beh.dot"), to.t("beh.dotHint"), Scene::Dot),
        ],
    );
    let opens = to.text("notchTrigger", "click");
    let hover = opens == "hover";
    let hint = to.t(if hover {
        "beh.hoverHint"
    } else {
        "beh.clickHint"
    });
    let options = [
        ("click", to.t("notchPage.click")),
        ("hover", to.t("notchPage.hover")),
    ];
    to.segments("notchTrigger", opens, (to.t("beh.show"), hint), &options);

    let upright = matches!(to.text("edge", "bottom"), "left" | "right");
    let says = to.t(if upright {
        "beh.liveSide"
    } else {
        "beh.liveHint"
    });
    to.section_that("sparkles", to.t("beh.live"), says);
    let said = hears(to);
    let [x, y, w, _] = to.row(128.0);
    let quiet = said.is_none();
    let look = Look::Says(said, notch_scene(to));
    to.push(Cell::new([x + IN, y + 14.0, w - IN * 2.0, 114.0], look, ""));
    if quiet {
        let says = to.t("hears.quiet");
        let long = ((to.measure)(says, 12.0, 600) + 28.0).min(w - 60.0);
        let place = [x + (w - long) / 2.0, y + 52.0, long, 26.0];
        to.push(Cell::new(place, Look::Caption, says));
    }
    plays(to, false);
    plays(to, true);
    to.tells(&[
        (&["notchLive.timer"], true, "timer", "beh.liveTimer"),
        (&["notchLive.battery"], true, "battery", "beh.liveBattery"),
        (&["notices.devices"], true, "headphones", "notices.devices"),
        (&["notchLive.volume"], true, "volume", "beh.liveVolume"),
        (
            &["notchLive.download", "notices.downloads"],
            true,
            "download",
            "beh.liveDownload",
        ),
        (&["notchLive.capture"], true, "mic", "beh.liveCapture"),
        (&["notchLive.tray"], true, "tray", "beh.liveTray"),
        (
            &["notchAgents", "notices.ai"],
            true,
            "agent-working",
            "notices.ai",
        ),
        (&["notices.updates"], false, "refresh", "notices.updates"),
    ]);
    at_rest(to);
    super::told::others(to);

    to.section("eye", to.t("notchPage.away"));
    let aside = to.text("notchVisibility", "auto") != "always";
    let next = if aside { "always" } else { "auto" };
    let act = Act::Pref(Pref::Set("notchVisibility", next.into()));
    to.switch(
        aside,
        act,
        to.t("be.notchPresence"),
        to.t("be.notchPresenceHint"),
    );
    if aside {
        to.toggle("notchLive.hideVideo", true, to.t("presence.hideVideo"), "");
    }
    if to.fold("notch.more", to.t("look.more"), to.t("notchPage.moreHint")) {
        let hint = to.t("notices.critical");
        let name = to.t("presence.criticalPower");
        to.toggle("notchLive.criticalPower", true, name, hint);
        if [false, true]
            .iter()
            .any(|film| lets(to, *film) != Lets::Nothing)
        {
            let now = match to.text("notchMusic", "brief") {
                "playing" => "playing",
                _ => "brief",
            };
            let hint = to.t(match now {
                "playing" => "notch.musicPlayingHint",
                _ => "notch.musicBriefHint",
            });
            let options = [
                ("brief", to.t("notch.musicBrief")),
                ("playing", to.t("notch.musicPlaying")),
            ];
            to.segments("notchMusic", now, (to.t("notch.music"), hint), &options);
        }
        if aside {
            let now = match to.text("notchLive.overMaximized", "dim") {
                now @ ("full" | "hide") => now,
                _ => "dim",
            };
            let hint = to.words.get(&format!("presence.maximized.{now}"));
            let options = [
                ("dim", to.t("presence.maximized.dimShort")),
                ("full", to.t("presence.maximized.fullShort")),
                ("hide", to.t("presence.maximized.hideShort")),
            ];
            let label = (to.t("presence.maximized"), hint);
            to.segments("notchLive.overMaximized", now, label, &options);
            to.toggle("notchLive.predict", true, to.t("presence.predict"), "");
        }
        if hover {
            let now = to.number("revealDelay", 120.0);
            let texts = (
                to.t("beh.revealDelay"),
                to.t("beh.revealDelayHint"),
                seconds(now),
            );
            to.slider("revealDelay", (now, [0.0, 1000.0, 50.0]), texts);
        } else if !upright {
            to.toggle(
                "notchLive.hoverPreview",
                false,
                to.t("presence.preview"),
                "",
            );
        }
    }
}

/// A shortcut: what it is, and a way to have another or none.
fn shortcut(to: &mut Build, path: &'static str, usual: &'static str, label: &str, hint: &str) {
    let kept = at(to.now, path).as_str().unwrap_or(usual).to_string();
    keys_row(to, path, &kept, (label, hint));
}

fn keys_row(to: &mut Build, path: &'static str, kept: &str, (label, hint): (&str, &str)) {
    let listens = to.state.listens == Some(path);
    let lang = to.text("language", "system");
    let lang = if lang == "system" {
        crate::native_text::current()
    } else {
        lang
    };
    let says = match kept {
        _ if listens => to.t("sc.press").to_string(),
        "" => "—".into(),
        kept => spoken(kept, lang),
    };
    let side = (to.wide * 0.4).clamp(170.0, 240.0);
    let [x, y, w, h] = to.line(label, hint, [side, 34.0]);
    let keys = Cell::new([x, y, w, h], Look::Keys, says).says(label);
    to.push(keys.chosen(listens).does(Act::Pref(Pref::Keys(path))));
    if !kept.is_empty() {
        // In it, at its end.
        let none = [x + w - h, y, h, h];
        let none = Cell::new(none, Look::Icon("x"), to.t("sc.clear")).says(label);
        to.push(none.does(Act::Pref(Pref::NoKeys(path))));
    }
}

/// The shortcut of a pin, and why the last one could not be.
pub(super) fn pin_shortcut(to: &mut Build, pin: &crate::config::PinnedApp) {
    let refused = to.state.refused.as_ref().filter(|(id, ..)| *id == pin.id);
    let refused = refused.map(|(_, why, keys)| {
        let keys = spoken(keys, crate::native_text::current());
        let says = to.words.get(&format!("sc.pin.{why}"));
        says.replace("{keys}", &keys)
    });
    let kept = pin.hotkey.clone().unwrap_or_default();
    let hint = to.t("sc.pinHint");
    keys_row(
        to,
        "pin.keys",
        &kept,
        (to.t("sc.pin"), refused.as_deref().unwrap_or(hint)),
    );
}

fn system(to: &mut Build) {
    to.title("settings", to.t("overhaul.system"), to.t("system.pageHint"));
    let on = to.state.facts.autostart;
    let on = on.unwrap_or_else(|| to.on("autostart", false));
    let facts = &to.state.facts;
    let new = matches!(
        facts.update,
        Update::There(_) | Update::Coming(..) | Update::Ready(..)
    );
    let version = match &facts.update {
        _ if new => to.t("system.new").to_string(),
        Update::None => to.words.with("system.latest", "v", &facts.version),
        _ => facts.version.clone(),
    };
    let keys = match facts.taken.len() {
        0 => to.t("system.keysWell").to_string(),
        some => to.words.with("system.keysTaken", "n", &some.to_string()),
    };
    let kept = !to.text("backupFolder", "").is_empty() && facts.copy != crate::keeper::How::Waits;
    let found = |key: &str, page| Act::Pref(Pref::Found(to.t(key).into(), page));
    let some = |yes: bool, one: &str, other: &str| to.t(if yes { one } else { other }).to_string();
    let all = vec![
        (
            "refresh",
            to.t("system.version"),
            version,
            Act::Pref(Pref::Go("updates")),
        ),
        (
            "power",
            to.t("system.starts"),
            some(on, "system.alone", "system.byHand"),
            found("be.autostart", "system"),
        ),
        (
            "keyboard",
            to.t("tab.shortcuts"),
            keys,
            found("sc.toggle", "system"),
        ),
        (
            "cloud",
            to.t("backup.auto"),
            some(kept, "system.kept", "system.notKept"),
            found("backup.auto", "profiles"),
        ),
    ];
    let many = if to.wide < 760.0 { 2 } else { 4 };
    to.quicks(all, many);

    to.section("globe", to.t("system.begin"));
    let mut all = vec![(json!("system"), to.t("lang.system").to_string())];
    all.extend(LANGUAGES.map(|(id, name)| (json!(id), name.to_string())));
    let choice = Choice {
        path: "language",
        all,
        now: json!(to.text("language", "system")),
    };
    to.choose(choice, to.t("ap.language"), to.t("gen.langHint"));
    let texts = (to.t("be.autostart"), to.t("beh.autostartHint"));
    to.switch(on, act("autostart"), texts.0, texts.1);
    to.toggle(
        "contextMenu",
        true,
        to.t("gen.ctxMenu"),
        to.t("gen.ctxMenuHint"),
    );

    to.section("keyboard", to.t("tab.shortcuts"));
    if !to.state.facts.taken.is_empty() {
        let lang = crate::native_text::current();
        let taken = to.state.facts.taken.iter();
        let taken: Vec<String> = taken.map(|keys| spoken(keys, lang)).collect();
        let says = to.words.with("sc.taken", "keys", &taken.join(", "));
        to.notice(2, &says, None);
    }
    shortcut(to, "hotkey", "", to.t("sc.toggle"), to.t("sc.global"));
    let space = "Ctrl+Alt+Space";
    shortcut(
        to,
        "launcherHotkey",
        space,
        to.t("sc.launcher"),
        to.t("sc.launcherHint"),
    );
    let now = to.text("hotkeyModifier", "Alt");
    let lang = crate::native_text::current();
    let hint = to.words.with("sc.posHint", "mod", &spoken(now, lang));
    to.toggle("positionHotkeys", true, to.t("sc.positions"), &hint);
    if to.on("positionHotkeys", true) {
        let [x, y, w, h] = to.line(to.t("sc.posMod"), "", [264.0_f32, 32.0]);
        let wide = (w - 18.0) / 4.0;
        for (nth, key) in ["Ctrl", "Alt", "Shift", "Super"].into_iter().enumerate() {
            let on = now.split('+').any(|one| one == key);
            let place = [x + nth as f32 * (wide + 6.0), y, wide, h];
            let look = Look::Button {
                glyph: "",
                kind: if on { Kind::Primary } else { Kind::Plain },
            };
            let act = Act::Pref(Pref::Do("modifier", key.into()));
            to.push(
                Cell::new(place, look, spoken(key, lang))
                    .chosen(on)
                    .does(act),
            );
        }
    }

    to.section("shield", to.t("system.privacy"));
    to.line(to.t("system.sealed"), to.t("system.sealedHint"), [0.0, 0.0]);
    let hint = to.t("gen.captureVisibleHint");
    to.toggle("captureVisible", false, to.t("gen.captureVisible"), hint);
    to.leads(to.t("system.copies"), to.t("system.copiesHint"), "profiles");
    let data = if cfg!(debug_assertions) {
        "%APPDATA%\\Booki Dev"
    } else {
        "%APPDATA%\\Booki"
    };
    let label = (to.t("system.folder"), data);
    to.button(label, to.t("system.open"), Kind::Plain, act("open-data"));
    to.end(to.t("faq.fact.net"));

    to.section_that("info", to.t("system.wrong"), to.t("system.wrongHint"));
    let label = (
        to.t("overhaul.diagnostics"),
        to.t("overhaul.diagnosticsHint"),
    );
    to.button(label, to.t("ap.export"), Kind::Plain, act("diagnostics"));
    let label = (to.t("faq.link.issues"), to.t("system.issuesHint"));
    let issues = Act::Launch(format!("{REPO}/issues"), Vec::new());
    to.button(label, to.t("system.open"), Kind::Plain, issues);
    if to.state.undoes {
        let label = (to.t("system.wasReset"), to.t("system.wasResetHint"));
        to.button(label, to.t("act.undo"), Kind::Primary, act("reset-undo"));
    } else {
        let armed = to.state.armed == Some("reset");
        let (says, kind) = if armed {
            (to.t("ab.resetConfirm"), Kind::Danger)
        } else {
            (to.t("act.reset"), Kind::Plain)
        };
        let label = (to.t("system.reset"), to.t("ab.resetHint"));
        to.button(label, says, kind, act("reset"));
    }
    to.end("");
    to.open();
    to.leads(to.t("ab.title"), to.t("ab.pageHint"), "about");
}

fn about(to: &mut Build) {
    to.title("info", to.t("ab.title"), to.t("ab.pageHint"));
    let says = to.t("ab.whatsNew");
    let button = (to.measure)(says, 13.0, 600) + 30.0;
    let name = format!("Booki v{}", to.state.facts.version);
    let line = to.t("ab.tagline");
    let [x, y] = to.pond(&name, line, 170.0);
    let place = [x, y, button, 32.0];
    let look = Look::Button {
        glyph: "",
        kind: Kind::Plain,
    };
    to.push(Cell::new(place, look, says).does(act("whats-new")));
    to.open();
    let wide = to.wide;
    for (glyph, key) in [
        ("zap", "ab.engine"),
        ("shield", "ab.private"),
        ("globe", "ab.open"),
    ] {
        let tall = to.tall(to.t(key), 12.5, wide - 62.0);
        let [x, y, ..] = to.row((tall + 22.0).max(42.0));
        let high = (tall + 22.0).max(42.0);
        let mark = [x + IN, y + (high - 16.0) / 2.0, 16.0, 16.0];
        to.push(Cell::new(mark, Look::Mark(glyph, Kind::Primary), ""));
        let place = [
            x + 46.0,
            y + (high - tall) / 2.0 - 1.0,
            wide - 62.0,
            tall + 2.0,
        ];
        to.push(Cell::new(place, words(12.5, false, false), to.t(key)));
    }
    for (key, address) in [
        ("faq.link.repo", REPO.to_string()),
        ("faq.link.issues", format!("{REPO}/issues")),
        ("faq.link.license", format!("{REPO}/blob/main/LICENSE")),
    ] {
        let place = to.row(44.0);
        let cell = Cell::new(place, Look::Leads, to.t(key));
        to.push(cell.does(Act::Launch(address, Vec::new())));
    }
    if to.fold("faq", to.t("faq.title"), to.t("faq.intro")) {
        for one in ASKED {
            let (asks, says) = (
                to.words.get(&format!("faq.q.{one}")),
                to.words.get(&format!("faq.a.{one}")),
            );
            let room = wide - 32.0;
            let (ask, say) = (to.tall(asks, 13.0, room), to.tall(says, 12.5, room));
            let [x, y, ..] = to.row(ask + say + 32.0);
            to.push(Cell::new(
                [x + 16.0, y + 12.0, room, ask],
                words(13.0, true, false),
                asks,
            ));
            let place = [x + 16.0, y + 17.0 + ask, room, say + 2.0];
            to.push(Cell::new(place, words(12.5, false, true), says));
        }
    }
    let hint = to.t("ab.donateHint").trim_end_matches([' ', ':']);
    if to.fold("donate", to.t("ab.free"), hint) {
        for (name, address) in COINS {
            let copied = to.state.armed == Some(name);
            let says = to.t(if copied { "ab.copied" } else { "ab.copy" });
            let act = Act::Pref(Pref::Do("copy-coin", name.into()));
            to.button((name, address), says, Kind::Plain, act);
        }
    }
}

pub(crate) fn coin(name: &str) -> Option<(&'static str, &'static str)> {
    COINS.into_iter().find(|(coin, _)| *coin == name)
}
