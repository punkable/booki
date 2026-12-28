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
    let asked = std::time::Instant::now();
    util::blocking(move || {
        let begun = asked.elapsed().as_millis();
        let all = win::clipboard_files();
        let read = asked.elapsed().as_millis();
        let (mut paths, cut) = all.ok_or("another program keeps the clipboard")?;
        if cut {
            paths.retain(|path| !is_in(path, &dest));
            win::move_paths(&paths, &dest)?;
            win::forget_cut_files();
        } else {
            win::copy_paths(&paths, &dest)?;
        }
        // What is slow is told: large files, or another in its way.
        let (many, all) = (paths.len(), asked.elapsed().as_millis());
        log::info!("files: {many} pasted in {all} ms, begun at {begun} and read at {read}");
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
pub(crate) fn can_be_called(name: &str) -> bool {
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

/// A name that is free in that folder, as near to this one as can be.
pub(crate) fn free_name(folder: &Path, name: &str, is_folder: bool) -> String {
    let (stem, kind) = split_name(name, is_folder);
    let taken = |name: &String| folder.join(name).symlink_metadata().is_ok();
    let near = (2..500).map(|nth| format!("{stem} ({nth}){kind}"));
    std::iter::once(name.to_string())
        .chain(near)
        .find(|name| !taken(name))
        .unwrap_or_else(|| name.to_string())
}

/// What was written, or that with a number when there is one already.
pub(crate) fn call_near(path: &Path, written: &str) -> Result<(), Unnamed> {
    let was = path.file_name().and_then(|name| name.to_str());
    let folder = path.parent().ok_or(Unnamed::Failed)?;
    let is_folder = path.is_dir();
    let (_, kind) = split_name(was.ok_or(Unnamed::Failed)?, is_folder);
    let name = free_name(folder, &format!("{}{kind}", written.trim()), is_folder);
    let stem = name.strip_suffix(kind).unwrap_or(&name);
    call(path, stem)
}

/// Where each of them will be in that folder. None: there is one with its name
/// there already, and what becomes of it is not known.
pub(crate) fn will_be(paths: &[String], folder: &str) -> Option<Vec<[String; 2]>> {
    let one = |path: &String| {
        let name = path
            .rsplit(['\\', '/'])
            .next()
            .filter(|name| !name.is_empty())?;
        let to = Path::new(folder).join(name);
        let free = to.symlink_metadata().is_err() && !is_in(path, folder);
        free.then(|| [to.to_string_lossy().into_owned(), path.clone()])
    };
    paths.iter().map(one).collect()
}

/// They go back to where they were; nothing that is there now is written over.
pub(crate) fn put_back(all: &[[String; 2]]) -> Result<(), String> {
    for [is, was] in all {
        let was = Path::new(was);
        if was.symlink_metadata().is_ok() {
            return Err("there is one there already".into());
        }
        let folder = was.parent().ok_or("it has no folder")?;
        win::move_paths(std::slice::from_ref(is), &folder.to_string_lossy())?;
    }
    Ok(())
}

/// What the bin says of one of its files: when it was thrown away, and where
/// it was.
fn binned(about: &[u8]) -> Option<(u64, String)> {
    let number = |at: usize| Some(u64::from_le_bytes(about.get(at..at + 8)?.try_into().ok()?));
    let when = number(16)?;
    // The first kind has a room of 260 letters; the second says how many.
    let from = match number(0)? {
        1 => 24,
        2 => 28,
        _ => return None,
    };
    let (letters, _) = about.get(from..)?.as_chunks::<2>();
    let letters = letters.iter().map(|two| u16::from_le_bytes(*two));
    let path: Vec<u16> = letters.take_while(|letter| *letter != 0).collect();
    Some((when, String::from_utf16_lossy(&path)))
}

/// Out of this bin, the last one that was thrown away from that place.
fn unbin_from(bin: &Path, path: &str) -> Result<(), String> {
    // Windows writes some folders in two ways ("RUNNER~1"): the one that is
    // there says which it is.
    let plain = |path: &str| {
        let path = Path::new(path);
        let folder = path.parent().and_then(|folder| folder.canonicalize().ok());
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase());
        folder.zip(name)
    };
    let wanted = plain(path).ok_or("its folder is not there")?;
    let mut last: Option<(u64, PathBuf)> = None;
    // One for each person of the PC; those of the others are not read.
    for own in std::fs::read_dir(bin).map_err(|e| e.to_string())?.flatten() {
        let Ok(all) = std::fs::read_dir(own.path()) else {
            continue;
        };
        for one in all.flatten() {
            if !one.file_name().to_string_lossy().starts_with("$I") {
                continue;
            }
            let about = std::fs::read(one.path()).ok();
            let Some((when, was)) = about.and_then(|about| binned(&about)) else {
                continue;
            };
            if plain(&was).as_ref() == Some(&wanted)
                && last.as_ref().is_none_or(|(last, _)| when > *last)
            {
                last = Some((when, one.path()));
            }
        }
    }
    let (_, about) = last.ok_or("it is not in the bin")?;
    let name = about.file_name().unwrap_or_default().to_string_lossy();
    let kept = about.with_file_name(name.replacen("$I", "$R", 1));
    if Path::new(path).symlink_metadata().is_ok() {
        return Err("there is one there already".into());
    }
    std::fs::rename(&kept, path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&about);
    Ok(())
}

/// Back from the bin to where they were.
pub(crate) fn unbin(paths: &[String]) -> Result<(), String> {
    for path in paths {
        let drive = path.get(..2).filter(|drive| drive.ends_with(':'));
        let drive = drive.ok_or("it is not on a disk of this PC")?;
        unbin_from(Path::new(&format!("{drive}\\$Recycle.Bin")), path)?;
    }
    Ok(())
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
    fn what_was_thrown_away_comes_back() {
        let home = std::env::temp_dir().join(format!("booki-unbin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let own = home.join("bin/S-1-5");
        std::fs::create_dir_all(&own).unwrap();
        let was = home.join("list.txt").to_string_lossy().into_owned();
        let about = |kind: u64, when: u64| {
            let mut all = Vec::new();
            for number in [kind, 3, when] {
                all.extend(number.to_le_bytes());
            }
            let letters: Vec<u16> = was.encode_utf16().chain([0]).collect();
            if kind == 2 {
                all.extend((letters.len() as u32).to_le_bytes());
            }
            all.extend(letters.iter().flat_map(|letter| letter.to_le_bytes()));
            all
        };
        for (name, kind, when) in [("AAA", 1, 5), ("BBB", 2, 9)] {
            std::fs::write(own.join(format!("$I{name}.txt")), about(kind, when)).unwrap();
            std::fs::write(own.join(format!("$R{name}.txt")), name).unwrap();
        }
        let bin = home.join("bin");
        assert_eq!(unbin_from(&bin, &was), Ok(()));
        assert_eq!(
            std::fs::read_to_string(&was).unwrap(),
            "BBB",
            "the last one"
        );
        assert!(unbin_from(&bin, &was).is_err(), "nothing is written over");
        assert!(own.join("$RAAA.txt").exists());
        std::fs::remove_file(&was).unwrap();
        assert_eq!(unbin_from(&bin, &was), Ok(()));
        assert_eq!(std::fs::read_to_string(&was).unwrap(), "AAA");
        assert!(unbin_from(&bin, "C:/other.txt").is_err());
        assert!(binned(&[1, 2, 3]).is_none());
        // One that is taken gets the next name, and what is told is true.
        std::fs::write(home.join("one.txt"), "1").unwrap();
        assert_eq!(call_near(&home.join("one.txt"), "list"), Ok(()));
        assert!(home.join("list (2).txt").exists());
        let folder = home.to_string_lossy().into_owned();
        assert!(will_be(&["Z:/list.txt".into()], &folder).is_none());
        let free = will_be(&["Z:/new.txt".into()], &folder).unwrap();
        assert_eq!(free[0][1], "Z:/new.txt");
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
