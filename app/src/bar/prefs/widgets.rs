//! The page of the widgets: those on the dock, the library, and what each one
//! can be told.
use super::super::cards::{self, card, Readings, Sight};
use super::super::sheet::{Act, Cell, Kind, Look};
use super::super::words::Words;
use super::build::{at, words, Build, Choice};
use super::look::{colour, TINT};
use super::Pref;
use crate::colour::{hex, parse};
use crate::config::PinnedApp;
use serde_json::{json, Value};
use std::sync::OnceLock;

/// In their shelves, in the order most people would want them.
pub(super) const SHELVES: [(&str, &[&str]); 4] = [
    ("widgets.time", &["clock", "calendar", "weather"]),
    (
        "overhaul.system",
        &[
            "system",
            "battery",
            "devices",
            "wifi",
            "bluetooth",
            "winsettings",
        ],
    ),
    ("w.media", &["media", "volume"]),
    (
        "design.utilityWidgets",
        &[
            "assistant",
            "ai",
            "notes",
            "clipboard",
            "focus",
            "collector",
            "updates",
            "lighting",
        ],
    ),
];
/// Words people look for that are not in a widget's name.
const ALSO: [(&str, &str); 3] = [
    ("ai", "chatgpt claude codex opencode hermes cursor"),
    ("assistant", "booki chat ai opencode capybara"),
    ("devices", "usb bluetooth"),
];

/// How an agent and what it reports are, and which can report.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Bridge {
    pub statusline: bool,
    pub seen: Option<i64>,
    pub limits: bool,
    /// By their id: the ones on this PC, and whether they report.
    pub agents: Vec<(String, bool)>,
}

/// Readings to show what a widget is like, when there are none.
fn example() -> &'static Readings {
    static ALL: OnceLock<Readings> = OnceLock::new();
    ALL.get_or_init(|| {
        fn of<T: serde::de::DeserializeOwned>(value: Value) -> Option<T> {
            serde_json::from_value(value).ok()
        }
        Readings {
            media: of(
                json!({ "title": "Blue in Green", "artist": "Miles Davis", "playing": true }),
            ),
            volume: Some((55.0, false)),
            battery: Some(Some((78.0, false))),
            load: of(json!({ "cpu": 24.0, "mem": 58.0, "disk": 71.0, "net_down_kbps": 840.0 })),
            devices: of(json!([{ "name": "Headphones", "level": 72.0, "kind": "headset" }])),
            plans: of(json!([{ "id": "claude", "name": "Claude", "detected": true,
                "windows": [{ "label": "5h", "percent": 42.0 }] }]))
            .unwrap_or_default(),
            updates: Some(of(json!([{ "id": "a" }, { "id": "b" }, { "id": "c" }]))),
            wifi: of(json!({ "adapter": true, "connected": true, "ssid": "Home", "signal": 82.0 })),
            bluetooth: Some(Some(true)),
            weather: of(
                json!({ "temperature_2m": 21.0, "temperature_max": 25.0, "temperature_min": 14.0 }),
            )
            .map(|now| ("40,-3".to_string(), Ok(now)))
            .into_iter()
            .collect(),
            ..Default::default()
        }
    })
}

/// Every widget on the dock, with the name of the group it is in.
fn pinned(now: &Value) -> Vec<(PinnedApp, String)> {
    let all: Vec<PinnedApp> = serde_json::from_value(now["pinned"].clone()).unwrap_or_default();
    let mut found = Vec::new();
    for pin in all {
        if pin.kind == "widget" {
            found.push((pin, String::new()));
        } else {
            let inside = pin.children.iter().filter(|child| child.kind == "widget");
            found.extend(inside.map(|child| (child.clone(), pin.name.clone())));
        }
    }
    found
}

fn preview(to: &Build, pin: &PinnedApp) -> Look {
    let mut pin = pin.clone();
    let widget = cards::widget_of(&pin).to_string();
    let style = pin.style.get_or_insert_with(|| json!({}));
    if widget == "weather" && style["latitude"].is_null() {
        style["latitude"] = 40.into();
        style["longitude"] = (-3).into();
        style["city"] = "Madrid".into();
    }
    let sight = Sight {
        now: to.eyes.now,
        words: to.words,
        seen: example(),
        turn: 0,
        ignored: &[],
        player: None,
    };
    Look::Widget(Box::new(card(&pin, &sight)))
}

