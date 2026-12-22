//! The Wi-Fi connection, from Windows' own WLAN service. It says when a network
//! comes or goes, so nothing has to run `netsh` over and over.
use crate::connectivity::WifiStatus;
use std::ffi::c_void;
use std::sync::OnceLock;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanEnumInterfaces,
    WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, WlanRegisterNotification,
    L2_NOTIFICATION_DATA, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
    WLAN_NOTIFICATION_SOURCE_ACM,
};

/// One connection to the service for as long as Booki runs. None on a PC
/// without it (no Wi-Fi hardware, usually).
fn service() -> Option<HANDLE> {
    static SERVICE: OnceLock<Option<isize>> = OnceLock::new();
    let raw = SERVICE.get_or_init(|| {
        let (mut version, mut handle) = (0u32, HANDLE::default());
        let result = unsafe { WlanOpenHandle(2, None, &mut version, &mut handle) };
        (result == ERROR_SUCCESS.0).then_some(handle.0 as isize)
    });
    raw.map(|raw| HANDLE(raw as *mut c_void))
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

pub(crate) fn wifi_status() -> WifiStatus {
    let mut status = WifiStatus::default();
    let Some(service) = service() else {
        return status;
    };
    let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    if unsafe { WlanEnumInterfaces(service, None, &mut list) } != ERROR_SUCCESS.0 || list.is_null()
    {
        return status;
    }
    let list = Owned(list);
    let adapters = unsafe {
        std::slice::from_raw_parts(
            (*list.0).InterfaceInfo.as_ptr(),
            (*list.0).dwNumberOfItems as usize,
        )
    };
    status.adapter = !adapters.is_empty();
    let connected = adapters
        .iter()
        .find(|adapter| adapter.isState == wlan_interface_state_connected);
    if let Some(adapter) = connected {
        status.connected = true;
        let (mut size, mut data) = (0u32, std::ptr::null_mut::<c_void>());
        let result = unsafe {
            WlanQueryInterface(
                service,
                &adapter.InterfaceGuid,
                wlan_intf_opcode_current_connection,
                None,
                &mut size,
                &mut data,
                None,
            )
        };
        let data = Owned(data as *mut WLAN_CONNECTION_ATTRIBUTES);
        if result == ERROR_SUCCESS.0 && !data.0.is_null() {
            let link = unsafe { &(*data.0).wlanAssociationAttributes };
            let name = &link.dot11Ssid;
            let length = (name.uSSIDLength as usize).min(name.ucSSID.len());
            status.ssid = String::from_utf8_lossy(&name.ucSSID[..length]).into_owned();
            status.signal = link.wlanSignalQuality.min(100) as u8;
        } else if let Some((name, signal)) = from_profile() {
            // Without the location permission Windows 11 keeps the network's
            // details to itself; its profile still has the name.
            status.ssid = name;
            status.signal = signal;
        }
    }
    status
}

fn from_profile() -> Option<(String, u8)> {
    let _runtime = super::MediaRuntime::new();
    let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
    if !profile.IsWlanConnectionProfile().ok()? {
        return None;
    }
    let bars = profile
        .GetSignalBars()
        .and_then(|bars| bars.Value())
        .unwrap_or(0);
    Some((profile.ProfileName().ok()?.to_string(), bars.min(5) * 20))
}

/// Call `changed` when a network is joined or left.
pub(crate) fn watch_wifi(changed: fn()) {
    static CHANGED: OnceLock<fn()> = OnceLock::new();
    unsafe extern "system" fn announced(_: *mut L2_NOTIFICATION_DATA, _: *mut c_void) {
        if let Some(changed) = CHANGED.get() {
            changed();
        }
    }
    let Some(service) = service() else {
        return;
    };
    let _ = CHANGED.set(changed);
    let result = unsafe {
        WlanRegisterNotification(
            service,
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
}
