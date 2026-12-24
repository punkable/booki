//! Connect or disconnect paired Bluetooth headphones and speakers. Windows'
//! Bluetooth audio driver takes the order through the audio device itself, the
//! same way its own quick settings do.
use super::airpods::paired_name;
use super::audio::AudioRuntime;
use crate::connectivity::{address_in, AudioDevice};
use std::time::{Duration, Instant};
use windows::core::PWSTR;
use windows::Win32::Media::Audio::{
    eRender, IDeviceTopology, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE,
    DEVICE_STATE_ACTIVE, DEVICE_STATE_UNPLUGGED,
};
use windows::Win32::Media::KernelStreaming::{
    IKsControl, KSPROPSETID_BtAudio, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0,
    KSPROPERTY_ONESHOT_DISCONNECT, KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_TYPE_GET,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

/// How long headphones may take to answer.
const PATIENCE: Duration = Duration::from_secs(10);

unsafe fn text(id: PWSTR) -> String {
    let text = id.to_string().unwrap_or_default();
    CoTaskMemFree(Some(id.0 as _));
    text
}

struct Way {
    address: String,
    connected: bool,
    /// The Bluetooth side of the endpoint, which takes the orders.
    device: IMMDevice,
}

/// A pair of headphones has one way per profile: music and calls.
unsafe fn ways() -> windows::core::Result<Vec<Way>> {
    let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let states = DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0);
    let endpoints = all.EnumAudioEndpoints(eRender, states)?;
    let mut found = Vec::new();
    for index in 0..endpoints.GetCount()? {
        let way = || -> windows::core::Result<Option<Way>> {
            let endpoint = endpoints.Item(index)?;
            let topology: IDeviceTopology = endpoint.Activate(CLSCTX_ALL, None)?;
            let id = text(topology.GetConnector(0)?.GetDeviceIdConnectedTo()?);
            let Some(address) = address_in(&id) else {
                return Ok(None);
            };
            let id = windows::core::HSTRING::from(id);
            Ok(Some(Way {
                address,
                connected: endpoint.GetState()? == DEVICE_STATE_ACTIVE,
                device: all.GetDevice(&id)?,
            }))
        };
        found.extend(way().ok().flatten());
    }
    Ok(found)
}

pub(crate) fn audio_devices() -> Vec<AudioDevice> {
    let _runtime = AudioRuntime::new();
    let mut devices: Vec<AudioDevice> = Vec::new();
    for way in unsafe { ways() }.unwrap_or_default() {
        match devices.iter_mut().find(|d| d.address == way.address) {
            Some(device) => device.connected |= way.connected,
            None => devices.extend(paired_name(&way.address).map(|name| AudioDevice {
                name,
                address: way.address,
                connected: way.connected,
            })),
        }
    }
    devices.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.cmp(&b.name)));
    devices
}

unsafe fn order(device: &IMMDevice, connect: bool) -> windows::core::Result<()> {
    let control: IKsControl = device.Activate(CLSCTX_ALL, None)?;
    let id = if connect {
        KSPROPERTY_ONESHOT_RECONNECT
    } else {
        KSPROPERTY_ONESHOT_DISCONNECT
    };
    let property = KSIDENTIFIER {
        Anonymous: KSIDENTIFIER_0 {
            Anonymous: KSIDENTIFIER_0_0 {
                Set: KSPROPSETID_BtAudio,
                Id: id.0 as u32,
                Flags: KSPROPERTY_TYPE_GET,
            },
        },
    };
    let mut returned = 0;
    control.KsProperty(
        &property,
        std::mem::size_of::<KSIDENTIFIER>() as u32,
        std::ptr::null_mut(),
        0,
        &mut returned,
    )
}

/// True once the device is as asked. False when it did not answer: off, in its
/// case or out of reach.
pub(crate) fn audio_connect(address: &str, connect: bool) -> bool {
    let _runtime = AudioRuntime::new();
    let mine = || {
        unsafe { ways() }
            .unwrap_or_default()
            .into_iter()
            .filter(|way| way.address == address)
            .collect::<Vec<_>>()
    };
    let asked = mine()
        .iter()
        .filter(|way| unsafe { order(&way.device, connect) }.is_ok())
        .count();
    let started = Instant::now();
    while asked > 0 && started.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(400));
        if mine().iter().any(|way| way.connected) == connect {
            return true;
        }
    }
    false
}