fn one(widget: &str) -> PinnedApp {
    PinnedApp {
        kind: "widget".into(),
        widget: Some(widget.into()),
        ..Default::default()
    }
}

/// What a widget on the dock is called: one device goes by its own name.
fn called<'a>(pin: &'a PinnedApp, words: &'a Words) -> &'a str {
    let device = pin
        .style
        .as_ref()
        .and_then(|style| style["device"].as_str());
    match device.filter(|name| !name.is_empty()) {
        Some(name) => name,
        None => words.widget(cards::widget_of(pin)),
    }
}

pub(super) fn page(to: &mut Build) {
    let pins = pinned(to.now);
    let open = to.state.pin.as_deref();
    let found = pins.iter().find(|(pin, _)| Some(pin.id.as_str()) == open);
    if let Some((pin, group)) = found {
        return detail(to, pin, Some(group));
    }
    if let Some(draft) = to.state.draft.clone() {
        return detail(to, &draft, None);
    }
    to.title("widgets", to.t("tab.widgets"), to.t("apps.widgetsHint"));
    if !pins.is_empty() {
        head(to, to.t("gallery.onDock"), pins.len(), None);
        let many = columns(to, 190.0);
        let wide = (to.wide - 10.0 * (many - 1.0)) / many;
        for (at, (pin, group)) in pins.iter().enumerate() {
            let place = grid(to, at, many, [wide, 116.0]);
            to.push(
                Cell::new(place, Look::Leaf, called(pin, to.words))
                    .does(act("widget-open", &pin.id)),
            );
            shown(
                to,
                pin,
                [place[0] + 12.0, place[1] + 12.0, wide - 24.0, 60.0],
            );
            let name = [place[0] + 14.0, place[1] + 78.0, wide - 28.0, 18.0];
            let text = called(pin, to.words).to_string();
            to.push(Cell::new(name, words(12.5, true, false), text));
            if !group.is_empty() {
                let under = [place[0] + 14.0, place[1] + 95.0, wide - 28.0, 15.0];
                to.push(Cell::new(under, words(11.0, false, true), &**group));
            }
        }
        to.y += (pins.len() as f32 / many).ceil() * 126.0 + 14.0;
    }
    head(to, to.t("gallery.explore"), 0, Some("widgets"));
    let query = if to.state.writing == "widgets" {
        to.state.written.trim().to_lowercase()
    } else {
        String::new()
    };
    let fits = |widget: &str, words: &Words| {
        let about = words.get(&format!("widget.{widget}Desc"));
        let also = ALSO.iter().find(|(id, _)| *id == widget);
        let also = also.map_or("", |(_, more)| more);
        let whole = format!("{} {about} {also}", words.widget(widget)).to_lowercase();
        query.split_whitespace().all(|term| whole.contains(term))
    };
    let mut any = false;
    for (shelf, all) in SHELVES {
        let all: Vec<&str> = all
            .iter()
            .copied()
            .filter(|one| fits(one, to.words))
            .collect();
        if all.is_empty() {
            continue;
        }
        any = true;
        let name = [to.x + 2.0, to.y, to.wide, 20.0];
        to.push(Cell::new(name, Look::Label, to.t(shelf)));
        to.y += 26.0;
        let many = columns(to, 220.0);
        let wide = (to.wide - 10.0 * (many - 1.0)) / many;
        let about = |widget: &str| to.words.get(&format!("widget.{widget}Desc"));
        let under = all.iter().map(|one| to.tall(about(one), 11.5, wide - 28.0));
        let under = under.fold(0.0, f32::max).min(48.0);
        let tall = 100.0 + under + 12.0;
        for (at, widget) in all.iter().enumerate() {
            let place = grid(to, at, many, [wide, tall]);
            let here: Vec<_> = pins
                .iter()
                .filter(|(pin, _)| cards::widget_of(pin) == *widget)
                .collect();
            let name = to.words.widget(widget);
            to.push(Cell::new(place, Look::Leaf, name).does(act("widget-look", widget)));
            let pin = here
                .first()
                .map_or_else(|| one(widget), |(pin, _)| pin.clone());
            shown(
                to,
                &pin,
                [place[0] + 12.0, place[1] + 12.0, wide - 24.0, 60.0],
            );
            let title = [place[0] + 14.0, place[1] + 78.0, wide - 60.0, 18.0];
            to.push(Cell::new(title, words(13.0, true, false), name));
            let text = about(widget).to_string();
            let line = [place[0] + 14.0, place[1] + 97.0, wide - 28.0, under + 2.0];
            to.push(Cell::new(line, words(11.5, false, true), text));
            let key = if here.is_empty() {
                "widgetFlow.addNamed"
            } else {
                "gallery.anotherNamed"
            };
            let says = to.words.with(key, "name", name);
            let plus = [place[0] + wide - 38.0, place[1] + 72.0, 28.0, 28.0];
            to.push(Cell::new(plus, Look::Icon("plus"), says).does(act("widget-add", widget)));
            if !here.is_empty() {
                let mark = [place[0] + wide - 26.0, place[1] + 10.0, 14.0, 14.0];
                to.push(Cell::new(mark, Look::Mark("check", Kind::Primary), ""));
            }
        }
        to.y += (all.len() as f32 / many).ceil() * (tall + 10.0) + 12.0;
    }
    if !any {
        let place = [to.x, to.y, to.wide, 40.0];
        to.push(Cell::new(place, words(13.0, false, true), to.t("add.none")));
        to.y += 46.0;
    }
}

