//! A signed, independently versioned worker for each Booki media protocol.
//! Only the manifest is signed. Its digest binds one exact executable and
//! the launcher checks both again offline. Projects never select a program.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
    time::Duration,
};
pub(crate) mod retire;
pub(crate) mod voice_pack;
const BASE: &str = "https://github.com/punkable/booki-pulso/releases";
const MAX: u64 = 32 * 1024 * 1024;
const TARGET: &str = if cfg!(target_arch = "aarch64") {
    "arm64"
} else {
    "x64"
};
const INVALID: &str = "media.invalid";
type Result<T> = std::result::Result<T, &'static str>;
type Version = [u32; 3];
fn version(v: &str) -> Option<Version> {
    let mut it = v.split('.');
    let mut n = || {
        let s = it.next()?;
        let value = s.parse::<u32>().ok()?;
        (value.to_string() == s).then_some(value)
    };
    let out = [n()?, n()?, n()?];
    it.next().is_none().then_some(out)
}
fn id(editor: bool) -> &'static str {
    if editor {
        "estudio"
    } else {
        "pulso"
    }
}
fn root(editor: bool) -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join(env!("BOOKI_DATA"))
            .join("plugins")
            .join(id(editor)),
    )
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Manifest {
    product: String,
    protocol: u32,
    arch: String,
    version: String,
    min_booki: String,
    sha256: String,
    size: u64,
}
impl Manifest {
    fn validate(&self, editor: bool) -> Result<Version> {
        if self.product != format!("booki-{}", id(editor))
            || self.arch != TARGET
            || !(1..=MAX).contains(&self.size)
            || self.sha256.len() != 64
            || !self
                .sha256
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        {
            return Err(INVALID);
        }
        if self.protocol != 1
            || version(&self.min_booki).ok_or(INVALID)?
                > version(env!("CARGO_PKG_VERSION")).ok_or(INVALID)?
        {
            return Err("media.incompatible");
        }
        version(&self.version)
            .filter(|v| *v > [0; 3])
            .ok_or(INVALID)
    }
    fn filename(&self) -> String {
        format!("{}-windows-{}.exe", self.product, TARGET)
    }
    fn path(&self, dir: &Path) -> PathBuf {
        dir.join(&self.sha256).join(self.filename())
    }
    fn matches(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.size && format!("{:x}", Sha256::digest(bytes)) == self.sha256
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Signed {
    body: String,
    signature: String,
}
impl Signed {
    fn read(&self, editor: bool) -> Result<(Manifest, Version)> {
        crate::host::renew::verify_component(self.body.as_bytes(), &self.signature)
            .map_err(|_| INVALID)?;
        let m: Manifest = serde_json::from_str(&self.body).map_err(|_| INVALID)?;
        let v = m.validate(editor)?;
        Ok((m, v))
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Slots {
    current: Option<Signed>,
    previous: Option<Signed>,
}
fn load(dir: &Path) -> Result<Slots> {
    let f = match fs::File::open(dir.join("installed.json")) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Slots::default()),
        _ => return Err(INVALID),
    };
    if f.metadata().map_err(|_| INVALID)?.len() > 65536 {
        return Err(INVALID);
    }
    serde_json::from_reader(f.take(65537)).map_err(|_| INVALID)
}
fn save(dir: &Path, slots: &Slots) -> Result<()> {
    let body = serde_json::to_vec(slots).map_err(|_| INVALID)?;
    if body.len() > 65536 {
        return Err(INVALID);
    }
    crate::snapshot::write_bytes(&dir.join("installed.json"), &body).map_err(|_| "media.write")
}
fn checked(path: &Path, sha: &str) -> Option<PathBuf> {
    checked_limit(path, sha, MAX)
}
// Only the compiled-in, hash-pinned live companion carries offline speech weights.
const PULSE_LIMIT: u64 = 48 * 1024 * 1024;
fn checked_limit(path: &Path, sha: &str, limit: u64) -> Option<PathBuf> {
    let file = fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > limit {
        return None;
    }
    let mut hash = Sha256::new();
    if std::io::copy(&mut file.take(limit + 1), &mut hash).ok()? > limit {
        return None;
    }
    format!("{:x}", hash.finalize())
        .eq_ignore_ascii_case(sha)
        .then(|| path.to_owned())
}
#[cfg(windows)]
pub(crate) fn pulse_worker() -> Option<PathBuf> {
    if !crate::pulse::AVAILABLE {
        return None;
    }
    let Some(hash) = option_env!("BOOKI_PULSE_SHA256") else {
        return voice_pack::light_worker();
    };
    let bin = std::env::current_exe()
        .ok()?
        .parent()?
        .join("media")
        .join("booki-pulse.exe");
    checked_limit(&bin, hash, PULSE_LIMIT)
}
fn resolve(slot: &Signed, dir: &Path, editor: bool) -> Option<PathBuf> {
    let (manifest, _) = slot.read(editor).ok()?;
    checked(&manifest.path(dir), &manifest.sha256)
}
fn pinned(editor: bool) -> Option<&'static str> {
    if editor {
        option_env!("BOOKI_ESTUDIO_SHA256")
    } else {
        option_env!("BOOKI_PULSO_SHA256")
    }
}
pub(crate) fn executable(editor: bool) -> Option<PathBuf> {
    if let Some(dir) = root(editor) {
        if let Ok(slots) = load(&dir) {
            if let Some(path) = slots
                .current
                .iter()
                .chain(&slots.previous)
                .find_map(|s| resolve(s, &dir, editor))
            {
                return Some(path);
            }
        }
    }
    let expected = pinned(editor)?;
    let path = std::env::current_exe()
        .ok()?
        .parent()?
        .join("media")
        .join(format!("booki-{}.exe", id(editor)));
    checked(&path, expected)
}
#[derive(Default, Clone)]
pub(crate) struct Status {
    pub version: Option<String>,
    pub rollback: bool,
}
static INFO: OnceLock<Mutex<[Option<Status>; 2]>> = OnceLock::new();
static BUSY: AtomicBool = AtomicBool::new(false);
pub(crate) fn busy() -> bool {
    BUSY.load(Ordering::Acquire)
}
pub(crate) fn status(editor: bool) -> Status {
    let mut cache = INFO
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    cache[editor as usize]
        .get_or_insert_with(|| {
            let slots = root(editor)
                .and_then(|dir| load(&dir).ok())
                .unwrap_or_default();
            let signed = slots
                .current
                .as_ref()
                .and_then(|s| s.read(editor).ok())
                .map(|(m, _)| m.version);
            Status {
                version: signed.or_else(|| pinned(editor).map(|_| "Preview".into())),
                rollback: slots.previous.is_some(),
            }
        })
        .clone()
}
/// Stage only the original, immutable package verified by the Windows job.
/// No installer is extracted, executed or elevated by this preview.
#[cfg(windows)]
pub(crate) fn prepare_cable() -> Option<PathBuf> {
    const URL: &str = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip";
    const SHA: &str = "bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90";
    const SIZE: u64 = 1_324_680;
    if !cfg!(target_arch = "x86_64") {
        return None;
    }
    let dir = dirs::cache_dir()?
        .join(env!("BOOKI_DATA"))
        .join("plugins")
        .join("pulse")
        .join("packages");
    let path = dir.join("VBCABLE_Driver_Pack46.zip");
    if let Some(cached) = checked(&path, SHA) {
        return Some(cached);
    }
    let data = get(URL, SIZE).ok()?;
    if data.len() as u64 != SIZE || format!("{:x}", Sha256::digest(&data)) != SHA {
        return None;
    }
    fs::create_dir_all(dir).ok()?;
    crate::snapshot::write_bytes(&path, &data).ok()?;
    checked(&path, SHA)
}
fn get(url: &str, max: u64) -> Result<Vec<u8>> {
    let agent = crate::reach::agent(
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(12)))
            .timeout_global(Some(Duration::from_secs(120)))
            .build(),
    );
    fetch(url, max, agent)
}
fn fetch(url: &str, max: u64, agent: ureq::Agent) -> Result<Vec<u8>> {
    let mut response = agent
        .get(url)
        .header("User-Agent", "Booki")
        .call()
        .map_err(|_| "media.network")?;
    // Avoid doubling the buffer near the end of large optional downloads.
    let capacity = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&n| n <= max)
        .unwrap_or(0);
    let mut bytes = Vec::with_capacity(capacity as usize);
    response
        .body_mut()
        .as_reader()
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "media.network")?;
    if bytes.len() as u64 > max {
        return Err(INVALID);
    }
    Ok(bytes)
}
fn probe(path: &Path, m: &Manifest) -> Result<()> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .arg("--booki-protocol")
        .current_dir(path.parent().ok_or(INVALID)?)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| INVALID)?;
    for _ in 0..100 {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut out = String::new();
                child
                    .stdout
                    .take()
                    .ok_or(INVALID)?
                    .take(128)
                    .read_to_string(&mut out)
                    .map_err(|_| INVALID)?;
                return if status.success() && out.trim() == format!("{} 1 {}", m.product, m.version)
                {
                    Ok(())
                } else {
                    Err(INVALID)
                };
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(INVALID)
}
// GitHub's /latest endpoint excludes prereleases. Discover public 0.x alphas
// separately. Never follow an asset URL or accept an executable from this list.
// Download a matching manifest and signature from the same immutable tag.
fn public_tag(body: &[u8]) -> Result<String> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        draft: bool,
        prerelease: bool,
    }
    let releases: Vec<Release> = serde_json::from_slice(body).map_err(|_| INVALID)?;
    releases
        .into_iter()
        .filter_map(|release| {
            let v = version(release.tag_name.strip_prefix('v')?)?;
            if release.draft || v == [0; 3] || (release.prerelease && v[0] != 0) {
                return None;
            }
            Some((!release.prerelease, v, release.tag_name))
        })
        .max()
        .map(|(_, _, tag)| tag)
        .ok_or("media.network")
}

