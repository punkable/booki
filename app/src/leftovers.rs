//! Every update leaves its installer in Windows' temporary folder: Booki ends
//! for it to run, so nobody is there to throw it away. The next start does.
use std::path::Path;
use std::time::Duration;

/// One that is newer may still be at work.
const OLD: Duration = Duration::from_secs(3600);

/// "Booki-2.0.1-updater-x1Y2z3", as the updater names them.
fn is_ours(name: &str, app: &str) -> bool {
    let rest = name
        .strip_prefix(app)
        .and_then(|rest| rest.strip_prefix('-'));
    let version = rest.and_then(|rest| rest.split_once("-updater-"));
    version.is_some_and(|(version, end)| {
        let mut parts = version.split('.');
        (0..3).all(|_| {
            parts
                .next()
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        }) && parts.next().is_none()
            && !end.is_empty()
            && end.bytes().all(|c| c.is_ascii_alphanumeric())
    })
}

/// How many were thrown away.
fn sweep(folder: &Path, app: &str, old: Duration) -> usize {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let gone = entries.filter(|entry| {
        let ours = entry
            .file_name()
            .to_str()
            .is_some_and(|name| is_ours(name, app));
        // A link is not followed: only a folder of our own is emptied.
        let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        ours && folder
            && entry
                .metadata()
                .and_then(|about| about.modified())
                .is_ok_and(|then| then.elapsed().is_ok_and(|age| age >= old))
            && {
                let folder = entry.path();
                let Some(prefix) = entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.split_once("-updater-"))
                    .map(|p| p.0.to_string())
                else {
                    return false;
                };
                let installer = folder.join(format!("{prefix}-installer.exe"));
                installer.symlink_metadata().is_ok_and(|m| m.is_file())
                    && std::fs::remove_file(installer).is_ok()
                    && std::fs::remove_dir(folder).is_ok()
            }
    });
    gone.count()
}

pub(crate) fn tidy(app: &str) {
    let gone = sweep(&std::env::temp_dir(), app, OLD);
    if gone > 0 {
        log::info!("{gone} installers of earlier updates were thrown away");
    }
}

/// Until 2.0 some of Booki were web pages, and the browser that showed them
/// kept tens of megabytes here. Nothing uses it now.
pub(crate) fn no_browser() {
    let Some(folder) = dirs::data_local_dir() else {
        return;
    };
    let folder = folder.join(crate::host::ID).join("EBWebView");
    // Right after an update that browser may still be going.
    for wait in [0, 5, 20, 120] {
        std::thread::sleep(Duration::from_secs(wait));
        if !folder.is_dir() {
            return;
        }
        if std::fs::remove_dir_all(&folder).is_ok() {
            log::info!("What the browser of earlier versions kept was thrown away");
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_installers_of_our_updates_go() {
        assert!(is_ours("Booki-2.0.1-updater-x1Y2z3", "Booki"));
        for other in [
            "Booki",
            "Booki-notes",
            "Booki-2-notes-updater-photos",
            "Booki-photos-updater-1",
            "Booki Dev-2.0.1-updater-a",
            "Other-2.0.1-updater-a",
            "Booki-2.0.1-updater-",
        ] {
            assert!(!is_ours(other, "Booki"), "{other}");
        }
    }

    #[test]
    fn a_new_one_stays_and_an_old_one_goes_whole() {
        let root = std::env::temp_dir().join(format!("booki-leftovers-{}", std::process::id()));
        let update = root.join("Booki-1.5.0-updater-abc");
        std::fs::create_dir_all(&update).unwrap();
        std::fs::create_dir_all(root.join("Mine")).unwrap();
        std::fs::write(update.join("Booki-1.5.0-installer.exe"), "x").unwrap();
        assert_eq!(sweep(&root, "Booki", OLD), 0);
        assert!(update.exists());
        assert_eq!(sweep(&root, "Booki", Duration::ZERO), 1);
        assert!(!update.exists() && root.join("Mine").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