fn act(what: &'static str, about: &str) -> Act {
    Act::Pref(Pref::Do(what, about.into()))
}
fn columns(to: &Build, least: f32) -> f32 {
    ((to.wide + 10.0) / (least + 10.0)).floor().clamp(1.0, 4.0)
}
fn grid(to: &Build, at: usize, many: f32, [wide, tall]: [f32; 2]) -> [f32; 4] {
    let (column, row) = (at as f32 % many, (at as f32 / many).floor());
    [
        to.x + column * (wide + 10.0),
        to.y + row * (tall + 10.0),
        wide,
        tall,
    ]
}
/// Its card in the middle of a room, as long as it is on the dock.
fn shown(to: &mut Build, pin: &PinnedApp, [x, y, w, h]: [f32; 4]) {
    let look = preview(to, pin);
    let span = cards::cells(pin);
    let tall = 44.0;
    let long = (tall * f32::from(span) + 6.0 * f32::from(span - 1)).min(w);
    let place = [x + (w - long) / 2.0, y + (h - tall) / 2.0, long, tall];
    to.push(Cell::new(place, look, ""));
}

/// The name of a part of the page, how many there are, and where to look for
/// one.
pub(super) fn head(to: &mut Build, title: &str, many: usize, search: Option<&'static str>) {
    to.places.push((title.into(), to.y));
    let long = (to.measure)(title, 15.0, 600) + 6.0;
    let place = [to.x + 2.0, to.y + 4.0, long, 22.0];
    to.push(Cell::new(place, words(15.0, true, false), title));
    if many > 0 {
        let place = [to.x + long + 8.0, to.y + 5.0, 40.0, 22.0];
        to.push(Cell::new(place, words(12.5, false, true), many.to_string()));
    }
    if let Some(id) = search {
        let wide = (to.wide - long - 20.0).min(250.0);
        let place = [to.x + to.wide - wide, to.y, wide, 32.0];
        to.field(id, place, to.t("design.widgetsSearch"), "");
    }
    to.y += 42.0;
}

