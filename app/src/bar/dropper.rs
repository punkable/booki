//! Any colour of the screen: the next click takes the one it is on.
use crate::colour::Rgb;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC, CLR_INVALID};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The picked point goes from the window to the thread in this message.
const PICKED: u32 = WM_APP + 1;

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let ends = match kind {
        WM_LBUTTONDOWN => Some(1),
        WM_RBUTTONDOWN => Some(0),
        WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => Some(0),
        // Another window was chosen some other way.
        WM_ACTIVATE if w.0 & 0xffff == 0 => Some(0),
        _ => None,
    };
    let Some(picks) = ends else {
        return DefWindowProcW(window, kind, w, l);
    };
    let _ = PostMessageW(Some(window), PICKED, WPARAM(picks), LPARAM(0));
    LRESULT(0)
}

/// Wait for a click on a thread of its own, over everything and unseen.
pub(super) fn pick(then: impl FnOnce(Rgb) + Send + 'static) {
    std::thread::spawn(move || match unsafe { wait() } {
        Ok(Some(colour)) => then(colour),
        Ok(None) => {}
        Err(error) => log::warn!("No colour could be taken from the screen: {error}"),
    });
}

unsafe fn wait() -> windows::core::Result<Option<Rgb>> {
    let instance = GetModuleHandleW(None)?;
    let class = WNDCLASSW {
        lpfnWndProc: Some(message),
        hInstance: instance.into(),
        hCursor: LoadCursorW(None, IDC_CROSS)?,
        lpszClassName: w!("BookiDropper"),
        ..Default::default()
    };
    RegisterClassW(&class);
    let window = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        w!("BookiDropper"),
        w!("Booki"),
        WS_POPUP,
        GetSystemMetrics(SM_XVIRTUALSCREEN),
        GetSystemMetrics(SM_YVIRTUALSCREEN),
        GetSystemMetrics(SM_CXVIRTUALSCREEN),
        GetSystemMetrics(SM_CYVIRTUALSCREEN),
        None,
        None,
        Some(instance.into()),
        None,
    )?;
    // Almost nothing: it is only there to take the click.
    SetLayeredWindowAttributes(window, COLORREF(0), 1, LWA_ALPHA)?;
    let _ = ShowWindow(window, SW_SHOW);
    let _ = SetForegroundWindow(window);
    let mut message = MSG::default();
    let mut picks = false;
    while GetMessageW(&mut message, None, 0, 0).as_bool() {
        if message.message == PICKED {
            picks = message.wParam.0 == 1;
            break;
        }
        let _ = TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    let mut at = POINT::default();
    let _ = GetCursorPos(&mut at);
    let _ = DestroyWindow(window);
    if !picks {
        return Ok(None);
    }
    // Once it is gone from the screen.
    std::thread::sleep(std::time::Duration::from_millis(60));
    let screen = GetDC(None);
    let colour = GetPixel(screen, at.x, at.y);
    ReleaseDC(None, screen);
    if colour.0 == CLR_INVALID {
        return Ok(None);
    }
    let [r, g, b, _] = colour.0.to_le_bytes();
    Ok(Some([r, g, b]))
}
