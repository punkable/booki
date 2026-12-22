//! App icons kept between starts. Asking Windows for one opens the program's
//! file and draws it, for every app on the bar, in the busiest moment there is:
//! sign-in. A kept icon is there at once, and is drawn again behind the scenes
//! now and then in case the app changed it.
use crate::{snapshot, util, win};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const REFRESH_AFTER: Duration = Duration::from_secs(12 * 3600);
const FORGET_AFTER: Duration = Duration::from_secs(60 * 24 * 3600);

fn folder() -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join(env!("BOOKI_DATA"))
            .join("icons"),
    )
}

/// Named by the path and the file's date: an updated program is another icon.
fn name_of(path: &str, modified: Option<SystemTime>) -> String {
    let date = modified
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |age| age.as_secs());
    let digest = Sha256::digest(format!("{}\n{date}", path.to_lowercase()).as_bytes());
    digest[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// How long ago a kept icon was drawn; None when there is none.
fn age(file: &Path) -> Option<Duration> {
    let drawn = std::fs::metadata(file).ok()?.modified().ok()?;
    Some(drawn.elapsed().unwrap_or_default())
}

fn draw(path: &str, file: Option<&Path>) -> Option<Vec<u8>> {
    let png = win::app_icon_png(path)?;
    if let Some(file) = file {
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = snapshot::write_bytes(file, &png);
    }
    Some(png)
}

/// Programs and shortcuts are asked for at every start; the icon of a document
/// seen once in a folder is not worth a file.
fn is_app(path: &str) -> bool {
    let path = path.to_lowercase();
    path.starts_with("shell:")
        || [".exe", ".lnk", ".url", ".appref-ms"]
            .iter()
            .any(|end| path.ends_with(end))
}

/// The app's icon as PNG.
pub(crate) fn icon(path: &str) -> Option<Vec<u8>> {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let file = folder().map(|folder| folder.join(name_of(path, modified)));
    let Some(kept) = file.as_ref().filter(|_| is_app(path)) else {
        return draw(path, None);
    };
    if let (Some(age), Ok(png)) = (age(kept), std::fs::read(kept)) {
        if age > REFRESH_AFTER {
            let (path, kept) = (path.to_string(), kept.clone());
            std::thread::spawn(move || draw(&path, Some(&kept)));
        }
        return Some(png);
    }
    draw(path, Some(kept))
}

/// Icons of apps that left the bar long ago.
pub(crate) fn tidy() {
    let Some(entries) = folder().and_then(|folder| std::fs::read_dir(folder).ok()) else {
        return;
    };
    for entry in entries.flatten() {
        if age(&entry.path()).is_some_and(|age| age > FORGET_AFTER) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The app's icon as a data URI (Windows only).
#[tauri::command]
pub(crate) async fn app_icon(path: String) -> Option<String> {
    util::blocking(move || Some(util::png_data_uri(&icon(&path)?)))
        .await
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_program_keeps_its_name_until_it_is_updated() {
        let at = |secs| Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
        assert_eq!(name_of("C:\\App.exe", at(5)), name_of("c:\\app.EXE", at(5)));
        assert_ne!(name_of("C:\\App.exe", at(5)), name_of("C:\\App.exe", at(6)));
        assert_ne!(name_of("C:\\a.exe", None), name_of("C:\\b.exe", None));
        assert!(name_of("x", None).bytes().all(|b| b.is_ascii_hexdigit()));
    }
}