/// Where it is, and the way back.
pub(super) fn crumbs(to: &mut Build, parent: &str, name: &str) {
    let long = (to.measure)(parent, 22.0, 600) + 6.0;
    let place = [to.x, to.y, long, 30.0];
    let look = Look::Words {
        size: 22.0,
        bold: true,
        quiet: true,
        middle: false,
    };
    to.push(Cell::new(place, look, parent).does(act("back", "")));
    let mark = [to.x + long + 6.0, to.y + 9.0, 13.0, 13.0];
    to.push(Cell::new(
        mark,
        Look::Mark("chevron-right", Kind::Quiet),
        "",
    ));
    let x = to.x + long + 28.0;
    let place = [x, to.y, to.x + to.wide - x, 30.0];
    to.push(Cell::new(place, words(22.0, true, false), name));
    to.y += 50.0;
}

fn detail(to: &mut Build, pin: &PinnedApp, group: Option<&String>) {
    let widget = cards::widget_of(pin).to_string();
    let name = called(pin, to.words).to_string();
    crumbs(to, to.t("tab.widgets"), &name);
    // Itself, where it is, and what can be done with it.
    to.open();
    let [x, y, wide, _] = to.row(96.0);
    let half = (wide * 0.42).min(260.0);
    shown(to, pin, [x + 14.0, y + 14.0, half, 68.0]);
    let says = match group {
        Some(group) if group.is_empty() => to.t("gallery.onDock").to_string(),
        Some(group) => to.words.with("gallery.inGroup", "group", group),
        None => to.words.get(&format!("widget.{widget}Desc")).to_string(),
    };
    let (label, glyph, kind, does) = match group {
        Some(_) => ("apps.remove", "trash", Kind::Plain, "widget-remove"),
        None => ("widget.add", "plus", Kind::Primary, "widget-keep"),
    };
    let label = to.t(label);
    let long = (to.measure)(label, 13.0, 600) + 48.0;
    let button = [x + wide - long - 14.0, y + 32.0, long, 32.0];
    let left = x + half + 30.0;
    let room = button[0] - left - 10.0;
    let title = [left, y + 26.0, room, 20.0];
    to.push(Cell::new(title, words(14.5, true, false), &*name));
    let line = [left, y + 46.0, room, 34.0];
    to.push(Cell::new(line, words(12.0, false, true), says));
    let look = Look::Button { glyph, kind };
    to.push(
        Cell::new(button, look, label)
            .says(&*name)
            .does(act(does, &pin.id)),
    );

    to.section("sliders", to.t("widgetFlow.content"));
    content(to, &widget);
    to.section("palette", to.t("widgetFlow.appearance"));
    let now = match to.text("pin.variant", "glass") {
        now @ ("solid" | "minimal") => now,
        _ => "glass",
    };
    let options = [
        ("glass", to.t("w.v.glass")),
        ("solid", to.t("w.v.solid")),
        ("minimal", to.t("w.v.minimal")),
    ];
    to.segments("pin.variant", now, (to.t("w.variant"), ""), &options);
    if widget != "system" {
        let span = at(to.now, "pin.span").as_u64().unwrap_or(0);
        let now = ["auto", "1", "2", "3"][(span as usize).min(3)];
        let options = [
            ("auto", to.t("overhaul.automatic")),
            ("1", to.t("w.span1")),
            ("2", to.t("w.span2")),
            ("3", to.t("w.span3")),
        ];
        to.segments("pin.span", now, (to.t("overhaul.widgetSize"), ""), &options);
    }
    let own = parse(to.text("pin.color", ""));
    to.line(to.t("w.color"), "", [0.0, 0.0]);
    colour(to, &TINT, own.unwrap_or_else(|| cards::accent(&widget)));
    if group.is_some() {
        to.section("keyboard", to.t("sc.pin"));
        super::pages::pin_shortcut(to, pin);
    }
}

/// One of a few of a widget's style; "" is what it does by itself.
fn pick(to: &mut Build, path: &'static str, label: &str, all: &[(Value, &str)]) {
    let now = at(to.now, path).clone();
    let all = all
        .iter()
        .map(|(value, says)| (value.clone(), says.to_string()));
    let choice = Choice {
        path,
        all: all.collect(),
        now,
    };
    to.choose(choice, label, "");
}

/// A line of explanation.
pub(super) fn note(to: &mut Build, says: &str) {
    super::told::empty(to, says);
}

