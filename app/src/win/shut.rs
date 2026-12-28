//! What Windows encrypts for its user (DPAPI, AES of 256 bits), with a word of
//! ours without which it does not open. What was open in Windows' memory is
//! wiped before it is given back: nobody finds it there afterwards.
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use zeroize::Zeroize;

fn blob(of: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: of.len() as u32,
        // Neither of the two writes in what it is given.
        pbData: of.as_ptr().cast_mut(),
    }
}

/// What it gave, in memory of ours; its own is wiped.
///
/// # Safety
/// `given` is what one of the two has just filled in.
unsafe fn taken(given: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if given.pbData.is_null() {
        return Vec::new();
    }
    let all = std::slice::from_raw_parts_mut(given.pbData, given.cbData as usize);
    let ours = all.to_vec();
    all.zeroize();
    let _ = LocalFree(Some(HLOCAL(given.pbData.cast())));
    ours
}

pub(crate) fn shut(open: &[u8], word: Option<&[u8]>) -> Option<Vec<u8>> {
    let word = word.map(blob);
    let word = word.as_ref().map(std::ptr::from_ref);
    let mut given = CRYPT_INTEGER_BLOB::default();
    let alone = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: all of it lives until it answers, and what it fills in is taken.
    unsafe {
        CryptProtectData(&blob(open), None, word, None, None, alone, &mut given).ok()?;
        Some(taken(given))
    }
}

pub(crate) fn open(shut: &[u8], word: Option<&[u8]>) -> Option<Vec<u8>> {
    let word = word.map(blob);
    let word = word.as_ref().map(std::ptr::from_ref);
    let mut given = CRYPT_INTEGER_BLOB::default();
    let alone = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: as above.
    unsafe {
        CryptUnprotectData(&blob(shut), None, word, None, None, alone, &mut given).ok()?;
        Some(taken(given))
    }
}
