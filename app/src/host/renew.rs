//! A newer Booki: whether there is one, bringing it, checking that it is ours
//! and putting it in place. The list, the signature and the installer are the
//! ones of every Booki since the first, so any of them can go to any later one.
use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

const LIST: &str = "https://github.com/punkable/booki/releases/latest/download/latest.json";
/// What every Booki is signed with; its other half is in nobody's computer.
const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEUwQ0JCRTlFQ0M0MDAzQkEKUldTNkEwRE1ucjdMNEZtTER1Q2lNNk5LT1hKbGl0aHZ5Zm1PempSWTZGWk9TWGM0U2toNVNMU2IK";
/// No installer of Booki is near this.
const MOST: u64 = 200 * 1024 * 1024;

/// What a version brings, told in one language: a line, the few things that
/// are gained, and all of it in parts.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(crate) struct Brings {
    pub headline: String,
    pub gains: Vec<[String; 2]>,
    pub sections: Vec<(String, Vec<String>)>,
}
impl Brings {
    /// It comes from outside: no more of it than there is room for.
    fn kept(mut self) -> Self {
        let cut = |text: &mut String, most: usize| {
            *text = text
                .chars()
                .filter(|c| !c.is_control())
                .take(most)
                .collect();
        };
        cut(&mut self.headline, 160);
        self.gains.truncate(3);
        for [name, says] in &mut self.gains {
            cut(name, 40);
            cut(says, 180);
        }
        self.sections.truncate(8);
        for (name, notes) in &mut self.sections {
            cut(name, 60);
            notes.truncate(12);
            notes.iter_mut().for_each(|note| cut(note, 700));
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Newer {
    pub version: String,
    /// Of its installer; 0 when the list does not say.
    pub size: u64,
    /// By language.
    pub news: HashMap<String, Brings>,
    url: String,
    signature: String,
}

#[derive(Deserialize)]
struct List {
    version: String,
    platforms: HashMap<String, One>,
    /// Since 2.5: a list of before has none.
    #[serde(default)]
    news: HashMap<String, Brings>,
}
#[derive(Deserialize)]
struct One {
    signature: String,
    url: String,
    #[serde(default)]
    size: u64,
}

const fn platform() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "windows-aarch64"
    } else {
        "windows-x86_64"
    }
}

/// "v2.10.1" as numbers; what is not one is no version.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let version = version.trim().trim_start_matches('v');
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}

fn newer(list: &str, own: &str) -> Result<Option<Newer>, String> {
    let list: List = serde_json::from_str(list).map_err(|e| e.to_string())?;
    let there = numbers(&list.version).ok_or("the list has no version")?;
    if there <= numbers(own).unwrap_or_default() {
        return Ok(None);
    }
    let mut all = list.platforms;
    let one = all.remove(platform()).ok_or("there is none for this PC")?;
    if !one.url.starts_with("https://") {
        return Err("it is not brought safely".into());
    }
    Ok(Some(Newer {
        version: list.version.trim().trim_start_matches('v').into(),
        size: one.size.min(MOST),
        news: list
            .news
            .into_iter()
            .take(12)
            .map(|(lang, news)| (lang, news.kept()))
            .collect(),
        url: one.url,
        signature: one.signature,
    }))
}

fn agent(most: Duration) -> ureq::Agent {
    let how = ureq::Agent::config_builder()
        .user_agent("booki")
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(most))
        .https_only(true)
        .build();
    crate::reach::agent(how)
}

pub(crate) fn look() -> Result<Option<Newer>, String> {
    // For the pictures and the tests on Windows: another list, or as if this
    // were an older one. Never in a published Booki.
    #[cfg(debug_assertions)]
    if let Some(list) = std::env::var_os("BOOKI_UPDATE_LIST") {
        let list = std::fs::read_to_string(list).map_err(|e| e.to_string())?;
        let own = std::env::var("BOOKI_UPDATE_FROM").unwrap_or_else(|_| "0.0.1".into());
        return newer(list.trim_start_matches('\u{feff}'), &own);
    }
    if cfg!(booki_alpha) {
        return Ok(None);
    }
    let answer = agent(Duration::from_secs(20)).get(LIST).call();
    let mut answer = answer.map_err(|e| e.to_string())?;
    let list = answer.body_mut().with_config().limit(1024 * 1024);
    let list = list.read_to_string().map_err(|e| e.to_string())?;
    newer(&list, env!("CARGO_PKG_VERSION"))
}