fn windows(to: &mut Build, page: &str) {
    let open = Act::Launch(page.into(), Vec::new());
    let place = to.row(48.0);
    to.push(Cell::new(place, Look::Leads, to.t("widgetFlow.windowsSettings")).does(open));
}

fn content(to: &mut Build, widget: &str) {
    let auto = to.t("overhaul.automatic");
    match widget {
        "clock" => {
            let all = [
                (Value::Null, auto),
                (json!("12"), to.t("widgetFlow.hour12")),
                (json!("24"), to.t("widgetFlow.hour24")),
            ];
            pick(to, "pin.hourCycle", to.t("widgetFlow.timeFormat"), &all);
            to.toggle("pin.showSeconds", false, to.t("widgetFlow.seconds"), "");
            to.toggle("pin.showDate", true, to.t("widgetFlow.date"), "");
        }
        "weather" => {
            let city = to.text("pin.city", "");
            let none = to.t("focus.noCity");
            let city = if city.is_empty() { none } else { city };
            to.line(to.t("widgetFlow.city"), city, [0.0, 0.0]);
            let (x, y, wide) = (to.x + 16.0, to.y - 4.0, to.wide - 32.0);
            let field = [x, y, wide, 34.0];
            to.field("city", field, to.t("weather.searchCity"), "");
            to.y += 42.0;
            for (nth, (name, about)) in to.state.facts.cities.iter().enumerate() {
                let place = [to.x + 12.0, to.y, to.wide - 24.0, 44.0];
                let cell = Cell::new(place, Look::Two, &**name).says(&**about);
                to.cells.push(cell.does(act("city", &nth.to_string())));
                to.y += 46.0;
            }
            let now = match to.text("pin.units", "celsius") {
                "fahrenheit" => "fahrenheit",
                _ => "celsius",
            };
            let options = [
                ("celsius", to.t("premium.celsius")),
                ("fahrenheit", to.t("premium.fahrenheit")),
            ];
            to.segments("pin.units", now, (to.t("weather.units"), ""), &options);
        }
        "system" => {
            let chosen: Vec<String> = match at(to.now, "pin.metrics").as_array() {
                Some(all) => all
                    .iter()
                    .filter_map(|one| Some(one.as_str()?.into()))
                    .collect(),
                None => vec!["cpu".into(), "ram".into()],
            };
            let all = [
                ("cpu", "CPU"),
                ("ram", "RAM"),
                ("disk", to.t("w.disk")),
                ("net", to.t("w.net")),
            ];
            let [x, y, w, h] = to.line(
                to.t("widgets.metrics"),
                to.t("widgets.metricsHint"),
                [330.0_f32.min(to.wide - 32.0), 32.0],
            );
            let wide = (w - 18.0) / 4.0;
            for (nth, (id, says)) in all.into_iter().enumerate() {
                let on = chosen.iter().any(|one| one == id);
                let kind = if on { Kind::Primary } else { Kind::Plain };
                let look = Look::Button { glyph: "", kind };
                let place = [x + nth as f32 * (wide + 6.0), y, wide, h];
                let cell = Cell::new(place, look, says).chosen(on);
                to.push(cell.does(act("metric", id)));
            }
        }
        "devices" => {
            let own = to.text("pin.device", "").to_string();
            let mut all = vec![(json!(""), to.t("widgetFlow.allDevices").to_string())];
            let there = to.eyes.around.readings.devices.iter().flatten();
            let there = there.map(|device| device.name.clone());
            let mut names: Vec<String> = there.collect();
            if !own.is_empty() && !names.contains(&own) {
                names.push(own.clone());
            }
            all.extend(names.into_iter().map(|name| (json!(name), name)));
            let choice = Choice {
                path: "pin.device",
                all,
                now: json!(own),
            };
            to.choose(choice, to.t("widgetFlow.device"), "");
            if own.is_empty() {
                to.toggle("pin.rotate", true, to.t("widgetFlow.rotate"), "");
            }
            note(to, to.t("refine.deviceNote"));
        }
        "ai" => agents(to),
        "assistant" => to.leads(to.t("assist.title"), to.t("assist.hint"), "assistant"),
        "media" => {
            let texts = (to.t("w.mediaScrollVolume"), to.t("w.mediaScrollVolumeHint"));
            to.toggle("pin.scrollVolume", false, texts.0, texts.1);
        }
        "volume" => {
            let now = to.number("pin.volumeStep", 3.0);
            let texts = (to.t("widgetFlow.volumeStep"), "", format!("{now:.0}%"));
            to.slider("pin.volumeStep", (now, [1.0, 10.0, 1.0]), texts);
        }
        "notes" => {
            let many = at(to.now, "pin.notes").as_array().map_or(0, Vec::len);
            let says = to.words.with("notes.where", "n", &many.to_string());
            note(to, &says);
        }
        "focus" => {
            let runs = at(to.now, "pin.endsAt")
                .as_f64()
                .is_some_and(|end| end > 0.0);
            let hint = if runs {
                to.t("widgetFlow.runningDuration")
            } else {
                ""
            };
            let now = to.number("pin.minutes", 25.0);
            let texts = (to.t("widgetFlow.duration"), hint, format!("{now:.0} min"));
            to.slider("pin.minutes", (now, [1.0, 180.0, 1.0]), texts);
            to.toggle("pin.dnd", false, to.t("focus.dnd"), to.t("focus.dndHint"));
            let hint = to.t("focus.tuckHint");
            to.toggle("pin.tuckDuringFocus", false, to.t("focus.tuck"), hint);
        }
        "clipboard" => clipboard(to),
        "collector" => {
            note(to, to.t("widgetFlow.sharedSettings"));
            collector(to);
        }
        "updates" => {
            let many = at(to.now, "ignoredUpdates").as_array().map_or(0, Vec::len);
            let label = (to.t("widgetFlow.ignoredUpdates"), many.to_string());
            let says = to.t("widgetFlow.restoreUpdates");
            to.button(
                (label.0, &label.1),
                says,
                Kind::Plain,
                act("restore-updates", ""),
            );
        }
        "lighting" => {
            note(to, to.t("widget.lightingDesc"));
            let place = to.row(48.0);
            let cell = Cell::new(place, Look::Leads, to.t("widgetFlow.manageLighting"));
            to.push(cell.does(act("lamps", "")));
        }
        other => note(to, to.words.get(&format!("widget.{other}Desc"))),
    }
    if matches!(widget, "clock" | "calendar") {
        let all = [
            (Value::Null, auto),
            (json!(1), to.t("widgetFlow.monday")),
            (json!(0), to.t("widgetFlow.sunday")),
        ];
        pick(to, "pin.weekStart", to.t("widgetFlow.weekStart"), &all);
    }
    if matches!(widget, "media" | "battery" | "devices" | "ai") {
        let texts = (to.t("overhaul.relevant"), to.t("overhaul.relevantHint"));
        to.toggle("pin.hideWhenUnavailable", false, texts.0, texts.1);
    }
    match widget {
        "wifi" => windows(to, "ms-settings:network-wifi"),
        "bluetooth" => windows(to, "ms-settings:bluetooth"),
        "winsettings" => windows(to, "ms-settings:"),
        "battery" => windows(to, "ms-settings:batterysaver"),
        "volume" | "media" => windows(to, "ms-settings:sound"),
        "calendar" => windows(to, "ms-settings:dateandtime"),
        _ => {}
    }
    if matches!(widget, "devices" | "system" | "updates" | "lighting") {
        to.leads(
            to.t("plugins.title"),
            to.t("widgetFlow.connectionsHint"),
            "plugins",
        );
    }
}

