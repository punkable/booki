//! A preview of Booki's bar drawn by Rust alone: no page and no browser. Real
//! icons, Windows' own blur, live cards, and icons that grow under the pointer.
//! It is here to compare how it looks and what it weighs with the page it
//! would replace; Booki does not use it.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod bar;
#[cfg(windows)]
mod paint;

fn main() {
    #[cfg(windows)]
    if let Err(error) = bar::run() {
        // A windowed program has nowhere to print: the exit code tells.
        std::process::exit(error.code().0);
    }
}
