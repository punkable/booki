//! The dock's bar drawn by Rust, in a window of Windows' own and without a
//! page. What can be decided without a screen (measures, colours, the wave,
//! what each thing shows) is here and is tested anywhere; `screen.rs` puts it
//! on Windows.
//!
//! What opens beside it is here too: menus, notices, groups and folders, the
//! notch's card and the launcher. Each is a sheet of cells (`sheet.rs`) that a
//! window shows (`panel.rs`) and `parts.rs` paints. The dock's page is asked
//! only for the panels of the widgets, to add things, to edit the bar and to
//! take it to another edge. A setting (`dockEngine`) goes back to the pages,
//! and so does Booki by itself when this Windows cannot draw it.
#![cfg_attr(not(windows), allow(dead_code))]
#[cfg(windows)]
mod acts;
#[cfg(windows)]
mod alone;
#[cfg(windows)]
mod aloud;
#[cfg(windows)]
mod begin;
mod card;
mod cards;
mod chores;
#[cfg_attr(not(windows), allow(dead_code))]
mod clips;
mod comings;
#[cfg(windows)]
mod desk;
#[cfg(windows)]
mod drags;
#[cfg(windows)]
mod draw;
#[cfg(windows)]
mod dropper;
#[cfg(windows)]
mod drops;
mod fetches;
mod field;
#[cfg(windows)]
mod finds;
mod flyout;
#[cfg(windows)]
mod folders;
#[cfg_attr(not(windows), allow(dead_code))]
mod fresh;
mod gauge;
#[cfg(windows)]
mod gauges;
#[cfg(windows)]
mod goes;
pub(crate) mod guard;
#[cfg(windows)]
mod hands;
#[cfg(windows)]
mod hears;
#[cfg(windows)]
mod hint;
mod hunt;
mod layout;
#[cfg_attr(not(windows), allow(dead_code))]
mod links;
mod menu;
mod minds;
#[cfg(windows)]
mod moving;
#[cfg(windows)]
mod notch;
mod notes;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
mod parts;
#[cfg(windows)]
mod peek;
#[cfg(windows)]
mod pictures;
mod pill;
mod pins;
#[cfg_attr(not(windows), allow(dead_code))]
mod prefs;
#[cfg(windows)]
pub(crate) use prefs_stage::NEWS;
#[cfg(windows)]
mod prefs_stage;
#[cfg(windows)]
mod prefs_talk;
#[cfg(windows)]
mod prefs_tools;
mod reorder;
#[cfg(windows)]
mod screen;
#[cfg_attr(not(windows), allow(dead_code))]
mod scribbles;
mod sheet;
mod skin;
#[cfg_attr(not(windows), allow(dead_code))]
mod sky;
mod sums;
mod tiles;
#[cfg(windows)]
mod vivid;
mod wave;
mod words;

use crate::config::PinnedApp;
pub(crate) use notes::{Button, Note};
use serde::Deserialize;
pub(crate) use sheet::{Act, Kind};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::AppHandle;

/// What the page says of the bar while it still works for it.
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct FromPage {
    /// It draws the bar itself for a moment: the bar goes to another edge, or
    /// is being edited.
    pub yields: bool,
    /// A panel or a menu of it is on the screen.
    pub open: bool,
    /// So is a notice, which keeps nobody.
    pub notice: bool,
    /// It has work of its own that must end: a download.
    pub works: bool,
    /// The gap files would go in.
    #[serde(skip)]
    pub drop_gap: Option<usize>,
}

/// What the rest of Booki asks of the bar.
#[derive(Debug)]
pub(crate) enum Call {
    /// Come out and stay until it is used.
    Summon {
        keyboard: bool,
    },
    /// The pointer is at the notch, or pushes against the edge.
    Beckon {
        pushed: bool,
    },
    Toggle,
    Tuck,
    /// What it was wanted for is done.
    Done,
    /// Have the page open something.
    Open(&'static str, serde_json::Value),
    /// The pin of a shortcut, and the one at a place of the bar.
    Pin(String),
    Nth(usize),
    /// Show the notch for a moment, as its look is being chosen.
    NotchPreview,
}

/// The window of the notch that Rust draws, while it is on the screen.
#[cfg(windows)]
static NOTCH: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
#[cfg(windows)]
fn set_notch(window: isize) {
    NOTCH.store(window, Ordering::Release);
}
/// The notch there is now, whoever draws it.
#[cfg(windows)]
pub(crate) fn notch_window() -> isize {
    match NOTCH.load(Ordering::Acquire) {
        0 => crate::page::window("notch"),
        own => own,
    }
}

/// What is dragged was taken from Booki itself.
#[cfg(windows)]
pub(crate) fn own_drag() -> bool {
    folders::OWN_DRAG.load(Ordering::Acquire)
}

/// Files are over the notch that Rust draws.
#[cfg(windows)]
pub(crate) fn files_over_notch(window: isize, over: bool) {
    hands::files_over(window, over);
}

/// One of the texts the bar says.
pub(crate) fn word(language: &str, key: &str) -> &'static str {
    words::words(language).get(key)
}

/// Whether the bar is out.
static OUT: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
pub(crate) use screen::{here, raise, set_capture, window};
#[cfg(windows)]
use screen::{tell, Tell};

/// Whether the bar is drawn by Rust now.
#[cfg(not(windows))]
pub(crate) fn here() -> bool {
    false
}

pub(crate) fn out() -> bool {
    OUT.load(Ordering::Acquire)
}

/// Ask it of the bar. False when the page draws it: the page does it then.
pub(crate) fn call(call: Call) -> bool {
    #[cfg(windows)]
    if here() {
        tell(Tell::Call(call));
        return true;
    }
    let _ = call;
    false
}

