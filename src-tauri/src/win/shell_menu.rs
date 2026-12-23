//! Blip's entry in the menu Explorer shows for a file, chosen as a click would.
//! Runs in a process of its own (partners.rs).
//!
//! The Blip of the Microsoft Store only shows in Windows 11's own menu: its
//! package registers a command (IExplorerCommand) that any program may ask for
//! by its class. The older menu is looked at when there is none.
use super::capture::Key;
use super::shell::{wide, with_com};
use crate::partners::{is_blip, is_blip_package, Sent};
use windows::core::{Interface, GUID, PCSTR, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Registry::HKEY_CLASSES_ROOT;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_SFUIObject, IContextMenu, IContextMenu2, IContextMenu3, IExplorerCommand, IShellItemArray,
    SHCreateShellItemArrayFromIDLists, SHParseDisplayName, CMF_NORMAL, CMINVOKECOMMANDINFO,
    ECF_ISSEPARATOR, ECS_DISABLED, ECS_HIDDEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, DispatchMessageW, GetMenuItemCount, GetMenuItemID,
    GetMenuStringW, GetSubMenu, PeekMessageW, TranslateMessage, HMENU, MF_BYPOSITION, MSG,
    PM_REMOVE, SW_SHOWNORMAL, WM_INITMENUPOPUP,
};

/// CMIC_MASK_NOASYNC: the entry's work is done when the call returns.
const WAIT_FOR_IT: u32 = 0x100;
/// The menu's own numbers for its entries start here.
const FIRST: u32 = 1;

fn label(menu: HMENU, at: i32) -> String {
    let mut text = [0u16; 260];
    let length = unsafe { GetMenuStringW(menu, at as u32, Some(&mut text), MF_BYPOSITION) };
    String::from_utf16_lossy(&text[..length.max(0) as usize])
}

fn labels(menu: HMENU) -> Vec<(i32, String)> {
    let count = unsafe { GetMenuItemCount(Some(menu)) }.max(0);
    (0..count)
        .map(|at| (at, label(menu, at)))
        .filter(|(_, text)| !text.trim().is_empty())
        .collect()
}