fn agents(to: &mut Build) {
    let view = to.text("pin.aiView", "usage").to_string();
    let options = [
        ("activity", to.t("sessions.activity")),
        ("usage", to.t("sessions.usage")),
        ("both", to.t("sessions.both")),
    ];
    to.segments("pin.aiView", &view, (to.t("sessions.view"), ""), &options);
    let mut all = vec![
        (Value::Null, to.t("widgetFlow.allProviders")),
        (json!("claude"), "Claude"),
        (json!("codex"), "Codex"),
        (json!("cursor"), "Cursor"),
        (json!("opencode"), "OpenCode"),
    ];
    if view != "usage" {
        all.push((json!("chatgpt"), "ChatGPT"));
        all.push((json!("hermes"), "Hermes Agent"));
    }
    pick(to, "pin.provider", to.t("widgetFlow.provider"), &all);
    let some = !to.text("pin.provider", "").is_empty();
    if view != "usage" {
        to.toggle("pin.privateActivity", false, to.t("sessions.private"), "");
        note(to, to.t("sessions.info"));
    }
    if view != "activity" {
        if !some {
            to.toggle("pin.rotate", true, to.t("widgetFlow.rotate"), "");
        }
        let hint = to.t("ai.quotaOnlyHint");
        to.toggle("pin.quotaOnly", false, to.t("ai.quotaOnly"), hint);
    }
    note(to, to.t("widget.aiPrivacy"));
    let bridge = to.state.facts.bridge.clone();
    if bridge.agents.iter().any(|(id, _)| id == "claude") {
        let texts = (to.t("claude.realUsage"), to.t("claude.realUsageHint"));
        to.switch(bridge.statusline, act("statusline", ""), texts.0, texts.1);
        if bridge.statusline {
            let says = match bridge.seen {
                None => to.t("claude.notSeen").to_string(),
                Some(at) if bridge.limits => {
                    let when = to.words.ago(to.eyes.now.ms, at * 1000);
                    to.words.with("claude.seenLimits", "time", &when)
                }
                Some(_) => to.t("claude.seenNoLimits").into(),
            };
            note(to, &says);
        }
    }
    if !bridge.agents.is_empty() {
        note(to, to.t("claude.exactStatesHint"));
    }
    for (id, on) in &bridge.agents {
        let name = match id.as_str() {
            "claude" => "Claude Code",
            "codex" => "Codex",
            "gemini" => "Gemini CLI",
            "cursor" => "Cursor",
            other => other,
        };
        let says = to.words.with("agents.exactStates", "agent", name);
        let hint = if id == "codex" {
            to.t("agents.codexTrust")
        } else {
            ""
        };
        to.switch(*on, act("hooks", id), &says, hint);
    }
}

