//! The dock's bar drawn by Rust, in a window of Windows' own and without a
//! page. What can be decided without a screen (measures, colours, the wave,
//! what each thing shows) is here and is tested anywhere; `screen.rs` puts it
//! on Windows.
//!
//! It is a setting (`dockEngine`) while it learns everything the page's bar
//! does. The page is still there: it takes the pointer and opens the panels,
//! over a bar of its own that nobody sees.
#![cfg_attr(not(windows), allow(dead_code))]
#[cfg(windows)]
mod begin;
mod cards;
#[cfg(windows)]
mod draw;
#[cfg(windows)]
mod hears;
mod layout;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod pictures;
#[cfg(windows)]
mod screen;
mod skin;
mod tiles;
mod wave;
mod words;

use serde::Deserialize;
use std::collections::HashMap;
use tauri::AppHandle;

/// What the page says of the bar while it still works for it.
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct FromPage {
    /// It draws the bar itself for a moment: something is being dragged.
    pub yields: bool,
    /// The dock is going into its edge.
    pub tucked: bool,
    /// How far a bar that does not fit is scrolled.
    pub scroll: f32,
    /// The pin that was just opened, until its window shows.
    pub launching: Option<String>,
    /// Cards whose work is the page's.
    pub told: HashMap<String, cards::Told>,
}

/// Whether the person wants the bar drawn by Rust.
pub(crate) fn wanted() -> bool {
    crate::config::snapshot().dock_engine == "rust"
}

/// Bring the bar up, or take it away, as the settings say. True while it is
/// Rust's: the page then draws none.
pub(crate) fn follow_settings(app: &AppHandle) -> bool {
    #[cfg(windows)]
    {
        if wanted() {
            let here = screen::start(app);
            // It begins as the dock's window is.
            crate::resting::changed();
            return here;
        }
        screen::tell(screen::Tell::Quit);
    }
    let _ = app;
    false
}

/// The dock's window was shown or hidden.
pub(crate) fn shown(out: bool) {
    #[cfg(windows)]
    screen::tell(screen::Tell::Out(out));
    let _ = out;
}

/// The pointer came to the bar, or left it.
pub(crate) fn pointer(near: bool) {
    #[cfg(windows)]
    screen::tell(screen::Tell::Pointer(near));
    let _ = near;
}

/// Keep the bar just under the page's window, which takes its clicks.
#[cfg(windows)]
pub(crate) use screen::{keep_under, set_capture};

/// The dock's page asks who draws the bar.
#[tauri::command]
pub(crate) async fn bar_engine(app: AppHandle) -> bool {
    crate::util::blocking(move || follow_settings(&app))
        .await
        .unwrap_or(false)
}

/// What the page says of the bar.
#[tauri::command]
pub(crate) fn bar_page(state: FromPage) {
    #[cfg(windows)]
    screen::tell(screen::Tell::Page(state));
    #[cfg(not(windows))]
    let _ = state;
}
