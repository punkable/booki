//! The open windows and what is in front, for the pages.
use super::*;
/// Windows currently flashing for attention (taskbar HSHELL_FLASH).
pub(crate) fn attention_windows() -> Vec<i64> {
    #[cfg(windows)]
    {
        win::system_events::attention_windows()
            .into_iter()
            .map(|hwnd| hwnd as i64)
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// The user clicked the tile of these windows: stop showing them as waiting.
pub(crate) fn dismiss_attention(hwnds: Vec<i64>) {
    #[cfg(windows)]
    {
        let hwnds: Vec<isize> = hwnds.into_iter().map(|hwnd| hwnd as isize).collect();
        win::system_events::dismiss_attention(&hwnds);
    }
    #[cfg(not(windows))]
    {
        let _ = hwnds;
    }
}
