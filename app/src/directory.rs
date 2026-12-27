//! Folder discovery and filtering are independent of the flyout and its page size.
use crate::util::plain;
use serde::Serialize;
use std::{fs, path::Path, time::SystemTime};

#[derive(Clone, Debug, Default, Serialize)]
pub struct DirItem {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    /// Seconds since 1970, and bytes. Only for what was read from a folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// When it came to this PC, in seconds since 1970. Only for apps.
    #[serde(skip)]
    pub came: Option<u64>,
}

/// What a folder holds, for its title and to choose how to show it.
#[derive(Default, Serialize, Debug, PartialEq)]
pub struct Summary {
    pub folders: usize,
    pub files: usize,
    /// Photos and videos among the files.
    pub pictures: usize,
}

pub(crate) const PICTURES: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "avif", "heic", "heif", "tif", "tiff", "mp4",
    "mkv", "mov", "avi", "webm", "m4v", "wmv",
];

/// What Windows and programs keep for themselves in a folder, as Explorer
/// leaves it out: `desktop.ini`, `Thumbs.db`, the lock of an open document.
pub(crate) fn is_hidden(name: &str, entry: &fs::DirEntry) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const HIDDEN: u32 = 0x2;
        let hides = |seen: fs::Metadata| seen.file_attributes() & HIDDEN != 0;
        if entry.metadata().is_ok_and(hides) {
            return true;
        }
    }
    #[cfg(not(windows))]
    let _ = entry;
    name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini")
}

pub fn summary(path: &Path) -> Result<Summary, String> {
    let mut found = Summary::default();
    for entry in fs::read_dir(path)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if is_hidden(&name, &entry) {
            continue;
        }
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            found.folders += 1;
            continue;
        }
        found.files += 1;
        let extension = name.rsplit('.').next().unwrap_or("");
        found.pictures += usize::from(PICTURES.contains(&extension));
    }
    Ok(found)
}

/// "File 2" before "File 10", as Explorer sorts them.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut left, mut right) = (a.chars().peekable(), b.chars().peekable());
    let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
        let mut value = 0u128;
        while let Some(digit) = chars.peek().and_then(|c| c.to_digit(10)) {
            value = value.saturating_mul(10).saturating_add(u128::from(digit));
            chars.next();
        }
        value
    };
    loop {
        let order = match (left.peek().copied(), right.peek().copied()) {
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                number(&mut left).cmp(&number(&mut right))
            }
            (Some(x), Some(y)) => {
                left.next();
                right.next();
                x.cmp(&y)
            }
            (x, y) => return x.is_some().cmp(&y.is_some()).then_with(|| a.cmp(b)),
        };
        if order.is_ne() {
            return order;
        }
    }
}