fn plain(text: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(text.trim());
    String::from_utf8(bytes.map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Whether it is as it was signed. Nothing of it is used before.
pub(crate) fn is_ours(one: &Newer, file: &[u8]) -> Result<(), String> {
    check(file, &one.signature, KEY)
}
pub(crate) fn verify_component(file: &[u8], signature: &str) -> Result<(), String> {
    check(file, signature, KEY)
}
fn check(file: &[u8], signature: &str, key: &str) -> Result<(), String> {
    let key = PublicKey::decode(&plain(key)?).map_err(|e| e.to_string())?;
    let signature = Signature::decode(&plain(signature)?).map_err(|e| e.to_string())?;
    key.verify(file, &signature, true)
        .map_err(|e| e.to_string())
}

/// It was told to stop.
pub(crate) const STOPPED: &str = "stopped";

/// Bring it, telling how much of it there is, and of how much; `tells` says
/// whether to go on. It is not checked yet.
pub(crate) fn bring(
    one: &Newer,
    tells: impl Fn(u64, Option<u64>) -> bool,
) -> Result<Vec<u8>, String> {
    let answer = agent(Duration::from_secs(20 * 60)).get(&one.url).call();
    let mut answer = answer.map_err(|e| e.to_string())?;
    let whole = answer.body().content_length().filter(|size| *size > 0);
    if whole.is_some_and(|size| size > MOST) {
        return Err("it is too large".into());
    }
    let mut from = answer.body_mut().as_reader().take(MOST);
    let mut file = Vec::with_capacity(whole.unwrap_or(0) as usize);
    let mut part = vec![0; 64 * 1024];
    let mut told = -1_i64;
    loop {
        let more = from.read(&mut part).map_err(|e| e.to_string())?;
        if more == 0 {
            break;
        }
        file.extend_from_slice(&part[..more]);
        // Once for each hundredth, or for each part when it is not known.
        let here = file.len() as u64;
        let now = whole.map_or(here, |whole| here * 100 / whole) as i64;
        if now != told {
            told = now;
            // For who looks at how it is told, in the edition of tests.
            #[cfg(debug_assertions)]
            if let Some(slow) = std::env::var_os("BOOKI_UPDATE_SLOW") {
                let slow = slow.to_string_lossy().parse().unwrap_or(0);
                std::thread::sleep(Duration::from_millis(slow));
            }
            if !tells(here, whole) {
                return Err(STOPPED.into());
            }
        }
    }
    if whole.is_some_and(|whole| whole != file.len() as u64) {
        return Err("it did not come whole".into());
    }
    Ok(file)
}

/// Run its installer, which waits for this Booki to end and opens the new one.
#[cfg(windows)]
pub(crate) fn put(one: &Newer, file: &[u8]) -> Result<(), String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;
    // `leftovers.rs` throws the folder away afterwards, by its name.
    let folder = format!(
        "{}-{}-updater-{:x}",
        super::NAME,
        one.version,
        crate::clock::now_ms()
    );
    let folder = std::env::temp_dir().join(folder);
    std::fs::create_dir(&folder).map_err(|e| e.to_string())?;
    let program = folder.join(format!("{}-{}-installer.exe", super::NAME, one.version));
    std::fs::write(&program, file).map_err(|e| e.to_string())?;
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let own = own.parent().ok_or("this Booki is nowhere")?;
    let began = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(program.as_path()),
            &HSTRING::from(arguments(&own.to_string_lossy())),
            PCWSTR::null(),
            SW_SHOW,
        )
    };
    if began.0 as isize <= 32 {
        return Err(format!(
            "the installer did not begin ({})",
            began.0 as isize
        ));
    }
    super::exit();
    Ok(())
}

