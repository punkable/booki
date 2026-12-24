//! WebView2's file-drop interceptor discards browser links. Accept both OLE
//! formats in the dock, retaining Explorer targeting and physical coordinates.
//! The notch gets the same target: the dock is tucked away most of the time,
//! so a link dragged onto the notch reveals the dock and lands there.
use std::cell::Cell;
use tauri::{Emitter, Manager};
use windows::core::{implement, w, Ref, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, CF_HDROP,
    CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::EnumChildWindows;

#[derive(Clone, serde::Serialize)]
struct Position {
    x: i32,
    y: i32,
}
#[derive(Clone, serde::Serialize)]
struct LinkPayload {
    url: String,
    position: Position,
}
#[derive(Clone, serde::Serialize)]
struct Payload {
    position: Position,
    paths: Vec<String>,
}

/// The same target for the bar that Rust draws, which has no page under it.
/// `notch` is the window of the notch, when it is that one.
pub(crate) fn target(app: &tauri::AppHandle, notch: Option<isize>) -> IDropTarget {
    Target {
        app: app.clone(),
        valid: Cell::new(false),
        bar: notch.is_none(),
        notch,
    }
    .into()
}

/// Call on the WebView's apartment thread after its child windows exist.
/// `host` is the window whose WebView children get the target; events go out
/// with positions in the dock's client area.
pub fn install(host: isize, app: tauri::AppHandle) {
    unsafe extern "system" fn visit(child: HWND, data: LPARAM) -> BOOL {
        let app = &*(data.0 as *const tauri::AppHandle);
        let target: IDropTarget = Target {
            app: app.clone(),
            valid: Cell::new(false),
            bar: false,
            notch: None,
        }
        .into();
        // Match wry's interception: the original target must be revoked first.
        if RevokeDragDrop(child).is_ok() {
            if let Err(error) = RegisterDragDrop(child, &target) {
                log::warn!("link drop registration: {error}");
            }
        }
        true.into()
    }
    unsafe {
        let _ = EnumChildWindows(
            Some(HWND(host as _)),
            Some(visit),
            LPARAM(&app as *const _ as isize),
        );
    }
}

#[implement(IDropTarget)]
struct Target {
    app: tauri::AppHandle,
    valid: Cell<bool>,
    /// It is the bar's, which steps in for the page.
    bar: bool,
    /// It is the notch's: its page steps in as soon as it is there.
    notch: Option<isize>,
}
impl Target {
    /// The dock's page hears it, even if it has to be made first.
    fn tell(&self, event: &str, what: impl serde::Serialize) {
        if let Ok(what) = serde_json::to_value(what) {
            crate::page::tell(&self.app, "dock", event, what);
        }
    }

    fn over_bar(&self, over: Option<Vec<String>>) {
        if self.bar {
            crate::bar::files_over(over);
        }
    }

    fn position(&self, point: &POINTL) -> Position {
        let mut point = POINT {
            x: point.x,
            y: point.y,
        };
        let dock = self.app.get_webview_window("dock");
        if let Some(root) = dock.and_then(|dock| dock.hwnd().ok()) {
            let _ = unsafe { ScreenToClient(HWND(root.0), &mut point) };
        }
        Position {
            x: point.x,
            y: point.y,
        }
    }
    /// What to answer, of what the other side offers: the Start menu lets its
    /// apps be linked and nothing else.
    fn taken(offered: DROPEFFECT) -> DROPEFFECT {
        [DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE]
            .into_iter()
            .find(|one| offered.0 & one.0 != 0)
            .unwrap_or(DROPEFFECT_COPY)
    }

    fn things(data: &IDataObject) -> Vec<String> {
        let files = Self::files(data);
        if files.is_empty() {
            unsafe { super::shell_things(data) }
        } else {
            files
        }
    }

    fn files(data: &IDataObject) -> Vec<String> {
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        unsafe {
            let Ok(mut medium) = data.GetData(&format) else {
                return Vec::new();
            };
            let drop = HDROP(medium.u.hGlobal.0);
            let count = DragQueryFileW(drop, u32::MAX, None);
            if count > 256 {
                ReleaseStgMedium(&mut medium);
                return Vec::new();
            }
            let mut paths = Vec::new();
            for i in 0..count {
                let len = DragQueryFileW(drop, i, None) as usize;
                if len > 32767 {
                    continue;
                }
                let mut buffer = vec![0; len + 1];
                DragQueryFileW(drop, i, Some(&mut buffer));
                paths.push(String::from_utf16_lossy(&buffer[..len]));
            }
            ReleaseStgMedium(&mut medium);
            paths
        }
    }
    fn link(data: &IDataObject) -> Option<String> {
        unsafe {
            for format_id in [
                RegisterClipboardFormatW(w!("UniformResourceLocatorW")) as u16,
                CF_UNICODETEXT.0,
            ] {
                let format = FORMATETC {
                    cfFormat: format_id,
                    ptd: std::ptr::null_mut(),
                    dwAspect: DVASPECT_CONTENT.0,
                    lindex: -1,
                    tymed: TYMED_HGLOBAL.0 as u32,
                };
                let Ok(mut medium) = data.GetData(&format) else {
                    continue;
                };
                let size = GlobalSize(medium.u.hGlobal);
                let pointer = if size <= 32768 {
                    GlobalLock(medium.u.hGlobal)
                } else {
                    std::ptr::null_mut()
                };
                let value = if !pointer.is_null() {
                    let units = std::slice::from_raw_parts(pointer.cast::<u16>(), size / 2);
                    let end = units.iter().position(|v| *v == 0).unwrap_or(units.len());
                    let value = String::from_utf16_lossy(&units[..end]);
                    let _ = GlobalUnlock(medium.u.hGlobal);
                    Some(value)
                } else {
                    None
                };
                ReleaseStgMedium(&mut medium);
                if let Some(value) = value {
                    let value = value.trim();
                    if value.len() <= 8192
                        && (value.starts_with("https://") || value.starts_with("http://"))
                    {
                        return Some(value.to_string());
                    }
                }
            }
        }
        None
    }
}
#[allow(non_snake_case)]
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let paths = data.as_ref().map(Target::things).unwrap_or_default();
        let link = || {
            data.as_ref()
                .is_some_and(|data| Target::link(data).is_some())
        };
        let valid = !paths.is_empty() || link();
        let valid = valid && !(self.notch.is_some() && crate::bar::own_drag());
        self.valid.set(valid);
        unsafe {
            *effect = if valid {
                Target::taken(*effect)
            } else {
                DROPEFFECT_NONE
            };
        }
        if let Some(notch) = self.notch.filter(|_| valid) {
            crate::bar::files_over_notch(notch, true);
            return Ok(());
        }
        if self.bar {
            self.over_bar(valid.then_some(paths));
        } else if valid {
            self.tell(
                "tauri://drag-enter",
                Payload {
                    position: self.position(point),
                    paths: Vec::new(),
                },
            );
        }
        Ok(())
    }
    fn DragOver(
        &self,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        unsafe {
            *effect = if self.valid.get() {
                Target::taken(*effect)
            } else {
                DROPEFFECT_NONE
            };
        }
        if self.valid.get() && self.notch.is_none() && !self.bar {
            let _ = self.app.emit(
                "tauri://drag-over",
                Payload {
                    position: self.position(point),
                    paths: Vec::new(),
                },
            );
        }
        Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> {
        self.valid.set(false);
        self.over_bar(None);
        if let Some(notch) = self.notch {
            crate::bar::files_over_notch(notch, false);
        } else if !self.bar {
            let _ = self.app.emit("tauri://drag-leave", ());
        }
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.valid.set(false);
        self.over_bar(None);
        if let Some(notch) = self.notch {
            crate::bar::files_over_notch(notch, false);
        }
        let taken = Target::taken(unsafe { *effect });
        unsafe {
            *effect = DROPEFFECT_NONE;
        }
        if let Some(data) = data.as_ref() {
            let paths = Target::things(data);
            if self.notch.is_some() && !paths.is_empty() {
                let app = self.app.clone();
                if Target::files(data).is_empty() {
                    // An app is no file to be kept at hand: it goes on the dock.
                    std::thread::spawn(move || {
                        for path in paths {
                            crate::bar::pin_from_menu(&app, path, None);
                        }
                    });
                } else {
                    tauri::async_runtime::spawn(crate::file_tray::tray_add(app, paths));
                }
                unsafe {
                    *effect = taken;
                }
            } else if self.bar {
                let link = Target::link(data).filter(|_| paths.is_empty());
                crate::bar::dropped(paths, link);
                unsafe {
                    *effect = taken;
                }
            } else if !paths.is_empty() {
                self.tell(
                    "tauri://drag-drop",
                    Payload {
                        position: self.position(point),
                        paths,
                    },
                );
                unsafe {
                    *effect = taken;
                }
            } else if let Some(url) = Target::link(data) {
                let _ = self.app.emit("tauri://drag-leave", ());
                // Where it landed: on the Collector card it starts at once.
                self.tell(
                    "booki://link-drop",
                    LinkPayload {
                        url,
                        position: self.position(point),
                    },
                );
                unsafe {
                    *effect = taken;
                }
            }
        }
        Ok(())
    }
}
