//! Retire only the two managed x64 releases replaced by Pulse. No recursive
//! removal or paths from user preferences. A locked executable is retried on
//! the next start. Independent installs and caches belong to the user.
use super::{checked, fs, id, load, Path};

// SHA-256 from the signed Windows x64 manifests for v0.1.0 and v0.1.1.
const LEGACY: [[&str; 2]; 2] = [
    [
        "968b9839d7dfd65827268ec324d54cdf02735df9a5fcd824fd361b3dbdd159a3",
        "34cf96e64d31cd69fccfb7503c741e256793f71b6416d0252f8062bfeb3bcbd0",
    ],
    [
        "330c97a61cd5d3ee43e0bee81666f3aa4fe7ef15c0e536e7c9d9f0cb4137a1db",
        "afb8310f7737919824134353ec4445005d45bc42665430d3fd68ef979ea03ca3",
    ],
];

fn regular(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Never traverse a junction, mount point or other reparse point.
        if metadata.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !metadata.is_symlink()
}

fn directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && regular(&m))
}

fn retire_copy(dir: &Path, editor: bool, sha: &str) -> bool {
    let folder = dir.join(sha);
    match fs::symlink_metadata(&folder) {
        Ok(m) if m.is_dir() && regular(&m) => {}
        Err(e) => return e.kind() == std::io::ErrorKind::NotFound,
        _ => return false,
    }
    let file = folder.join(format!("booki-{}-windows-x64.exe", id(editor)));
    match fs::symlink_metadata(&file) {
        Ok(m) if m.is_file() && regular(&m) && checked(&file, sha).is_some() => {
            if fs::remove_file(&file).is_err() {
                return false;
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        _ => return false,
    }
    let _ = fs::remove_dir(folder); // Only if empty.
    true
}

fn retire_one(base: &Path, editor: bool) {
    let plugins = base.join("plugins");
    let dir = plugins.join(id(editor));
    if !directory(base) || !directory(&plugins) || !directory(&dir) {
        return;
    }
    let hashes = LEGACY[editor as usize];
    let mut done = true;
    for sha in hashes {
        done &= retire_copy(&dir, editor, sha);
    }
    let index = dir.join("installed.json");
    if done && fs::symlink_metadata(&index).is_ok_and(|m| m.is_file() && regular(&m)) {
        let Ok(slots) = load(&dir) else { return };
        if slots.current.is_none()
            || !slots.current.iter().chain(&slots.previous).all(|signed| {
                signed
                    .read(editor)
                    .is_ok_and(|(m, _)| hashes.contains(&m.sha256.as_str()))
            })
        {
            return;
        }
        let _ = fs::remove_file(index);
    }
    let _ = fs::remove_dir(dir);
}

pub(crate) fn start() {
    if !crate::pulse::AVAILABLE || cfg!(any(test, debug_assertions, booki_dev, booki_alpha)) {
        return;
    }
    let Some(base) = dirs::data_local_dir().map(|p| p.join(env!("BOOKI_DATA"))) else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("retire-media".into())
        .spawn(move || {
            for editor in [false, true] {
                retire_one(&base, editor);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn retirement_requires_exact_contents_and_keeps_siblings() {
        let root = std::env::temp_dir().join(format!("booki-retire-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let sha = format!("{:x}", Sha256::digest(b"old binary"));
        let folder = root.join(&sha);
        fs::create_dir(&folder).unwrap();
        let file = folder.join("booki-pulso-windows-x64.exe");
        let project = folder.join("project");
        fs::write(&file, b"unrelated").unwrap();
        fs::write(&project, b"keep").unwrap();
        assert!(!retire_copy(&root, false, &sha));
        assert_eq!(fs::read(&file).unwrap(), b"unrelated");
        fs::write(&file, b"old binary").unwrap();
        assert!(retire_copy(&root, false, &sha));
        assert!(retire_copy(&root, false, &sha));
        assert!(!file.exists());
        assert_eq!(fs::read(&project).unwrap(), b"keep");
        fs::remove_file(&project).unwrap();
        fs::remove_dir(&folder).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&root, &folder).unwrap();
            assert!(!retire_copy(&root, false, &sha));
            fs::remove_file(folder).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }

    #[test]
    #[ignore = "requires the original x64 release files under BOOKI_TEST_LEGACY"]
    fn retire_signed_current_and_previous_preserving_pulse() {
        use super::super::{save, Signed, Slots};
        let source = std::path::PathBuf::from(std::env::var_os("BOOKI_TEST_LEGACY").unwrap());
        let root = std::env::temp_dir().join(format!("booki-legacy-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let pulse = root.join("plugins/pulse");
        fs::create_dir_all(&pulse).unwrap();
        fs::write(pulse.join("keep"), b"pulse").unwrap();
        for editor in [false, true] {
            let dir = root.join("plugins").join(id(editor));
            let stage = |version: &str| {
                let name = format!("{}-{version}", id(editor));
                let signed = Signed {
                    body: fs::read_to_string(source.join(format!("{name}.json"))).unwrap(),
                    signature: fs::read_to_string(source.join(format!("{name}.json.sig"))).unwrap(),
                };
                let (manifest, _) = signed.read(editor).unwrap();
                let file = manifest.path(&dir);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::copy(source.join(format!("{name}.exe")), &file).unwrap();
                Some(signed)
            };
            let slots = Slots {
                current: stage("0.1.1"),
                previous: stage("0.1.0"),
            };
            save(&dir, &slots).unwrap();
            retire_one(&root, editor);
            assert!(!dir.exists());
            retire_one(&root, editor);
        }
        assert_eq!(fs::read(pulse.join("keep")).unwrap(), b"pulse");
        fs::remove_file(pulse.join("keep")).unwrap();
        fs::remove_dir(pulse).unwrap();
        fs::remove_dir(root.join("plugins")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
