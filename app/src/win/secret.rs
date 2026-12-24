//! One secret in Windows' Credential Manager: encrypted for this user, out of
//! Booki's own files, its copies and its profiles.
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};

pub(crate) fn save(name: &str, secret: &str) -> Result<(), String> {
    let mut target: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut user: Vec<u16> = "Booki\0".encode_utf16().collect();
    let mut blob = secret.as_bytes().to_vec();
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

pub(crate) fn read(name: &str) -> Option<String> {
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(&HSTRING::from(name), CRED_TYPE_GENERIC, None, &mut found).ok()?;
        let credential = &*found;
        let size = credential.CredentialBlobSize as usize;
        let secret = (size > 0 && !credential.CredentialBlob.is_null())
            .then(|| std::slice::from_raw_parts(credential.CredentialBlob, size).to_vec());
        CredFree(found as *const _);
        String::from_utf8(secret?).ok()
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
        assert_eq!(super::read(&name), None);
        super::save(&name, "one").unwrap();
        super::save(&name, "twö").unwrap();
        assert_eq!(super::read(&name).as_deref(), Some("twö"));
        super::forget(&name);
        assert_eq!(super::read(&name), None);
    }
}
