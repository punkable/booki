//! The dock's bar drawn by Rust, in a window of Windows' own and without a
//! page. What can be decided without a screen (measures, colours, the wave,
//! what each thing shows) is here and is tested anywhere; `screen.rs` puts it
//! on Windows.
//!
//! What opens beside it is here too: menus, notices, groups and folders, the
//! notch's card and the launcher. Each is a sheet of cells (`sheet.rs`) that a
//! window shows (`panel.rs`) and `parts.rs` paints. Settings are one of them
//! (`prefs/`). Nothing else draws Booki: if Windows cannot go on with it, it
//! begins again (`screen.rs`, `guard.rs`).
#![cfg_attr(not(windows), allow(dead_code))]
#[cfg(windows)]
mod acts;
mod agenda;
#[cfg(windows)]
mod alone;
#[cfg(windows)]
mod aloud;
#[cfg(windows)]
mod arts;
#[cfg(windows)]
mod begin;
#[cfg_attr(not(windows), allow(dead_code))]
mod body;
#[cfg_attr(not(windows), allow(dead_code))]
mod capy;
mod card;
mod cards;
pub(crate) mod chats;
pub(crate) mod chores;
#[cfg_attr(not(windows), allow(dead_code))]
mod clips;
mod comings;
mod corners;
mod day;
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
mod fines;
mod flyout;
#[cfg(windows)]
mod folders;
mod forms;
#[cfg_attr(not(windows), allow(dead_code))]
mod fresh;
mod gallery;
mod gauge;
#[cfg(windows)]
mod gauges;
#[cfg(windows)]
mod goes;
pub(crate) mod guard;
#[cfg(windows)]
mod hands;
#[cfg_attr(not(windows), allow(dead_code))]
mod hears;
#[cfg(windows)]
mod hint;
mod hunt;
mod ics;
mod layout;
#[cfg_attr(not(windows), allow(dead_code))]
mod links;
#[cfg(windows)]
mod liquid;
#[cfg(windows)]
mod magic;
mod mail;
mod meets;
mod menu;
mod menus;
mod minds;
#[cfg_attr(not(windows), allow(dead_code))]
mod motion;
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
#[cfg(debug_assertions)]
mod pretend;
#[cfg_attr(not(windows), allow(dead_code))]
mod studio;
#[cfg(windows)]
pub(crate) use prefs_stage::NEWS;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod prefs_rules;
#[cfg(windows)]
mod prefs_stage;
#[cfg(windows)]
mod prefs_talk;
#[cfg(windows)]
mod prefs_tools;
#[cfg(windows)]
mod puts;
mod reorder;
mod rests;
#[cfg(windows)]
mod screen;
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod scribbles;
#[cfg_attr(not(windows), allow(dead_code))]
mod sense;
#[cfg(windows)]
mod shapes;
mod sheet;
mod shows;
mod skin;
#[cfg_attr(not(windows), allow(dead_code))]
mod sky;
mod sky_art;
#[cfg(windows)]
mod songs;
#[cfg_attr(not(windows), allow(dead_code))]
mod sorting;
#[cfg_attr(not(windows), allow(dead_code))]
mod spell;
mod sums;
pub(crate) mod tiles;
#[cfg_attr(not(windows), allow(dead_code))]
mod turns;
#[cfg(windows)]
mod vivid;
mod walks;
mod warmth;
mod wave;
pub(crate) mod wishes;
pub(crate) mod words;
#[cfg_attr(not(windows), allow(dead_code))]
mod writes;
pub(crate) use words::civil;

use crate::config::PinnedApp;
pub(crate) use card::Agent;
pub(crate) use hears::News;
pub(crate) use hunt::Picks;
pub(crate) use notes::{Button, Note, Tone};
pub(crate) use sheet::{Act, Kind};
pub(crate) use skin::World;
use std::sync::atomic::{AtomicBool, Ordering};
pub(crate) use wishes::{app_named, Later};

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
    Launcher,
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
#[cfg(windows)]
pub(crate) fn notch_window() -> isize {
    NOTCH.load(Ordering::Acquire)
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

/// Ask it of the bar. While it is not there yet, it hears it when it is.
pub(crate) fn call(call: Call) {
    #[cfg(windows)]
    tell(Tell::Call(call));
    #[cfg(not(windows))]
    let _ = call;
}

/// Bring the bar up.
pub(crate) fn begin() {
    #[cfg(windows)]
    screen::start();
    #[cfg(debug_assertions)]
    pretend::listen();
}

#[cfg(windows)]
pub(crate) use prefs::update::{Offer, Step, Update};
/// The update of Booki is another thing now.
#[cfg(windows)]
pub(crate) fn update_is(state: Update) {
    tell(Tell::Known(desk::Known::Fact(prefs_stage::Fact::Update(
        state,
    ))));
}

/// Settings, at one of their places.
pub(crate) fn open_prefs(page: Option<String>) {
    #[cfg(windows)]
    tell(Tell::Prefs(page));
    #[cfg(not(windows))]
    let _ = page;
}

/// "Add to Booki" of Explorer's menu.
#[cfg(windows)]
pub(crate) fn pin_from_menu(path: String, group: Option<String>) {
    drops::pin_paths(vec![path], drops::Goes::Added(group));
}

/// What the notice of the updates that were found offers.
#[cfg(windows)]
pub(crate) fn for_updates(all: &[crate::config::PinnedApp]) -> Vec<Button> {
    gauges::for_updates(all)
}
#[cfg(not(windows))]
pub(crate) fn for_updates(_: &[crate::config::PinnedApp]) -> Vec<Button> {
    Vec::new()
}

/// Something the person should know.
pub(crate) fn say(note: Note) {
    #[cfg(windows)]
    tell(Tell::Note(Box::new(note)));
    #[cfg(not(windows))]
    let _ = note;
}

/// The disk would not take the settings. They are as the person left them, and
/// are tried again.
pub(crate) fn not_saved() {
    #[cfg(windows)]
    desk::fail("status.saveError");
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

/// The settings, the pins, the screens or its place may be others now.
pub(crate) fn look_again() {
    #[cfg(windows)]
    tell(Tell::Settings);
}

/// Something it shows is different.
pub(crate) fn hear(news: News) {
    #[cfg(windows)]
    tell(Tell::Said(news));
    #[cfg(not(windows))]
    let _ = news;
}

/// The display was turned off or on: nobody sees what is painted meanwhile.
#[cfg(windows)]
pub(crate) fn display(on: bool) {
    tell(Tell::Display(on));
}

/// A name nothing has, for something new on the dock.
pub(crate) fn fresh_id() -> String {
    pins::new_id()
}
/// An address of the web, if it is one.
pub(crate) fn web_address(text: &str) -> Option<String> {
    fetches::link(text)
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