fn change(editor: bool, rollback: bool) -> Result<&'static str> {
    let dir = root(editor).ok_or("media.write")?;
    let mut slots = load(&dir)?;
    if rollback {
        let back = slots.previous.as_ref().ok_or(INVALID)?;
        let (m, _) = back.read(editor)?;
        probe(&resolve(back, &dir, editor).ok_or(INVALID)?, &m)?;
        std::mem::swap(&mut slots.current, &mut slots.previous);
        save(&dir, &slots)?;
        return Ok("media.done");
    }
    let tag = public_tag(&get(
        "https://api.github.com/repos/punkable/booki-pulso/releases?per_page=10",
        1024 * 1024,
    )?)?;
    let url = format!(
        "{BASE}/download/{tag}/booki-{}-windows-{TARGET}-v1.json",
        id(editor)
    );
    let signed = Signed {
        body: String::from_utf8(get(&url, 4096)?).map_err(|_| INVALID)?,
        signature: String::from_utf8(get(&format!("{url}.sig"), 4096)?).map_err(|_| INVALID)?,
    };
    let (m, v) = signed.read(editor)?;
    if tag != format!("v{}", m.version) {
        return Err(INVALID);
    }
    for slot in slots.current.iter().chain(&slots.previous) {
        let (old, number) = slot.read(editor)?;
        if number > v || number == v && old.sha256 != m.sha256 {
            return Err(INVALID);
        }
    }
    let current = slots
        .current
        .as_ref()
        .and_then(|s| resolve(s, &dir, editor));
    let file = m.path(&dir);
    if current.as_ref() == Some(&file) {
        return Ok("media.current");
    }
    let asset = format!("{BASE}/download/v{}/{}", m.version, m.filename());
    let bytes = get(&asset, m.size)?;
    if !m.matches(&bytes) {
        return Err(INVALID);
    }
    if checked(&file, &m.sha256).is_none() {
        crate::snapshot::write_bytes(&file, &bytes).map_err(|_| "media.write")?;
    }
    probe(&checked(&file, &m.sha256).ok_or(INVALID)?, &m)?;
    let retired = slots
        .previous
        .as_ref()
        .and_then(|s| s.read(editor).ok())
        .map(|(old, _)| old.path(&dir));
    if current.is_some() {
        slots.previous = slots.current.take();
    }
    slots.current = Some(signed);
    save(&dir, &slots)?;
    if let Some(old) = retired {
        if old != file && current.is_some() && Some(&old) != current.as_ref() {
            let _ = fs::remove_file(&old);
            if let Some(folder) = old.parent() {
                let _ = fs::remove_dir(folder);
            }
        }
    }
    Ok("media.done")
}
pub(crate) fn start(
    editor: bool,
    rollback: bool,
    done: impl FnOnce(bool, &'static str) + Send + 'static,
) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let result = change(editor, rollback);
        if let Some(info) = INFO.get() {
            info.lock().unwrap_or_else(|e| e.into_inner())[editor as usize] = None;
        }
        BUSY.store(false, Ordering::Release);
        match result {
            Ok(msg) => done(true, msg),
            Err(msg) => done(false, msg),
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_audio_weights_do_not_change_the_update_limit() {
        assert_eq!(MAX, 32 * 1024 * 1024);
        assert_eq!(PULSE_LIMIT, 48 * 1024 * 1024);
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let bytes = fs::read(&path).unwrap();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        assert_eq!(
            checked_limit(&path, &hash, bytes.len() as u64),
            Some(path.clone())
        );
        assert_eq!(checked_limit(&path, &hash, bytes.len() as u64 - 1), None);
        assert_eq!(checked_limit(&path, &"0".repeat(64), PULSE_LIMIT), None);
    }
    #[test]
    fn selects_a_public_tag_and_prefers_stable_to_early_access() {
        let alpha = br#"[{"draft":false,"prerelease":true,"tag_name":"v0.1.0"},
        {"draft":false,"prerelease":true,"tag_name":"v0.10.0"},
        {"draft":false,"prerelease":true,"tag_name":"v0.9.0"},
        {"draft":true,"prerelease":false,"tag_name":"v3.0.0"},
        {"draft":false,"prerelease":false,"tag_name":"v0.10.0/other"}]"#;
        assert_eq!(public_tag(alpha).unwrap(), "v0.10.0");
        assert_eq!(
            public_tag(
                br#"[{"draft":false,"prerelease":true,"tag_name":"v2.0.0"},
        {"draft":false,"prerelease":false,"tag_name":"v1.0.0"}]"#
            )
            .unwrap(),
            "v1.0.0"
        );
        assert!(public_tag(b"[]").is_err());
        assert!(public_tag(b"{}").is_err());
    }
    #[test]
    fn binds_version_product_protocol_and_content() {
        let mut m = Manifest {
            product: "booki-estudio".into(),
            arch: TARGET.into(),
            protocol: 1,
            version: "0.1.0".into(),
            min_booki: "3.0.0".into(),
            size: 4,
            sha256: format!("{:x}", Sha256::digest(b"test")),
        };
        assert!(m.matches(b"test") && !m.matches(b"fail"));
        assert_eq!(m.validate(true), Ok([0, 1, 0]));
        assert!(m.validate(false).is_err());
        for bad in ["1.0", "1.0.0/other", "01.0.0", "3.0.0-beta", "1.0.1.0"] {
            assert!(version(bad).is_none());
        }
        m.protocol = 2;
        assert!(m.validate(true).is_err());
        m.protocol = 1;
        m.min_booki = "9.0.0".into();
        assert!(m.validate(true).is_err());
        m.min_booki = "3.0.0".into();
        m.arch = "other".into();
        assert!(m.validate(true).is_err());
        let forged = Signed {
            body: "{}".into(),
            signature: "aW52YWxpZA==".into(),
        };
        assert!(forged.read(true).is_err());
    }
}
