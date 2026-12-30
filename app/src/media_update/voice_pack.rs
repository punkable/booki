//! Optional Pulse worker. No URLs, filenames or arguments come from the project.
//! Legacy Pulso and Estudio releases use their own signed manifest protocol.
use super::{checked_limit, get, Digest, Path, PathBuf, Read, Sha256, PULSE_LIMIT};
use std::{
    fs,
    io::Cursor,
    sync::atomic::{AtomicBool, Ordering},
};

struct Package {
    url: &'static str,
    size: u64,
    sha: &'static str,
    exe_size: u64,
    exe_sha: &'static str,
}
const LIGHT: Package = Package {
    url: "https://github.com/punkable/booki-pulso/releases/download/pulse-v1.0.0/Pulse-1.0.0-Ligero-Windows-x64.zip",
    size: 3091961,
    sha: "124baa4f8b0d6f8a73eda0640ee0ae983138aab79aca90e35bdaece7fa461375",
    exe_size: 9095168,
    exe_sha: "92c2b87a757de3dcec3854633096bba5395d0b66d38ca029eeecbff9cf442ad2",
};
const FULL: Package = Package {
    url: "https://github.com/punkable/booki-pulso/releases/download/pulse-v1.0.0/Pulse-1.0.0-Completo-Windows-x64.zip",
    size: 21391906,
    sha: "cebfafc0f9b8c4a59713bea48d90e3d0f0005fb86975a76e13a173828d4a0a2b",
    exe_size: 48744448,
    exe_sha: "866da7434671a6fed17b9c1d979eec87fd21cb11603d17e25f0711f2dbe49fc5",
};
const EXE: &str = "booki-pulse.exe";
pub(crate) static READY: AtomicBool = AtomicBool::new(false);
pub(crate) static BUSY: AtomicBool = AtomicBool::new(false);
pub(crate) static FAILED: AtomicBool = AtomicBool::new(false);

impl Package {
    fn destination(&self) -> Option<PathBuf> {
        Some(
            dirs::data_local_dir()?
                .join(env!("BOOKI_DATA"))
                .join("plugins/pulse/engines")
                .join(self.exe_sha)
                .join(EXE),
        )
    }

    fn verified(&self, path: &Path) -> Option<PathBuf> {
        let metadata = fs::symlink_metadata(path).ok()?;
        if !metadata.is_file() || metadata.len() != self.exe_size {
            return None;
        }
        checked_limit(path, self.exe_sha, PULSE_LIMIT)
    }

