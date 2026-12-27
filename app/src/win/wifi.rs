//! The Wi-Fi connection, from Windows' own services. They say when a network
//! comes or goes, so nothing has to run `netsh` over and over. The network's
//! name is asked the way that needs no location permission: asking the WLAN
//! service for it (`WlanQueryInterface`) makes Windows 11 show a prompt.
use crate::connectivity::WifiStatus;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    wlan_interface_state_connected, WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory,
    WlanOpenHandle, WlanRegisterNotification, L2_NOTIFICATION_DATA, WLAN_INTERFACE_INFO,
    WLAN_INTERFACE_INFO_LIST, WLAN_NOTIFICATION_SOURCE_ACM,
};

static CHANGED: OnceLock<fn()> = OnceLock::new();
/// The open connection to the service. Opened again when it is lost, or was not
/// there yet: the service can start after Booki, or be restarted.
static SERVICE: Mutex<Option<isize>> = Mutex::new(None);

unsafe extern "system" fn announced(_: *mut L2_NOTIFICATION_DATA, _: *mut c_void) {
    if let Some(changed) = CHANGED.get() {
        changed();
    }
}

fn open() -> Option<HANDLE> {
    let (mut version, mut handle) = (0u32, HANDLE::default());
    if unsafe { WlanOpenHandle(2, None, &mut version, &mut handle) } != ERROR_SUCCESS.0 {
        return None;
    }
    let result = unsafe {
        WlanRegisterNotification(
            handle,
            WLAN_NOTIFICATION_SOURCE_ACM,
            true,
            Some(announced),
            None,
            None,
            None,
        )
    };
    if result != ERROR_SUCCESS.0 {
        log::debug!("Wi-Fi changes are not announced ({result})");
    }
    Some(handle)
}

/// What Windows gives back and wants freed.
struct Owned<T>(*mut T);
impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WlanFreeMemory(self.0 as *const c_void) };
        }
    }
}

/// Whether there is an adapter, and whether one is connected.
fn adapters() -> Option<(bool, bool)> {
    let mut service = SERVICE.lock().unwrap_or_else(|e| e.into_inner());
    let handle = match *service {
        Some(raw) => HANDLE(raw as *mut c_void),
        None => {
            let handle = open()?;
            *service = Some(handle.0 as isize);
            handle
        }
    };
    let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    let result = unsafe { WlanEnumInterfaces(handle, None, &mut list) };
    let list = Owned(list);
    if result != ERROR_SUCCESS.0 || list.0.is_null() {
        unsafe { WlanCloseHandle(handle, None) };
        *service = None;
        return None;
    }
    let found = unsafe {
        std::slice::from_raw_parts(
            std::ptr::addr_of!((*list.0).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>(),
            (*list.0).dwNumberOfItems as usize,
        )
    };
    Some((
        !found.is_empty(),
        found
            .iter()
            .any(|adapter| adapter.isState == wlan_interface_state_connected),
    ))
}

pub(crate) fn wifi_status() -> WifiStatus {
    let Some((adapter, connected)) = adapters() else {
        return WifiStatus::default();
    };
    let (ssid, signal) = if connected {
        network().unwrap_or_default()
    } else {
        Default::default()
    };
    WifiStatus {
        adapter,
        connected,
        ssid,
        signal,
    }
}

/// The name and signal (in steps of 20 %) of the Wi-Fi network in use.
fn network() -> Option<(String, u8)> {
    let _runtime = super::MediaRuntime::new();
    let profiles = NetworkInformation::GetConnectionProfiles().ok()?;
    let profile = profiles.into_iter().find(|profile| {
        profile.IsWlanConnectionProfile().unwrap_or(false)
            && profile
                .GetNetworkConnectivityLevel()
                .is_ok_and(|level| level != NetworkConnectivityLevel::None)
    })?;
    let name = profile
        .WlanConnectionProfileDetails()
        .and_then(|details| details.GetConnectedSsid())
        .ok()
        .filter(|name| !name.is_empty())
        .or_else(|| profile.ProfileName().ok())?;
    let bars = profile
        .GetSignalBars()
        .and_then(|bars| bars.Value())
        .unwrap_or(0);
    Some((name.to_string(), bars.min(5) * 20))
}

/// Call `changed` when a network is joined or left.
pub(crate) fn watch_wifi(changed: fn()) {
    let _ = CHANGED.set(changed);
}