fn clipboard(to: &mut Build) {
    note(to, to.t("widgetFlow.sharedSettings"));
    if to.state.facts.clip_failed {
        to.notice(3, to.t("clip.storageFailed"), None);
    }
    for (path, usual, label, hint) in [
        ("clipboardPersist", false, "clip.memory", "clip.memoryHint"),
        ("clipboardImages", true, "clip.images", "clip.imagesHint"),
        (
            "clipboardSensitiveGuard",
            true,
            "clip.sensitive",
            "clip.sensitiveHint",
        ),
        (
            "clipboardCompact",
            false,
            "clip.compact",
            "clip.compactHint",
        ),
    ] {
        to.toggle(path, usual, to.t(label), to.t(hint));
    }
    let now = to.number("clipboardRetentionDays", 7.0);
    let says = to.words.with("clip.days", "n", &format!("{now:.0}"));
    let texts = (to.t("clip.retention"), to.t("clip.retentionHint"), says);
    to.slider("clipboardRetentionDays", (now, [1.0, 90.0, 1.0]), texts);
    let now = to.number("clipboardHistoryLimit", 60.0);
    let says = to.words.with("clip.items", "n", &format!("{now:.0}"));
    let texts = (to.t("clip.limit"), to.t("clip.limitHint"), says);
    to.slider("clipboardHistoryLimit", (now, [10.0, 200.0, 10.0]), texts);
    let (says, kind) = if to.state.armed == Some("clear-clips") {
        ("clip.clearConfirm", Kind::Danger)
    } else {
        ("clip.clear", Kind::Plain)
    };
    let label = (to.t("clip.clear"), to.t("clip.clearHint"));
    to.button(label, to.t(says), kind, act("clear-clips", ""));
}