pub fn read(
    path: &Path,
    offset: usize,
    limit: usize,
    query: &str,
    order: &str,
) -> Result<Vec<DirItem>, String> {
    let query: String = query.chars().take(256).collect();
    let terms: Vec<String> = plain(&query).split_whitespace().map(String::from).collect();
    let mut entries = Vec::new();
    for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
        // One that cannot be read does not take the others with it.
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_hidden(&name, &entry) {
            continue;
        }
        let key = plain(&name);
        if !terms.iter().all(|term| key.contains(term)) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let is_dir = kind.is_dir() || (kind.is_symlink() && entry.path().is_dir());
        // Windows hands these over with the name; asking costs nothing more.
        let metadata = entry.metadata().ok();
        let time = metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        entries.push((
            DirItem {
                name,
                path: entry.path().to_string_lossy().into_owned(),
                is_dir,
                modified: time
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .ok()
                    .map(|age| age.as_secs())
                    .filter(|&seconds| seconds > 0),
                size: metadata.filter(|_| !is_dir).map(|metadata| metadata.len()),
                came: None,
            },
            key,
            time,
        ));
    }
    entries.sort_by(|a, b| {
        let folders_first = b.0.is_dir.cmp(&a.0.is_dir);
        match order {
            // By date, a folder is one more thing that arrived.
            "modified" => b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)),
            "name-desc" => folders_first.then_with(|| natural(&b.1, &a.1)),
            _ => folders_first.then_with(|| natural(&a.1, &b.1)),
        }
    });
    Ok(entries
        .into_iter()
        .skip(offset)
        .take(limit.clamp(1, 1_000))
        .map(|entry| entry.0)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_and_order_apply_before_paging_and_missing_folders_are_errors() {
        let root =
            std::env::temp_dir().join(format!("booki-directory-query-{}", std::process::id()));
        fs::create_dir_all(root.join("Z folder")).unwrap();
        for i in 0..100 {
            fs::write(root.join(format!("File {i:03}.txt")), b"").unwrap();
        }
        fs::write(root.join(".hidden"), b"").unwrap();
        let first = read(&root, 0, 25, "", "name").unwrap();
        assert_eq!(first[0].name, "Z folder");
        assert_eq!(first[1].name, "File 000.txt");
        let found = read(&root, 0, 25, "TXT 099", "name").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "File 099.txt");
        let descending = read(&root, 0, 25, "", "name-desc").unwrap();
        assert_eq!(descending[0].name, "Z folder");
        assert_eq!(descending[1].name, "File 099.txt");
        let last = read(&root, 96, 25, "", "name").unwrap();
        assert_eq!(last.len(), 5);
        assert_eq!(last[4].name, "File 099.txt");
        assert!(read(&root.join("missing"), 0, 25, "", "name").is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn accents_change_neither_the_order_nor_what_is_found() {
        let root = std::env::temp_dir().join(format!("booki-accents-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for name in ["zeta.txt", "\u{c1}rea.txt", "M\u{fa}sica.txt", "beta.txt"] {
            fs::write(root.join(name), b"1").unwrap();
        }
        let names = |query: &str| -> Vec<String> {
            let all = read(&root, 0, 9, query, "name").unwrap();
            all.into_iter().map(|one| one.name).collect()
        };
        let order = ["\u{c1}rea.txt", "beta.txt", "M\u{fa}sica.txt", "zeta.txt"];
        assert_eq!(names(""), order);
        assert_eq!(names("musica"), ["M\u{fa}sica.txt"]);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn names_with_numbers_follow_their_value_and_a_folder_says_what_it_holds() {
        let mut names = ["img 10", "img 2", "img", "img 2b", "a"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["a", "img", "img 2", "img 2b", "img 10"]);
        let root = std::env::temp_dir().join(format!("booki-summary-{}", std::process::id()));
        fs::create_dir_all(root.join("sub")).unwrap();
        for name in ["a.JPG", "b.mp4", "c.txt", ".hidden"] {
            fs::write(root.join(name), b"1234").unwrap();
        }
        let found = summary(&root).unwrap();
        assert_eq!((found.folders, found.files, found.pictures), (1, 3, 2));
        let rows = read(&root, 0, 9, "txt", "name").unwrap();
        assert_eq!(rows[0].size, Some(4));
        assert!(rows[0].modified.is_some());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn recent_order_uses_file_modification_times() {
        let root =
            std::env::temp_dir().join(format!("booki-directory-time-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for (name, seconds) in [("Recent A.txt", 100), ("Recent B.txt", 200)] {
            let file = fs::File::create(root.join(name)).unwrap();
            file.set_times(
                fs::FileTimes::new()
                    .set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds)),
            )
            .unwrap();
        }
        let rows = read(&root, 0, 25, "recent", "modified").unwrap();
        assert_eq!(rows[0].name, "Recent B.txt");
        assert_eq!(rows[1].name, "Recent A.txt");
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod directory_tests {
    use std::fs;
    #[test]
    fn paging_sorts_before_slicing_and_reaches_entries_after_eighty() {
        let root = std::env::temp_dir().join(format!("booki-directory-{}", std::process::id()));
        fs::create_dir_all(root.join("Z folder")).unwrap();
        for i in (0..100).rev() {
            fs::write(root.join(format!("File {i:03}.txt")), b"").unwrap();
        }
        fs::write(root.join(".hidden"), b"").unwrap();
        let page = |from| super::read(&root, from, 25, "", "").unwrap();
        let first = page(0);
        assert_eq!(first.len(), 25);
        assert_eq!(first[0].name, "Z folder");
        assert_eq!(first[1].name, "File 000.txt");
        let last = page(96);
        assert_eq!(last.len(), 5);
        assert_eq!(last[0].name, "File 095.txt");
        assert_eq!(last[4].name, "File 099.txt");
        fs::remove_dir_all(root).unwrap();
    }
}
