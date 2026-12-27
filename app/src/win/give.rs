//! A text that is dragged into another program, as if it had been dragged from
//! one. The hand says where it can go, and nothing hangs from it: Windows has
//! only a white square for a text.
use windows::core::{implement, BOOL, HRESULT};
use windows::Win32::Foundation::{
    GlobalFree, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HGLOBAL, S_OK,
};
use windows::Win32::System::Com::{
    IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY,
    DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::SHCreateDataObject;

/// It goes until the button is let go, or Escape is pressed.
#[implement(IDropSource)]
struct Hand;
impl IDropSource_Impl for Hand_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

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
pub(crate) fn give_text(text: &str) -> bool {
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
        let hand: IDropSource = Hand.into();
        let mut done = DROPEFFECT_NONE;
        // What it answers is how it ended, and an error only if it is one.
        DoDragDrop(&given, &hand, DROPEFFECT_COPY, &mut done).ok()?;
        Ok(done)
    };
    match gives() {
        Ok(done) => done != DROPEFFECT_NONE,
        Err::<_, windows::core::Error>(error) => {
            log::warn!("bar: a text was not dragged: {error}");
            false
        }
    }
}
