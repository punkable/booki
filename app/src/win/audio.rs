//! The volume, of the PC and of each app.
use super::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};

pub(crate) struct AudioRuntime(bool);

impl AudioRuntime {
    pub(crate) fn new() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() })
    }
}

impl Drop for AudioRuntime {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

/// Default render endpoint. The caller keeps AudioRuntime alive through the operation.
pub(crate) fn endpoint_volume() -> Result<IAudioEndpointVolume, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| e.to_string())?;
        device
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            .map_err(|e| e.to_string())
    }
}

/// What sounds now is something that is worn, as Windows describes it.
pub(crate) fn headphones_on() -> bool {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{Headphones, Headset};
    use windows::Win32::System::Com::STGM_READ;
    /// PKEY_AudioEndpoint_FormFactor.
    const SHAPE: PROPERTYKEY = PROPERTYKEY {
        fmtid: windows::core::GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
        pid: 0,
    };
    let _runtime = AudioRuntime::new();
    let shape = || unsafe {
        let all: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = all.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let told = device.OpenPropertyStore(STGM_READ).ok()?;
        u32::try_from(&told.GetValue(&SHAPE).ok()?).ok()
    };
    shape().is_some_and(|shape| [Headphones.0 as u32, Headset.0 as u32].contains(&shape))
}

/// Master volume as (percent 0–100, muted).
pub(crate) fn volume_get() -> Result<(u32, bool), String> {
    let _runtime = AudioRuntime::new();
    unsafe {
        let vol = endpoint_volume()?;
        let level = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        Ok(((level * 100.0).round() as u32, muted))
    }
}

pub(crate) fn volume_set(pct: u32) -> Result<(), String> {
    let _runtime = AudioRuntime::new();
    unsafe {
        let vol = endpoint_volume()?;
        vol.SetMasterVolumeLevelScalar(pct.min(100) as f32 / 100.0, std::ptr::null())
            .map_err(|e| e.to_string())?;
        // Nudging the volume up while muted should be audible right away.
        if pct > 0 {
            let _ = vol.SetMute(false, std::ptr::null());
        }
        Ok(())
    }
}

/// Mixer edits keep the requested mute state throughout a level change.
/// The ordinary wheel command still unmutes, like Windows' volume keys.
pub(crate) fn volume_set_state(pct: u32, muted: bool) -> Result<(), String> {
    let _runtime = AudioRuntime::new();
    unsafe {
        let volume = endpoint_volume()?;
        if muted {
            volume
                .SetMute(true, std::ptr::null())
                .map_err(|e| e.to_string())?;
        }
        volume
            .SetMasterVolumeLevelScalar(pct.min(100) as f32 / 100.0, std::ptr::null())
            .map_err(|e| e.to_string())?;
        if !muted {
            volume
                .SetMute(false, std::ptr::null())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// Core Audio sessions on the default output. The instance identifier (not
/// just the PID) distinguishes multiple sessions owned by the same app.
pub(crate) fn app_volumes() -> Result<Vec<super::AppVolume>, String> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{IAudioSessionControl2, ISimpleAudioVolume};
    let _runtime = AudioRuntime::new();
    unsafe {
        let sessions = audio_sessions()?;
        let mut result = Vec::new();
        for i in 0..sessions.GetCount().map_err(|e| e.to_string())?.min(256) {
            let Ok(session) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(control) = session.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(volume) = session.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let pid = control.GetProcessId().unwrap_or(0);
            let Ok(id) = control.GetSessionInstanceIdentifier() else {
                continue;
            };
            let key = id.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
            if key.is_empty() {
                continue;
            }
            let path = process_image_path(pid).unwrap_or_default();
            // The name people know: the session's own, else the program's
            // description (what Task Manager shows), else its file name. Many
            // Chromium browsers ship as chrome.exe, so the file name alone
            // called Helium or Brave "chrome".
            let session_name = control
                .GetDisplayName()
                .ok()
                .map(|n| {
                    let text = n.to_string().unwrap_or_default();
                    windows::Win32::System::Com::CoTaskMemFree(Some(n.0.cast()));
                    text
                })
                .filter(|n| !n.is_empty() && !n.starts_with('@'));
            let name = session_name
                .or_else(|| file_description(&path))
                .or_else(|| {
                    std::path::Path::new(&path)
                        .file_stem()
                        .map(|n| n.to_string_lossy().into_owned())
                })
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| {
                    if pid == 0 {
                        "Windows".into()
                    } else {
                        format!("PID {pid}")
                    }
                });
            result.push(super::AppVolume {
                id: key,
                name,
                path,
                percent: (volume.GetMasterVolume().unwrap_or(0.0) * 100.0).round() as u32,
                muted: volume.GetMute().map(|v| v.as_bool()).unwrap_or(false),
            });
        }
        result.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(result)
    }
}

pub(crate) unsafe fn audio_sessions(
) -> Result<windows::Win32::Media::Audio::IAudioSessionEnumerator, String> {
    use windows::Win32::Media::Audio::IAudioSessionManager2;
    let enumerator: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
    let device = enumerator
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .map_err(|e| e.to_string())?;
    let manager = device
        .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
        .map_err(|e| e.to_string())?;
    manager.GetSessionEnumerator().map_err(|e| e.to_string())
}

pub(crate) fn app_volume_set(id: &str, percent: u32, muted: bool) -> Result<(), String> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{IAudioSessionControl2, ISimpleAudioVolume};
    let _runtime = AudioRuntime::new();
    unsafe {
        let sessions = audio_sessions()?;
        for i in 0..sessions.GetCount().map_err(|e| e.to_string())?.min(256) {
            // One that ends meanwhile is not the one that was asked for.
            let Ok(session) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(control) = session.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(key) = control.GetSessionInstanceIdentifier() else {
                continue;
            };
            let matches = key.to_string().unwrap_or_default() == id;
            windows::Win32::System::Com::CoTaskMemFree(Some(key.0.cast()));
            if !matches {
                continue;
            }
            let volume = session
                .cast::<ISimpleAudioVolume>()
                .map_err(|e| e.to_string())?;
            volume
                .SetMasterVolume(percent.min(100) as f32 / 100.0, std::ptr::null())
                .map_err(|e| e.to_string())?;
            return volume
                .SetMute(muted, std::ptr::null())
                .map_err(|e| e.to_string());
        }
    }
    Err("audio session ended; refresh the mixer".into())
}
