//! The dock's bar drawn by Rust, in a window of Windows' own and without a
//! page. What can be decided without a screen (measures, colours, the wave,
//! what each thing shows, when the bar is out) is here and is tested anywhere;
//! `screen.rs` puts it on Windows.
mod cards;
#[cfg(windows)]
mod draw;
mod layout;
#[cfg(windows)]
mod paint;
mod skin;
mod tiles;
mod wave;
mod words;
