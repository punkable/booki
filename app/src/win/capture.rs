//! Windows' record of which apps use the microphone and the camera
//! (Settings > Privacy keeps it under CapabilityAccessManager).
use super::{file_description, packaged_apps};
use crate::capture_use::{in_use, path_of_key, CaptureUse};
use std::collections::HashMap;
use std::sync::OnceLock;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_SUCCESS, FILETIME};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegNotifyChangeKeyValue, RegOpenKeyExW, RegQueryValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
};
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64};

const STORE: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(super) struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

impl Key {
    pub(super) fn open(parent: HKEY, path: &str) -> Option<Self> {
        let mut key = HKEY::default();
        let path = wide(path);
        let result =
            unsafe { RegOpenKeyExW(parent, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) };
        (result == ERROR_SUCCESS).then_some(Self(key))
    }

    pub(super) fn child(&self, name: &str) -> Option<Self> {
        Self::open(self.0, name)
    }

    pub(super) fn children(&self) -> Vec<String> {
        let mut out = Vec::new();
        // A key name has at most 255 characters.
        let mut name = [0u16; 256];
        for index in 0.. {
            let mut len = name.len() as u32;
            let result = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if result != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        out
    }

    pub(super) fn text(&self, name: &str) -> Option<String> {
        let name = wide(name);
        // The longest is a path.
        let mut data = [0u16; 1024];
        let mut len = std::mem::size_of_val(&data) as u32;
        let result = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(name.as_ptr()),
                None,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut len),
            )
        };
        let text = String::from_utf16_lossy(&data[..(len as usize / 2).min(data.len())]);
        let text = text.trim_end_matches('\0').trim();
        (result == ERROR_SUCCESS && !text.is_empty()).then(|| text.to_string())
    }

    fn number(&self, name: &str) -> u64 {
        let name = wide(name);
        let mut data = [0u8; 8];
        let mut len = data.len() as u32;
        let result = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(name.as_ptr()),
                None,
                None,
                Some(data.as_mut_ptr()),
                Some(&mut len),
            )
        };
        if result == ERROR_SUCCESS && len == 8 {
            u64::from_le_bytes(data)
        } else {
            0
        }
    }
}

fn booted() -> u64 {
    let FILETIME {
        dwLowDateTime: low,
        dwHighDateTime: high,
    } = unsafe { GetSystemTimeAsFileTime() };
    let now = (u64::from(high) << 32) | u64::from(low);
    now.saturating_sub(unsafe { GetTickCount64() } * 10_000)
}

/// The name people know a Store app by, from its package family.
fn packaged_name(family: &str) -> String {
    static NAMES: OnceLock<HashMap<String, String>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        packaged_apps()
            .into_iter()
            .filter_map(|(name, path)| {
                let id = path.rsplit('\\').next()?;
                Some((id.split('!').next()?.to_lowercase(), name))
            })
            .collect()
    });
    names
        .get(&family.to_lowercase())
        .cloned()
        .unwrap_or_else(|| {
            // "Microsoft.WindowsCamera_8wekyb3d8bbwe" → "WindowsCamera"
            let short = family.split('_').next().unwrap_or(family);
            short.rsplit('.').next().unwrap_or(short).to_string()
        })
}

fn program_name(path: &str) -> String {
    file_description(path).unwrap_or_else(|| {
        let file = path.rsplit('\\').next().unwrap_or(path);
        file.strip_suffix(".exe").unwrap_or(file).to_string()
    })
}

fn users(store: &Key, capability: &str) -> Vec<String> {
    let booted = booted();
    let active = |key: &Key| {
        in_use(
            key.number("LastUsedTimeStart"),
            key.number("LastUsedTimeStop"),
            booted,
        )
    };
    let Some(root) = Key::open(store.0, capability) else {
        return Vec::new();
    };
    let own = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut out: Vec<String> = root
        .children()
        .into_iter()
        .filter(|name| name != "NonPackaged")
        .filter(|name| Key::open(root.0, name).is_some_and(|key| active(&key)))
        .map(|family| packaged_name(&family))
        .collect();
    if let Some(programs) = Key::open(root.0, "NonPackaged") {
        for name in programs.children() {
            if Key::open(programs.0, &name).is_some_and(|key| active(&key)) {
                let path = path_of_key(&name);
                if path.to_lowercase() != own {
                    out.push(program_name(&path));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Whether this program, or one of its own folder, has the microphone now.
pub(crate) fn listens(path: &str) -> bool {
    let folder = |path: &str| {
        let path = path.to_lowercase();
        path.rfind('\\').map(|at| path[..at].to_string())
    };
    let Some(own) = folder(path) else {
        return false;
    };
    let booted = booted();
    let active = |key: &Key| {
        let at = |name| key.number(name);
        in_use(at("LastUsedTimeStart"), at("LastUsedTimeStop"), booted)
    };
    let Some(root) = Key::open(HKEY_CURRENT_USER, &format!("{STORE}\\microphone")) else {
        return false;
    };
    // `WindowsApps\Name_1.2_x64__hash` is the family "Name_hash" here.
    let store = crate::programs::package_folder(path).map(|(name, hash)| format!("{name}_{hash}"));
    if let Some(family) = store {
        let mut all = root.children().into_iter();
        let one = all.find(|name| name.to_lowercase() == family);
        return one.is_some_and(|name| Key::open(root.0, &name).is_some_and(|key| active(&key)));
    }
    let Some(programs) = Key::open(root.0, "NonPackaged") else {
        return false;
    };
    let mut all = programs.children().into_iter();
    all.any(|name| {
        folder(&path_of_key(&name)).is_some_and(|other| other == own)
            && Key::open(programs.0, &name).is_some_and(|key| active(&key))
    })
}

pub(crate) struct Watch(Key);

impl Watch {
    pub(crate) fn open() -> Option<Self> {
        Key::open(HKEY_CURRENT_USER, STORE).map(Self)
    }

    pub(crate) fn read(&self) -> CaptureUse {
        CaptureUse {
            microphone: users(&self.0, "microphone"),
            camera: users(&self.0, "webcam"),
        }
    }

    /// Sleeps until Windows writes something below the store.
    pub(crate) fn wait(&self) {
        let result = unsafe {
            RegNotifyChangeKeyValue(
                self.0 .0,
                true,
                REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET,
                None,
                false,
            )
        };
        if result != ERROR_SUCCESS {
            // Never spin if Windows refuses to wait.
            std::thread::sleep(std::time::Duration::from_secs(10));
        }
    }
}
