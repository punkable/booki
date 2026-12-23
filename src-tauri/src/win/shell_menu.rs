//! One entry of the menu Explorer shows for a file: found by its name and
//! chosen, as a right-click would. Runs in a process of its own (partners.rs).
use super::shell::{wide, with_com};
use crate::partners::{is_blip, Sent};
use windows::core::{Interface, PCSTR, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_SFUIObject, IContextMenu, IContextMenu2, IContextMenu3, SHCreateShellItemArrayFromIDLists,
    SHParseDisplayName, CMF_NORMAL, CMINVOKECOMMANDINFO,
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

unsafe fn send(paths: &[String], choice: Option<&str>) -> windows::core::Result<Sent> {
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
    let menu: IContextMenu = array?.BindToHandler(None, &BHID_SFUIObject)?;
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
