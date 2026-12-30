//! Optional Pulse worker. No URLs, filenames or arguments come from the project.
//! Legacy Pulso and Estudio releases use their own signed manifest protocol.
use super::{checked_limit, get, Digest, Path, PathBuf, Read, Sha256, PULSE_LIMIT};
use std::{
    fs,
    io::Cursor,
    sync::atomic::{AtomicBool, Ordering},
};

const URL: &str = "https://github.com/punkable/booki-pulso/releases/download/pulse-voice-preview-1/Pulse-Voz-Windows-x64.zip";
const ARCHIVE_LEN: u64 = 21_366_016;
const ARCHIVE_SHA: &str = "d4d90627c6b4b659c71d9455d1855df8906d74d3e5819f1ab8b1d809e2c4188f";
const EXE_SHA: &str = "bdfb4c343e6fe85b6efe395961e995753a0d2435cb8b7de487f3d8577972542b";
const EXE_LEN: u64 = 48_663_040;
const EXE: &str = "booki-pulse.exe";
pub(crate) static READY: AtomicBool = AtomicBool::new(false);
pub(crate) static BUSY: AtomicBool = AtomicBool::new(false);
pub(crate) static FAILED: AtomicBool = AtomicBool::new(false);

fn destination() -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join(env!("BOOKI_DATA"))
            .join("plugins/pulse/voice")
            .join(EXE_SHA)
            .join(EXE),
    )
}

fn verified(path: &Path) -> Option<PathBuf> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() != EXE_LEN {
        return None;
    }
    checked_limit(path, EXE_SHA, PULSE_LIMIT)
}

// The UI only reads a hint. Every launch verifies the selected worker again.
pub(crate) fn discover() {
    // Opening the device list repeatedly must not hash the whole model each time.
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| {
        if !BUSY.load(Ordering::Acquire) {
            inspect();
        }
    });
}

fn inspect() -> Option<PathBuf> {
    let result = destination().and_then(|path| verified(&path));
    READY.store(result.is_some(), Ordering::Release);
    result
}

#[cfg(windows)]
pub(crate) fn worker(profile: &str) -> Option<PathBuf> {
    match profile {
        "balanced" | "strong" => inspect(),
        "light" => super::pulse_worker(),
        _ => None,
    }
}

fn local(path: &Path) -> Option<Vec<u8>> {
    let input = fs::File::open(path).ok()?;
    if input.metadata().ok()?.len() != ARCHIVE_LEN {
        return None;
    }
    let mut bytes = Vec::with_capacity(ARCHIVE_LEN as usize);
    input.take(ARCHIVE_LEN + 1).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn install(bytes: &[u8], path: &Path) -> Option<()> {
    if bytes.len() as u64 != ARCHIVE_LEN || format!("{:x}", Sha256::digest(bytes)) != ARCHIVE_SHA {
        return None;
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    // Ignore archive paths and permissions. Use only the fixed executable.
    let entry = archive.by_name(EXE).ok()?;
    if !entry.is_file() || entry.size() != EXE_LEN || entry.size() > PULSE_LIMIT {
        return None;
    }
    let dir = path.parent()?;
    fs::create_dir_all(dir).ok()?;
    let tmp = dir.join(format!("voice-{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp).ok()?;
    let staged = std::io::copy(&mut entry.take(EXE_LEN + 1), &mut file).ok() == Some(EXE_LEN)
        && file.sync_all().is_ok();
    drop(file);
    if !staged || verified(&tmp).is_none() || crate::snapshot::replace(&tmp, path).is_err() {
        let _ = fs::remove_file(tmp);
        return None;
    }
    Some(())
}

#[cfg(windows)]
pub(crate) fn change(action: &str) {
    let update = || -> Option<()> {
        let path = destination()?;
        if action == "voice-remove" {
            verified(&path)?;
            return crate::snapshot::remove(&path).ok();
        }
        if verified(&path).is_some() {
            return Some(());
        }
        let bytes = match action {
            "voice-download" => get(URL, ARCHIVE_LEN).ok()?,
            "voice-import" => {
                let Some(picked) = crate::host::pick(false, "Pulse", Some(("ZIP", &["zip"])))
                else {
                    return Some(());
                };
                local(&picked)?
            }
            _ => return None,
        };
        install(&bytes, &path)
    };
    let result = update();
    inspect();
    FAILED.store(result.is_none(), Ordering::Release);
    BUSY.store(false, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_archives_without_touching_previous_files() {
        let path = std::env::temp_dir().join(format!("pulse-voice-test-{}", std::process::id()));
        let mut file = fs::File::create_new(&path).unwrap();
        std::io::Write::write_all(&mut file, b"previous").unwrap();
        drop(file);
        assert!(local(&path).is_none());
        assert!(install(b"PK", &path).is_none());
        assert!(install(&vec![0; ARCHIVE_LEN as usize], &path).is_none());
        assert_eq!(fs::read(&path).unwrap(), b"previous");
        fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "requires public GitHub access"]
    fn downloads_the_exact_public_voice_archive() {
        // Some test machines use a TLS proxy trusted by the OS. The
        // production client always uses its normal trust policy.
        let bytes = if let Some(bundle) = std::env::var_os("PULSE_TEST_CA_BUNDLE") {
            use ureq::tls::{parse_pem, PemItem, RootCerts, TlsConfig};
            let pem = fs::read(bundle).unwrap();
            let roots = parse_pem(&pem)
                .filter_map(|item| match item {
                    Ok(PemItem::Certificate(cert)) => Some(cert),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let tls = TlsConfig::builder()
                .root_certs(RootCerts::Specific(std::sync::Arc::new(roots)))
                .build();
            super::super::fetch(
                URL,
                ARCHIVE_LEN,
                crate::reach::agent(
                    ureq::Agent::config_builder()
                        .tls_config(tls)
                        .timeout_global(Some(std::time::Duration::from_secs(120)))
                        .build(),
                ),
            )
            .unwrap()
        } else {
            get(URL, ARCHIVE_LEN).unwrap()
        };
        assert_eq!(bytes.len() as u64, ARCHIVE_LEN);
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)), ARCHIVE_SHA);
    }

    #[test]
    #[ignore = "set PULSE_TEST_ARCHIVE to the release zip"]
    fn installs_exact_release_offline_and_rejects_modified_executable() {
        let source = PathBuf::from(std::env::var_os("PULSE_TEST_ARCHIVE").unwrap());
        let bytes = local(&source).unwrap();
        let dir = std::env::temp_dir().join(format!("pulse-release-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join(EXE);
        install(&bytes, &file).unwrap();
        assert_eq!(verified(&file), Some(file.clone()));
        std::io::Write::write_all(
            &mut fs::OpenOptions::new().write(true).open(&file).unwrap(),
            b"changed",
        )
        .unwrap();
        assert_eq!(file.metadata().unwrap().len(), EXE_LEN);
        assert_eq!(verified(&file), None);
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
