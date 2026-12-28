//! One secret in Windows' Credential Manager: encrypted for this user, out of
//! Booki's own files, its copies and its profiles. The Manager hands what it
//! keeps to any program of this user that asks for it by its name, so what it
//! is given is encrypted already, for this user and for Booki: those programs
//! and the tools that list credentials find no key to read.
use crate::util::Secret;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

/// What is written this way begins so; before 2.1.2 it was the secret itself.
const MARK: &[u8] = b"booki1:";

fn lock(name: &str, secret: &str) -> Option<Vec<u8>> {
    let shut = super::shut::shut(secret.as_bytes(), Some(name.as_bytes()))?;
    Some([MARK, &shut].concat())
}
fn unlock(name: &str, kept: &[u8]) -> Option<Secret> {
    let kept = kept.strip_prefix(MARK)?;
    let open = super::shut::open(kept, Some(name.as_bytes()))?;
    Secret::of(open)
}

pub(crate) fn save(name: &str, secret: &str) -> Result<(), String> {
    let mut target: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut user: Vec<u16> = "Booki\0".encode_utf16().collect();
    let mut blob = lock(name, secret).ok_or("it could not be encrypted")?;
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        UserName: PWSTR(user.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&credential, 0) }.map_err(|error| error.to_string())
}

fn kept(name: &str) -> Option<Vec<u8>> {
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(&HSTRING::from(name), CRED_TYPE_GENERIC, None, &mut found).ok()?;
        let credential = &*found;
        let size = credential.CredentialBlobSize as usize;
        let kept = (size > 0 && !credential.CredentialBlob.is_null())
            .then(|| std::slice::from_raw_parts(credential.CredentialBlob, size).to_vec());
        CredFree(found as *const _);
        kept
    }
}

pub(crate) fn read(name: &str) -> Option<Secret> {
    let kept = kept(name)?;
    if kept.starts_with(MARK) {
        return unlock(name, &kept);
    }
    // From an earlier version: locked now, the first time it is needed.
    let secret = Secret::of(kept)?;
    if let Err(error) = save(name, &secret) {
        log::warn!("a kept secret could not be locked again: {error}");
    }
    Some(secret)
}

/// The key of Booki's own files: made by chance the first time, and never
/// again while Windows cannot say that there is none. A new one would leave
/// all that was encrypted shut for good.
pub(crate) fn own_key() -> Option<&'static Secret> {
    static KEY: std::sync::Mutex<Option<&'static Secret>> = std::sync::Mutex::new(None);
    let mut known = KEY.lock().unwrap_or_else(|e| e.into_inner());
    if known.is_none() {
        let name = format!("{}/Files", crate::host::NAME.replace(' ', ""));
        let copy = crate::config::config_dir().join("files.key");
        // A tool that cleans the Credential Manager would shut the settings for
        // good: beside them there is a copy, locked in the same way.
        if is_missing(&name) {
            // A busy or unreadable backup must not be replaced with a different key.
            match std::fs::read(&copy) {
                Ok(shut) => {
                    let key = unlock(&name, &shut)?;
                    save(&name, &key).ok()?;
                    if is_missing(&name) {
                        return None;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return None,
            }
        }
        if is_missing(&name) {
            let chance: [u8; 32] = chance().ok()?;
            let written: String = chance.iter().map(|byte| format!("{byte:02x}")).collect();
            if let Err(error) = save(&name, &written) {
                log::warn!("Booki's own key was not kept: {error}");
                return None;
            }
        }
        // As it was kept: what cannot be read again is not used.
        let key = read(&name)?;
        let same = std::fs::read(&copy)
            .ok()
            .and_then(|shut| unlock(&name, &shut))
            .is_some_and(|copy| *copy == *key);
        if !same {
            let kept = lock(&name, &key).ok_or("it could not be encrypted".to_string());
            if let Err(error) = kept.and_then(|shut| crate::snapshot::write_bytes(&copy, &shut)) {
                log::warn!("the copy of Booki's own key was not kept: {error}");
            }
        }
        *known = Some(&*Box::leak(Box::new(key)));
    }
    *known
}

/// Bytes nobody can guess, from Windows.
pub(crate) fn chance<const MANY: usize>() -> Result<[u8; MANY], String> {
    let mut all = [0_u8; MANY];
    let how = BCRYPT_USE_SYSTEM_PREFERRED_RNG;
    unsafe { BCryptGenRandom(None, &mut all, how) }
        .ok()
        .map_err(|error| error.to_string())?;
    Ok(all)
}

fn is_missing(name: &str) -> bool {
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    let asked = unsafe { CredReadW(&HSTRING::from(name), CRED_TYPE_GENERIC, None, &mut found) };
    match asked {
        Ok(()) => {
            unsafe { CredFree(found as *const _) };
            false
        }
        Err(error) => error.code() == ERROR_NOT_FOUND.to_hresult(),
    }
}

pub(crate) fn forget(name: &str) {
    let _ = unsafe { CredDeleteW(&HSTRING::from(name), CRED_TYPE_GENERIC, None) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_secret_is_kept_replaced_and_forgotten() {
        let name = format!("Booki test {}", std::process::id());
        let read = || super::read(&name).map(|secret| secret.to_string());
        assert_eq!(read(), None);
        super::save(&name, "one").unwrap();
        super::save(&name, "a secret twö").unwrap();
        assert_eq!(read().as_deref(), Some("a secret twö"));
        // Who asks Windows for it does not find it.
        let kept = super::kept(&name).unwrap();
        let shown = String::from_utf8_lossy(&kept);
        assert!(!shown.contains("secret"), "{shown}");
        assert!(super::unlock("another name", &kept).is_none());
        super::forget(&name);
        assert_eq!(read(), None);
    }

    #[test]
    fn the_key_of_the_files_comes_back_from_its_copy() {
        let key = super::own_key().expect("there is one").to_string();
        assert_eq!(key.len(), 64);
        let name = format!("{}/Files", crate::host::NAME.replace(' ', ""));
        let copy = crate::config::config_dir().join("files.key");
        let shut = std::fs::read(&copy).expect("and its copy");
        assert!(!String::from_utf8_lossy(&shut).contains(&key));
        assert_eq!(super::unlock(&name, &shut).unwrap().to_string(), key);
    }
}