/// Bring the bar up, or take it away, as the settings say. True while it is
/// Rust's: the page then draws none.
pub(crate) fn follow_settings(app: &AppHandle) -> bool {
    #[cfg(windows)]
    {
        if crate::config::snapshot().dock_engine != "page" {
            return screen::start(app);
        }
        tell(Tell::Quit);
    }
    let _ = app;
    false
}

/// What the launcher learnt is forgotten.
pub(crate) fn forget_picks() {
    #[cfg(windows)]
    finds::forget();
}

#[cfg(windows)]
pub(crate) use prefs::Update;

/// Settings, drawn by Rust. False when the bar is not.
#[cfg(windows)]
pub(crate) fn open_prefs(page: Option<String>) -> bool {
    let here = screen::here();
    if here {
        screen::tell(screen::Tell::Prefs(page));
    }
    here
}

/// "Add to Booki" of Explorer's menu.
#[cfg(windows)]
pub(crate) fn pin_from_menu(app: &tauri::AppHandle, path: String, group: Option<String>) {
    drops::pin_paths(app, vec![path], drops::Goes::Added(group));
}

/// Something the person should know. False when the page has to say it.
pub(crate) fn say(note: Note) -> bool {
    #[cfg(windows)]
    if here() {
        tell(Tell::Note(Box::new(note)));
        return true;
    }
    let _ = note;
    false
}

/// What a page wants said beside the bar. Its buttons come back to it by
/// their place, never with a path or anything to run.
#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[derive(Default)]
pub(crate) struct Told {
    title: String,
    detail: String,
    glyph: String,
    kind: String,
    critical: bool,
    error: bool,
    id: String,
    actions: Vec<String>,
}

/// False when Rust does not draw the bar: the page shows it then.
#[tauri::command]
pub(crate) fn bar_notice(told: Told) -> bool {
    let short = |text: String, most: usize| text.chars().take(most).collect::<String>();
    let glyph = match told.glyph.as_str() {
        _ if told.error => "alert",
        "download" => "download",
        "plugins" => "plugins",
        "refresh" => "refresh",
        "send" => "send",
        _ => "bell",
    };
    let id = short(told.id, 128);
    let buttons = told
        .actions
        .into_iter()
        .take(3)
        .enumerate()
        .filter(|_| !id.is_empty())
        .map(|(at, label)| Button::new("", short(label, 80), Act::Told(id.clone(), at)))
        .collect();
    let mut note = Note::news(glyph, short(told.title, 200), buttons)
        .says(short(told.detail, 400))
        .of(match told.kind.as_str() {
            "downloads" => "downloads",
            "devices" => "devices",
            "updates" => "updates",
            "ai" => "ai",
            _ => "",
        });
    (note.error, note.urgent) = (told.error, told.critical || told.error);
    say(note)
}

/// Files, or a link, were let go on the bar.
#[cfg(windows)]
pub(crate) fn dropped(paths: Vec<String>, link: Option<String>) {
    tell(Tell::Dropped(paths, link));
}

/// These files are being dragged over the bar (none of them: a link), or no
/// longer.
#[cfg(windows)]
pub(crate) fn files_over(over: Option<Vec<String>>) {
    tell(Tell::Files(over));
}

/// A page can hear now.
pub(crate) fn page_came(label: &str) {
    #[cfg(windows)]
    tell(Tell::PageCame(label == "dock"));
    let _ = label;
}

/// Its place may be another one now.
#[cfg(windows)]
pub(crate) fn place_again() {
    tell(Tell::Settings);
}

/// Put the pins in this order. Those that are not on the bar now keep their
/// place.
fn rearrange(pinned: &mut [PinnedApp], order: &[String]) {
    let mut next: Vec<PinnedApp> = order
        .iter()
        .filter_map(|id| pinned.iter().find(|pin| pin.id == *id).cloned())
        .collect();
    next.reverse();
    for pin in pinned.iter_mut() {
        if order.contains(&pin.id) {
            if let Some(other) = next.pop() {
                *pin = other;
            }
        }
    }
}

/// The dock's page asks who draws the bar.
#[tauri::command]
pub(crate) async fn bar_engine(app: AppHandle) -> serde_json::Value {
    /// The first page of all does what is done once: tips, news, updates.
    static FIRST: AtomicBool = AtomicBool::new(true);
    let native = crate::util::blocking(move || follow_settings(&app))
        .await
        .unwrap_or(false);
    let first = FIRST.swap(false, Ordering::AcqRel) || !native;
    serde_json::json!({ "native": native, "out": !native || out(), "first": first })
}

/// What the page says of the bar.
#[tauri::command]
pub(crate) fn bar_page(state: FromPage) {
    #[cfg(windows)]
    tell(Tell::Page(state));
    #[cfg(not(windows))]
    let _ = state;
}

/// The page asks the bar to come out, to go, or says that it is done with it.
#[tauri::command]
pub(crate) fn bar_ask(what: String) {
    call(match what.as_str() {
        "out" => Call::Summon { keyboard: false },
        "tuck" => Call::Tuck,
        _ => Call::Done,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_on_the_bar_keeps_its_place_when_the_rest_is_moved() {
        let pin = |id: &str| PinnedApp {
            id: id.into(),
            ..Default::default()
        };
        let mut pinned = ["a", "hidden", "b", "c"].map(pin);
        rearrange(&mut pinned, &["c", "a", "b"].map(String::from));
        let ids: Vec<_> = pinned.iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids, ["c", "hidden", "a", "b"]);
        rearrange(&mut pinned, &["gone", "b", "a", "c"].map(String::from));
        let ids: Vec<_> = pinned.iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids, ["b", "hidden", "a", "c"]);
    }
}