/// Where what is downloaded goes, and how it is saved.
pub(super) fn collector(to: &mut Build) {
    let own = to.text("collectorDirectory", "").to_string();
    let usual = to.t("refine.systemDownloads");
    let hint = if own.is_empty() { usual } else { &own };
    let label = (to.t("refine.saveFolder"), hint);
    to.button(
        label,
        to.t("m.addFolder"),
        Kind::Plain,
        act("collector-folder", ""),
    );
    if !own.is_empty() {
        let set = Act::Pref(Pref::Set("collectorDirectory", "".into()));
        let place = to.row(44.0);
        to.push(Cell::new(place, Look::Leads, usual).does(set));
    }
    let now = match to.text("collectorFormat", "video") {
        "audio" => "audio",
        _ => "video",
    };
    let options = [("video", to.t("dl.video")), ("audio", to.t("dl.audio"))];
    to.segments(
        "collectorFormat",
        now,
        (to.t("refine.defaultFormat"), ""),
        &options,
    );
    let all = ["best", "1080", "720"].map(|value| {
        let says = match value {
            "best" => to.t("refine.bestQuality").to_string(),
            value => format!("{value}p"),
        };
        (json!(value), says)
    });
    let choice = Choice {
        path: "collectorQuality",
        all: all.into(),
        now: json!(to.text("collectorQuality", "best")),
    };
    to.choose(choice, to.t("refine.quality"), to.t("refine.qualityHint"));
}

/// The colour a widget has now, for who changes it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn tint(pin: &PinnedApp) -> String {
    let own = pin
        .style
        .as_ref()
        .and_then(|style| parse(style["color"].as_str()?));
    hex(own.unwrap_or_else(|| cards::accent(cards::widget_of(pin))))
}

#[cfg(test)]
mod tests {
    use super::super::tests::drawn;
    use super::super::Prefs;
    use super::*;
    use crate::config::Config;

    fn with(pins: Value) -> Value {
        let mut now = serde_json::to_value(Config::default()).unwrap();
        now["pinned"] = pins;
        now
    }

    #[test]
    fn every_widget_there_is_has_its_page_in_every_language() {
        for lang in ["en", "es", "pt", "fr", "de"] {
            for widget in SHELVES.iter().flat_map(|(_, all)| all.iter()) {
                let pin = json!({ "id": "w", "kind": "widget", "widget": widget, "style": {} });
                let mut now = with(json!([pin]));
                now["pin"] = json!({});
                let prefs = Prefs {
                    page: "widgets",
                    pin: Some("w".into()),
                    ..Default::default()
                };
                for width in [720.0, 1100.0] {
                    let sheet = drawn(&prefs, &now, width, lang);
                    for cell in sheet.cells.iter().filter(|cell| !cell.fixed) {
                        let [x, _, w, _] = cell.at;
                        assert!(x + w <= width + 0.5, "{lang} {widget} {}", cell.name);
                    }
                    let gone = |cell: &&Cell| cell.act == Some(act("widget-remove", "w"));
                    assert_eq!(sheet.cells.iter().filter(gone).count(), 1);
                }
            }
        }
    }

    #[test]
    fn the_library_is_searched_by_other_names_too() {
        let mut prefs = Prefs {
            page: "widgets",
            writing: "widgets",
            ..Default::default()
        };
        let names = |prefs: &Prefs| -> Vec<String> {
            let sheet = drawn(prefs, &with(json!([])), 960.0, "en");
            let looks =
                |cell: &&Cell| matches!(&cell.act, Some(Act::Pref(Pref::Do("widget-look", _))));
            sheet
                .cells
                .iter()
                .filter(looks)
                .map(|cell| cell.name.clone())
                .collect()
        };
        assert_eq!(names(&prefs).len(), 19);
        prefs.written = "chatgpt".into();
        assert_eq!(names(&prefs).len(), 1);
        prefs.written = "zzz".into();
        assert!(names(&prefs).is_empty());
    }

    #[test]
    fn those_in_groups_are_there_with_their_group() {
        let now = with(json!([{ "id": "g", "kind": "group", "name": "Desk",
            "children": [{ "id": "w", "kind": "widget", "widget": "clock" }] }]));
        assert_eq!(pinned(&now)[0].1, "Desk");
    }
}