    fn install(&self, bytes: &[u8], path: &Path) -> Option<()> {
        if bytes.len() as u64 != self.size || format!("{:x}", Sha256::digest(bytes)) != self.sha {
            return None;
        }
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
        // Ignore archive paths and permissions. Use only the fixed executable.
        let entry = archive.by_name(EXE).ok()?;
        if !entry.is_file() || entry.size() != self.exe_size || entry.size() > PULSE_LIMIT {
            return None;
        }
        let dir = path.parent()?;
        fs::create_dir_all(dir).ok()?;
        let tmp = dir.join(format!("voice-{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp).ok()?;
        let staged = std::io::copy(&mut entry.take(self.exe_size + 1), &mut file).ok()
            == Some(self.exe_size)
            && file.sync_all().is_ok();
        drop(file);
        if !staged || self.verified(&tmp).is_none() || crate::snapshot::replace(&tmp, path).is_err()
        {
            let _ = fs::remove_file(tmp);
            return None;
        }
        Some(())
    }
}
pub(crate) static LIGHT_FAILED: AtomicBool = AtomicBool::new(false);
pub(crate) static LIGHT_LOADING: AtomicBool = AtomicBool::new(false);

/// Called only on a background worker after Pulse was enabled and opened.
/// Serialize a simultaneous launch and microphone inventory on the first use.
#[cfg(windows)]
pub(super) fn light_worker() -> Option<PathBuf> {
    static LOAD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOAD.lock().ok()?;
    let Some(path) = LIGHT.destination() else {
        LIGHT_FAILED.store(true, Ordering::Release);
        return None;
    };
    if let Some(ready) = LIGHT.verified(&path) {
        LIGHT_FAILED.store(false, Ordering::Release);
        return Some(ready);
    }
    LIGHT_LOADING.store(true, Ordering::Release);
    let result = get(LIGHT.url, LIGHT.size)
        .ok()
        .and_then(|bytes| LIGHT.install(&bytes, &path))
        .and_then(|()| LIGHT.verified(&path));
    LIGHT_FAILED.store(result.is_none(), Ordering::Release);
    LIGHT_LOADING.store(false, Ordering::Release);
    result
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
    let result = FULL.destination().and_then(|path| FULL.verified(&path));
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
    if input.metadata().ok()?.len() != FULL.size {
        return None;
    }
    let mut bytes = Vec::with_capacity(FULL.size as usize);
    input.take(FULL.size + 1).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

#[cfg(windows)]
pub(crate) fn change(action: &str) {
    let update = || -> Option<()> {
        let path = FULL.destination()?;
        if action == "voice-remove" {
            FULL.verified(&path)?;
            return crate::snapshot::remove(&path).ok();
        }
        if FULL.verified(&path).is_some() {
            return Some(());
        }
        let bytes = match action {
            "voice-download" => get(FULL.url, FULL.size).ok()?,
            "voice-import" => {
                let Some(picked) = crate::host::pick(false, "Pulse", Some(("ZIP", &["zip"])))
                else {
                    return Some(());
                };
                local(&picked)?
            }
            _ => return None,
        };
        FULL.install(&bytes, &path)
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
    fn fixed_pulse_archives_cannot_be_confused_with_legacy_releases() {
        for p in [&LIGHT, &FULL] {
            assert!(p.exe_size <= PULSE_LIMIT && p.size < p.exe_size);
            assert!(p.url.starts_with(
                "https://github.com/punkable/booki-pulso/releases/download/pulse-v1.0.0/"
            ));
            assert!(p.sha.len() == 64 && p.exe_sha.len() == 64);
        }
        assert_ne!(LIGHT.exe_sha, FULL.exe_sha);
    }
    #[test]
    fn rejects_invalid_archives_without_touching_previous_files() {
        let path = std::env::temp_dir().join(format!("pulse-voice-test-{}", std::process::id()));
        let mut file = fs::File::create_new(&path).unwrap();
        std::io::Write::write_all(&mut file, b"previous").unwrap();
        drop(file);
        assert!(local(&path).is_none());
        assert!(FULL.install(b"PK", &path).is_none());
        assert!(FULL.install(&vec![0; FULL.size as usize], &path).is_none());
        assert_eq!(fs::read(&path).unwrap(), b"previous");
        fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "requires public GitHub access"]
    fn downloads_the_exact_public_voice_archive() {
        // Some test machines use a TLS proxy trusted by the OS. The
        // production client always uses its normal trust policy.
        for package in [&LIGHT, &FULL] {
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
                    package.url,
                    package.size,
                    crate::reach::agent(
                        ureq::Agent::config_builder()
                            .tls_config(tls)
                            .timeout_global(Some(std::time::Duration::from_secs(120)))
                            .build(),
                    ),
                )
                .unwrap()
            } else {
                get(package.url, package.size).unwrap()
            };
            assert_eq!(bytes.len() as u64, package.size);
            assert_eq!(format!("{:x}", Sha256::digest(&bytes)), package.sha);

            let dir = std::env::temp_dir().join(format!("pulse-download-{}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            let file = dir.join(EXE);
            package.install(&bytes, &file).unwrap();
            assert_eq!(package.verified(&file), Some(file.clone()));
            fs::remove_file(file).unwrap();
            fs::remove_dir(dir).unwrap();
        }
    }

    #[test]
    #[ignore = "set PULSE_TEST_ARCHIVE to the release zip"]
    fn installs_exact_release_offline_and_rejects_modified_executable() {
        let source = PathBuf::from(std::env::var_os("PULSE_TEST_ARCHIVE").unwrap());
        let bytes = local(&source).unwrap();
        let dir = std::env::temp_dir().join(format!("pulse-release-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join(EXE);
        FULL.install(&bytes, &file).unwrap();
        assert_eq!(FULL.verified(&file), Some(file.clone()));
        std::io::Write::write_all(
            &mut fs::OpenOptions::new().write(true).open(&file).unwrap(),
            b"changed",
        )
        .unwrap();
        assert_eq!(file.metadata().unwrap().len(), FULL.exe_size);
        assert_eq!(FULL.verified(&file), None);
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
