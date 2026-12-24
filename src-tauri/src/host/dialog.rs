//! Asking for a file or a folder, with Windows' own window. Whoever asks waits:
//! never the thread that draws.
use std::path::PathBuf;
use windows::core::{Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileSaveDialog, IFileDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// What it is called, and its ends: ("JSON", ["json"]).
pub(crate) type Kinds<'a> = Option<(&'a str, &'a [&'a str])>;

/// The window of ours that is being used: the question goes over it.
fn owner() -> Option<HWND> {
    let window = unsafe { GetForegroundWindow() };
    let mut of = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut of)) };
    (of == std::process::id()).then_some(window)
}

fn ask(dialog: &IFileDialog, title: &str, kinds: Kinds, folder: bool) -> Result<Option<PathBuf>> {
    unsafe {
        let mut how = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        if folder {
            how |= FOS_PICKFOLDERS;
        }
        dialog.SetOptions(how)?;
        if !title.is_empty() {
            dialog.SetTitle(&HSTRING::from(title))?;
        }
        if let Some((name, ends)) = kinds {
            let all = ends.iter().map(|end| format!("*.{end}"));
            let all = all.collect::<Vec<_>>().join(";");
            let (name, all) = (HSTRING::from(name), HSTRING::from(all));
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(name.as_ptr()),
                pszSpec: PCWSTR(all.as_ptr()),
            }])?;
            if let Some(end) = ends.first() {
                dialog.SetDefaultExtension(&HSTRING::from(*end))?;
            }
        }
        if dialog.Show(owner()).is_err() {
            return Ok(None); // they thought better of it
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = name.to_string().unwrap_or_default();
        CoTaskMemFree(Some(name.0.cast()));
        Ok((!path.is_empty()).then(|| path.into()))
    }
}

fn apart(with: impl FnOnce() -> Result<Option<PathBuf>>) -> Option<PathBuf> {
    unsafe {
        let begun = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let path = with();
        if begun {
            CoUninitialize();
        }
        path.unwrap_or_else(|error| {
            log::warn!("A file could not be asked for: {error}");
            None
        })
    }
}

pub(crate) fn pick(folder: bool, title: &str, kinds: Kinds) -> Option<PathBuf> {
    apart(|| {
        let dialog: IFileDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL) }?;
        if !folder {
            unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_FILEMUSTEXIST) }?;
        }
        ask(&dialog, title, kinds, folder)
    })
}

pub(crate) fn save(name: &str, kinds: Kinds) -> Option<PathBuf> {
    apart(|| {
        let dialog: IFileDialog = unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL) }?;
        unsafe {
            dialog.SetOptions(dialog.GetOptions()? | FOS_OVERWRITEPROMPT)?;
            dialog.SetFileName(&HSTRING::from(name))?;
        }
        ask(&dialog, "", kinds, false)
    })
}
