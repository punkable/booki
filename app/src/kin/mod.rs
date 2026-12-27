//! Programs a person already uses that Booki asks and tells things to, with
//! none of their windows open. Each has a door of its own for that, and only
//! that one is used: nothing is read from their files.
pub(crate) mod logi;
// Its panel is on its way.
#[allow(dead_code)]
pub(crate) mod post;

use std::path::PathBuf;

/// A program by its file, where its installer leaves it or on the PATH.
pub(super) fn found(usual: Option<PathBuf>, name: &str) -> Option<PathBuf> {
    if let Some(usual) = usual.filter(|usual| usual.is_file()) {
        return Some(usual);
    }
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(name))
        .find(|file| file.is_file())
}

/// Only in what Booki is tested with: another program in the place of one.
#[cfg(debug_assertions)]
pub(super) fn feigned(what: &str) -> Option<PathBuf> {
    std::env::var_os(what).map(PathBuf::from)
}
#[cfg(not(debug_assertions))]
pub(super) fn feigned(_: &str) -> Option<PathBuf> {
    None
}
