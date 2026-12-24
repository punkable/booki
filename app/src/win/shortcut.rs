//! Booki's own shortcuts, for its installer: `booki-dock.exe --shortcut menu`,
//! `desktop`, `anew` (those that are there) or `none`. They carry the name Windows knows Booki by, which is
//! what lets its notices be shown.
use super::apps::APP_USER_MODEL_ID;
use super::shell::with_com;
use super::shortcut_target;
use std::path::{Path, PathBuf};
use windows::core::{Interface, Result, HSTRING};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    IShellLinkW, SHChangeNotify, ShellLink, SHCNE_ASSOCCHANGED, SHCNF_FLUSHNOWAIT,
};

const ARG: &str = "--shortcut";
/// The Booki that is open ends, so its program can be changed.
const LEAVE: &str = "--leave";

fn places() -> [Option<PathBuf>; 2] {
    let name = format!("{}.lnk", crate::host::NAME);
    let menu = dirs::config_dir().map(|all| all.join("Microsoft/Windows/Start Menu/Programs"));
    [menu, dirs::desktop_dir()].map(|folder| folder.map(|folder| folder.join(&name)))
}

fn put(place: &Path, program: &Path) -> Result<()> {
    with_com(|| unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program))?;
        if let Some(folder) = program.parent() {
            link.SetWorkingDirectory(&HSTRING::from(folder))?;
        }
        // Told by its number: Explorer keeps the pictures it knows by place, and
        // after an update would go on with the old one.
        link.SetIconLocation(&HSTRING::from(program), -32512)?;
        let store: IPropertyStore = link.cast()?;
        store.SetValue(&APP_USER_MODEL_ID, &PROPVARIANT::from(crate::host::ID))?;
        store.Commit()?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(place), true)
    })
}

/// True when that was all this Booki was opened for.
pub(crate) fn run_cli() -> bool {
    if std::env::args().nth(1).as_deref() == Some(LEAVE) {
        crate::host::place::ask_to_end();
        return true;
    }
    let mut args = std::env::args().skip_while(|arg| arg != ARG);
    if args.next().is_none() {
        return false;
    }
    let which = args.next().unwrap_or_default();
    let Ok(program) = std::env::current_exe() else {
        return true;
    };
    let [menu, desktop] = places();
    let done = match which.as_str() {
        "menu" => menu.map(|place| put(&place, &program)),
        "desktop" => desktop.map(|place| put(&place, &program)),
        which @ ("none" | "anew") => {
            // Only the ones that open this very program.
            for place in [menu, desktop].into_iter().flatten() {
                let to = shortcut_target(&place.to_string_lossy());
                let ours = |to: String| to.eq_ignore_ascii_case(&program.to_string_lossy());
                if to.is_some_and(ours) {
                    if which == "none" {
                        let _ = std::fs::remove_file(&place);
                    } else {
                        let _ = put(&place, &program);
                    }
                }
            }
            None
        }
        _ => None,
    };
    // Explorer looks again at the icons it shows.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSHNOWAIT, None, None) };
    if let Some(Err(error)) = done {
        eprintln!("the shortcut was not made: {error}");
        std::process::exit(1);
    }
    true
}
