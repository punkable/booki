//! The browser under a Booki window.
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows::core::Interface;

/// Ask the page of `window` to let go of what it can make again, or to work as
/// usual. An older WebView2 does not know how, and stays as it is.
pub(crate) fn rest_webview(window: &WebviewWindow, rest: bool) {
    let level = if rest {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    let _ = window.with_webview(move |webview| unsafe {
        let asked = webview
            .controller()
            .CoreWebView2()
            .and_then(|page| page.cast::<ICoreWebView2_19>())
            .and_then(|page| page.SetMemoryUsageTargetLevel(level));
        if let Err(error) = asked {
            log::debug!("webview memory level: {error}");
        }
    });
}
