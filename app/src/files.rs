//! File and folder commands: listing, opening, moving, thumbnails and the
//! Recycle Bin.

use super::*;
use std::path::{Path, PathBuf};

/// Windows "Open with…" dialog for a file.
pub(crate) async fn open_with(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        util::blocking(move || win::open_with(&path)).await?
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(())
    }
}

/// Open the containing folder of a pinned item (selecting it on Windows).
pub(crate) async fn open_location(path: String) -> Result<(), String> {
    util::blocking(move || apps::reveal(&path)).await?
}

/// Move files/folders into a destination folder (drop onto a folder pin).
///
/// Off the UI thread: moving a large folder to another disk takes minutes and
/// used to freeze the dock for all of them. The shell's progress and "same
/// name" dialogs run on the thread that asks for the move.
pub(crate) async fn move_paths(paths: Vec<String>, dest: String) -> Result<(), String> {
    let result = util::blocking(move || win::move_paths(&paths, &dest))
        .await
        .and_then(|result| result);
    if let Err(e) = &result {
        log::error!("move_paths failed: {e}");
    }
    result
}

/// Send files/folders to the Recycle Bin (the dock's own UI confirms first).
/// On the blocking pool so a large delete never blocks the UI thread or an
/// async worker.
pub(crate) async fn trash_paths(paths: Vec<String>) -> Result<(), String> {
    let result = util::blocking(move || win::trash_paths(&paths))
        .await
        .and_then(|result| result);
    if let Err(e) = &result {
        log::error!("trash_paths failed: {e}");
    }
    result
}

/// How many items are in the Recycle Bin (for the trash tile's badge).
pub(crate) async fn trash_count() -> u64 {
    util::blocking(win::trash_count)
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
}

// Emptying the Recycle Bin can take a while (many/large files); on the UI
// thread it would freeze the whole dock until it's done.
pub(crate) async fn empty_trash() -> Result<(), String> {
    let result = util::blocking(win::empty_trash)
        .await
        .and_then(|result| result);
    if let Err(e) = &result {
        log::error!("empty_trash failed: {e}");
    }
    result
}

/// It is right in that folder, however both are written.
pub(crate) fn is_in(path: &str, folder: &str) -> bool {
    let plain = |path: &str| {
        let path = path.replace('/', "\\").to_lowercase();
        path.trim_end_matches('\\').to_string()
    };
    let path = plain(path);
    path.rsplit_once('\\')
        .is_some_and(|(parent, _)| parent == plain(folder))
}

/// The files of the clipboard, into this folder: moved if they were cut.
pub(crate) async fn paste_into(dest: String) -> Result<(), String> {
    util::blocking(move || {
        let (mut paths, cut) = win::clipboard_files();
        if !cut {
            return win::copy_paths(&paths, &dest);
        }
        paths.retain(|path| !is_in(path, &dest));
        win::move_paths(&paths, &dest)?;
        win::forget_cut_files();
        Ok(())
    })
    .await?
}

/// Why it was not given that name.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Unnamed {
    /// Windows does not take such a name.
    Wrong,
    Taken,
    Failed,
}

/// What Windows lets a file be called.
fn can_be_called(name: &str) -> bool {
    !name.is_empty()
        && name.encode_utf16().count() <= 240
        && !name.ends_with(['.', ' '])
        && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
}

/// What is written of a name, and what kind of file it is, which stays.
pub(crate) fn split_name(name: &str, folder: bool) -> (&str, &str) {
    match name.rfind('.').filter(|at| *at > 0 && !folder) {
        Some(at) => name.split_at(at),
        None => (name, ""),
    }
}

/// Another name, in the same folder. Never over one that is there.
pub(crate) fn call(path: &Path, written: &str) -> Result<(), Unnamed> {
    let was = path.file_name().and_then(|name| name.to_str());
    let was = was.ok_or(Unnamed::Failed)?;
    let (_, kind) = split_name(was, path.is_dir());
    let name = format!("{}{kind}", written.trim());
    if written.trim().is_empty() || !can_be_called(&name) {
        return Err(Unnamed::Wrong);
    }
    if name == was {
        return Ok(());
    }
    let to = path.with_file_name(&name);
    // Only its capitals change: it is the same one that is there.
    let itself = name.to_lowercase() == was.to_lowercase();
    if !itself && to.symlink_metadata().is_ok() {
        return Err(Unnamed::Taken);
    }
    std::fs::rename(path, &to).map_err(|error| {
        log::warn!("a file was not renamed: {error}");
        Unnamed::Failed
    })
}

/// A new folder in this one, with a name that is free.
pub(crate) fn new_folder(inside: &Path, name: &str) -> std::io::Result<PathBuf> {
    let mut nth = 1;
    loop {
        let path = match nth {
            1 => inside.join(name),
            _ => inside.join(format!("{name} ({nth})")),
        };
        match std::fs::create_dir(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && nth < 500 => {
                nth += 1;
            }
            made => return made.map(|()| path),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_changed_and_nothing_is_written_over() {
        let home = std::env::temp_dir().join(format!("booki-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let file = |name: &str| home.join(name);
        std::fs::write(file("one.txt"), "1").unwrap();
        std::fs::write(file("two.txt"), "2").unwrap();
        assert_eq!(call(&file("one.txt"), "two"), Err(Unnamed::Taken));
        assert_eq!(std::fs::read_to_string(file("two.txt")).unwrap(), "2");
        for wrong in ["", "  ", "a/b", "..\\b", "a:b", "what?"] {
            assert_eq!(
                call(&file("one.txt"), wrong),
                Err(Unnamed::Wrong),
                "{wrong}"
            );
        }
        assert_eq!(call(&file("one.txt"), " three "), Ok(()));
        assert_eq!(std::fs::read_to_string(file("three.txt")).unwrap(), "1");
        assert_eq!(call(&file("gone.txt"), "four"), Err(Unnamed::Failed));
        let first = new_folder(&home, "New").unwrap();
        let second = new_folder(&home, "New").unwrap();
        assert_eq!((first, second), (file("New"), file("New (2)")));
        assert!(new_folder(&file("nowhere"), "New").is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn what_kind_of_file_it_is_stays() {
        assert_eq!(split_name("a.tar.gz", false), ("a.tar", ".gz"));
        assert_eq!(split_name(".env", false), (".env", ""));
        assert_eq!(split_name("v1.2", true), ("v1.2", ""));
        assert!(is_in("C:/Users/me/a.txt", "c:\\users\\Me\\"));
        assert!(!is_in("C:/Users/me/in/a.txt", "C:/Users/me"));
        assert!(is_in("D:/a.txt", "D:/"));
    }
}