/// Quietly, as an update, and Booki again when it is done. NSIS wants the
/// folder last and without quotes.
#[cfg(any(windows, test))]
fn arguments(folder: &str) -> String {
    format!("/S /UPDATE /R /ARGS /D={folder}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_later_one_is_an_update() {
        let list = |version: &str| {
            format!(
                r#"{{"version":"{version}","platforms":{{"{}":{{"signature":"s","url":"https://a.b/c.exe"}}}}}}"#,
                platform()
            )
        };
        let there = |version: &str| {
            newer(&list(version), "2.1.0")
                .unwrap()
                .map(|one| one.version)
        };
        assert_eq!(there("2.1.1").as_deref(), Some("2.1.1"));
        assert_eq!(there("v2.10.0").as_deref(), Some("2.10.0"));
        for old in ["2.1.0", "2.0.9", "1.9.9"] {
            assert_eq!(there(old), None);
        }
        assert!(newer(&list("latest"), "2.1.0").is_err());
        assert!(newer(r#"{"version":"3.0.0","platforms":{}}"#, "2.1.0").is_err());
        assert!(newer("<html>", "2.1.0").is_err());
        let plain = list("3.0.0").replace("https:", "http:");
        assert!(newer(&plain, "2.1.0").is_err());
    }

    #[test]
    fn what_it_brings_is_told_by_language_and_a_list_of_before_has_none() {
        let list = |more: &str| {
            format!(
                r#"{{"version":"3.0.0","platforms":{{"{}":{{"signature":"s","url":"https://a.b/c.exe","size":3}}}}{more}}}"#,
                platform()
            )
        };
        let old = newer(&list(""), "2.1.0").unwrap().unwrap();
        assert!(old.news.is_empty() && old.size == 3);
        let long = "x".repeat(900);
        let news = format!(
            r#","news":{{"es":{{"headline":"A\nb","gains":[["1","a"],["2","b"],["3","c"],["4","d"]],"sections":[["P",["{long}"]]]}}}}"#
        );
        let new = newer(&list(&news), "2.1.0").unwrap().unwrap();
        let es = &new.news["es"];
        assert_eq!((es.headline.as_str(), es.gains.len()), ("Ab", 3));
        assert_eq!(es.sections[0].1[0].len(), 700);
        // One that is not as it should be is no reason to stay behind.
        assert!(newer(&list(r#","news":{"es":{}}"#), "2.1.0")
            .unwrap()
            .is_some());
    }

    #[test]
    fn a_file_that_is_not_as_it_was_signed_is_refused() {
        // Of minisign's own documentation: a key and a file with "test".
        let encode = |text: &str| base64::engine::general_purpose::STANDARD.encode(text);
        let key = encode("untrusted comment: minisign public key E7620F1842B4E81F\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3");
        let signature = encode("untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1556193335\tfile:test\ny/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==");
        assert_eq!(check(b"test", &signature, &key), Ok(()));
        assert!(check(b"tesT", &signature, &key).is_err());
        assert!(check(b"test", &signature, KEY).is_err(), "another's key");
        assert!(check(b"test", "", &key).is_err());
        assert!(PublicKey::decode(&plain(KEY).unwrap()).is_ok());
    }

    #[test]
    fn the_installer_is_told_where_it_goes_last() {
        let said = arguments(r"C:\Users\me\AppData\Local\Booki");
        assert!(said.ends_with(r"/D=C:\Users\me\AppData\Local\Booki"));
        assert!(said.starts_with("/S /UPDATE /R "));
    }

    #[test]
    fn no_list_can_end_the_dock() {
        let list = r#"{"version":"9.9.9","platforms":{"windows-x86_64":{"url":"https://a/b","signature":"x","size":9}},"news":{"en":{"headline":"é"}}}"#;
        crate::util::batter::texts(&[list, "1.2.3"], |text| {
            let _ = (newer(text, "2.0.0"), numbers(text), plain(text));
        });
    }
}

#[cfg(test)]
#[test]
fn check_public_301() {
    assert_eq!(env!("CARGO_PKG_VERSION"), "3.0.0");
    assert!(std::env::var_os("BOOKI_UPDATE_LIST").is_none());
    let update = look().unwrap().expect("update available");
    assert_eq!(update.version, "3.0.1");
    let bytes = bring(&update, |_, _| true).expect("download");
    is_ours(&update, &bytes).expect("signature");
    assert_eq!(bytes.len() as u64, update.size);
}