fn tidy(label: &str) -> String {
    label
        .replace('&', "")
        .split('\t')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

/// A list inside the menu is only filled in when it is about to be seen.
unsafe fn fill(menu: &IContextMenu, list: HMENU, at: i32) {
    let (wp, lp) = (WPARAM(list.0 as usize), LPARAM(at as isize));
    if let Ok(menu) = menu.cast::<IContextMenu3>() {
        let _ = menu.HandleMenuMsg2(WM_INITMENUPOPUP, wp, lp, None);
    } else if let Ok(menu) = menu.cast::<IContextMenu2>() {
        let _ = menu.HandleMenuMsg(WM_INITMENUPOPUP, wp, lp);
    }
}

unsafe fn choose(menu: &IContextMenu, id: u32) -> bool {
    let info = CMINVOKECOMMANDINFO {
        cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
        fMask: WAIT_FOR_IT,
        hwnd: HWND::default(),
        // An entry is named by its number, in place of a text.
        lpVerb: PCSTR((id - FIRST) as usize as *const u8),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    menu.InvokeCommand(&info).is_ok()
}

/// The files as Explorer hands them over.
unsafe fn items(paths: &[String]) -> windows::core::Result<IShellItemArray> {
    let mut ids: Vec<*const ITEMIDLIST> = Vec::new();
    for path in paths {
        let name = wide(path);
        let mut id = std::ptr::null_mut();
        if SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut id, 0, None).is_ok() {
            ids.push(id);
        }
    }
    let array = SHCreateShellItemArrayFromIDLists(&ids);
    for id in ids {
        CoTaskMemFree(Some(id as _));
    }
    array
}

/// The classes Blip's package registers, from any version of it.
fn blip_classes() -> Vec<GUID> {
    const PACKAGES: &str = "PackagedCom\\Package";
    Key::open(HKEY_CLASSES_ROOT, PACKAGES)
        .map(|packages| packages.children())
        .unwrap_or_default()
        .into_iter()
        .filter(|package| is_blip_package(package))
        .filter_map(|package| {
            Key::open(HKEY_CLASSES_ROOT, &format!("{PACKAGES}\\{package}\\Class"))
        })
        .flat_map(|classes| classes.children())
        .filter_map(|class| GUID::try_from(class.trim_matches(['{', '}'])).ok())
        .collect()
}

unsafe fn text(title: windows::core::Result<PWSTR>) -> String {
    let Some(title) = title.ok().filter(|title| !title.is_null()) else {
        return String::new();
    };
    let text = title.to_string().unwrap_or_default();
    CoTaskMemFree(Some(title.0 as _));
    text.trim().to_string()
}

unsafe fn by_command(files: &IShellItemArray, choice: Option<&str>) -> Option<Sent> {
    let command = blip_classes().into_iter().find_map(|class| {
        let command: IExplorerCommand = CoCreateInstance(&class, None, CLSCTX_LOCAL_SERVER).ok()?;
        is_blip(&text(command.GetTitle(files))).then_some(command)
    })?;
    // Its people and devices, with "" where the list has a line.
    let mut inside: Vec<(String, IExplorerCommand)> = Vec::new();
    if let Ok(list) = command.EnumSubCommands() {
        let mut next = [None];
        while inside.len() < 64 && list.Next(&mut next, None).is_ok() {
            let Some(entry) = next[0].take() else { break };
            let line = entry
                .GetFlags()
                .is_ok_and(|flags| flags & ECF_ISSEPARATOR.0 as u32 != 0);
            let title = text(entry.GetTitle(files));
            let off = entry
                .GetState(files, true)
                .is_ok_and(|state| state & (ECS_HIDDEN.0 | ECS_DISABLED.0) as u32 != 0);
            if line || !(title.is_empty() || off) {
                inside.push((if line { String::new() } else { title }, entry));
            }
        }
    }
    let picked = match choice {
        Some(choice) => &inside.iter().find(|(name, _)| name == choice)?.1,
        None if inside.is_empty() => &command,
        None => {
            return Some(Sent::Choose(
                inside.into_iter().map(|(name, _)| name).collect(),
            ))
        }
    };
    Some(if picked.Invoke(files, None).is_ok() {
        Sent::Done
    } else {
        Sent::Missing
    })
}

unsafe fn send(paths: &[String], choice: Option<&str>) -> windows::core::Result<Sent> {
    let files = items(paths)?;
    if let Some(sent) = by_command(&files, choice) {
        return Ok(sent);
    }
    let menu: IContextMenu = files.BindToHandler(None, &BHID_SFUIObject)?;
    let popup = CreatePopupMenu()?;
    menu.QueryContextMenu(popup, 0, FIRST, 0x7fff, CMF_NORMAL)
        .ok()?;
    let sent = (|| {
        let Some((at, _)) = labels(popup).into_iter().find(|(_, text)| is_blip(text)) else {
            return Sent::Missing;
        };
        let list = GetSubMenu(popup, at);
        let id = if list.is_invalid() {
            GetMenuItemID(popup, at)
        } else {
            fill(&menu, list, at);
            let inside: Vec<_> = labels(list)
                .into_iter()
                .map(|(at, text)| (at, tidy(&text)))
                .collect();
            let picked = match choice {
                Some(choice) => inside.iter().find(|(_, text)| text == choice),
                None if inside.len() == 1 => inside.first(),
                None => return Sent::Choose(inside.into_iter().map(|(_, text)| text).collect()),
            };
            let Some((at, _)) = picked else {
                return Sent::Missing;
            };
            GetMenuItemID(list, *at)
        };
        if id != u32::MAX && id >= FIRST && choose(&menu, id) {
            Sent::Done
        } else {
            Sent::Missing
        }
    })();
    let _ = DestroyMenu(popup);
    Ok(sent)
}

pub(crate) fn send_with_blip(paths: &[String], choice: Option<&str>) -> Sent {
    with_com(|| unsafe { send(paths, choice) }).unwrap_or(Sent::Missing)
}

/// Some entries do their work a moment later, from this process's messages.
pub(crate) fn let_menu_finish() {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(4);
    let mut message = MSG::default();
    while std::time::Instant::now() < until {
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}
