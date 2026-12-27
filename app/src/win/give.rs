//! A text that is dragged into another program, as if it had been dragged from
//! one: the shell keeps it and shows how it goes.
use windows::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
use windows::Win32::System::Com::{
    IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{CF_UNICODETEXT, DROPEFFECT_COPY, DROPEFFECT_NONE};
use windows::Win32::UI::Shell::{SHCreateDataObject, SHDoDragDrop};

/// The memory of a text, for who takes it.
unsafe fn kept(text: &str) -> windows::core::Result<HGLOBAL> {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
    let to = GlobalLock(memory).cast::<u16>();
    if to.is_null() {
        let _ = GlobalFree(Some(memory));
        return Err(windows::core::Error::from_thread());
    }
    std::ptr::copy_nonoverlapping(wide.as_ptr(), to, wide.len());
    let _ = GlobalUnlock(memory);
    Ok(memory)
}

/// Waits until it is let go. True when something took it.
pub(crate) fn give_text(window: isize, text: &str) -> bool {
    let gives = || unsafe {
        let given: IDataObject = SHCreateDataObject(None, None, None)?;
        let how = FORMATETC {
            cfFormat: CF_UNICODETEXT.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        let memory = kept(text)?;
        let medium = STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: memory },
            pUnkForRelease: std::mem::ManuallyDrop::new(None),
        };
        // From here on it is of the shell, which frees it.
        if let Err(error) = given.SetData(&how, &medium, true) {
            let _ = GlobalFree(Some(memory));
            return Err(error);
        }
        let window = HWND(window as *mut _);
        SHDoDragDrop(Some(window), &given, None, DROPEFFECT_COPY)
    };
    match gives() {
        Ok(done) => done != DROPEFFECT_NONE,
        Err(error) => {
            log::warn!("bar: a text was not dragged: {error}");
            false
        }
    }
}
