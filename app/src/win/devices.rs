//! Battery levels of connected devices: Bluetooth headsets, earbuds, mice,
//! keyboards and controllers that report one to Windows. This is the same
//! value Settings > Bluetooth & devices shows next to each device. Logitech
//! receivers (win/logitech.rs) and wireless headsets through HeadsetControl
//! join the same list.

use crate::device_battery::{DeviceBattery, Look, Paired};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{Interface, HSTRING};
use windows::Devices::Enumeration::Pnp::{PnpObject, PnpObjectType};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationKind};
use windows::Foundation::IReference;

/// DEVPKEY_Bluetooth_Battery: the battery percentage (a byte).
const BATTERY: &str = "{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2";
/// DEVPKEY_Device_IsConnected: whether the device is connected right now.
const CONNECTED: &str = "{83DA6326-97A6-4088-9453-A1923F573B29} 15";
const NAME: &str = "System.ItemNameDisplay";
/// DEVPKEY_Bluetooth_ClassOfDevice: the Bluetooth class of device (a u32).
const CLASS_OF_DEVICE: &str = "{2BD67D8B-8BEB-48D5-87E0-6CDA3428040A} 10";

/// The kind from a Bluetooth class of device: major class 4 is audio,
/// 5 is a peripheral whose minor bits say keyboard (01) or pointer (10).
pub fn kind_from_class(cod: u32) -> Option<&'static str> {
    match (cod >> 8) & 0x1F {
        4 => Some("headset"),
        5 => match (cod >> 6) & 0x3 {
            1 => Some("keyboard"),
            2 => Some("mouse"),
            _ => match (cod >> 2) & 0xF {
                1 | 2 => Some("gamepad"),
                _ => None,
            },
        },
        _ => None,
    }
}

/// The kind guessed from a device name, when the device does not say.
pub fn kind_from_name(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&[
        "headset",
        "headphone",
        "buds",
        "airpods",
        "earbud",
        "arctis",
        "audífono",
        "auricular",
        "wh-",
        "wf-",
        "jabra",
        "bose",
        "soundcore",
    ]) {
        "headset"
    } else if has(&[
        "keyboard",
        "teclado",
        "keys",
        "mx mechanical",
        "k380",
        "k780",
    ]) {
        "keyboard"
    } else if has(&[
        "mouse",
        "ratón",
        "mx master",
        "mx anywhere",
        "trackball",
        "trackpad",
        "g pro wireless",
        "g502",
        "g305",
    ]) {
        "mouse"
    } else if has(&[
        "controller",
        "gamepad",
        "xbox",
        "dualsense",
        "dualshock",
        "joy-con",
        "mando",
    ]) {
        "gamepad"
    } else {
        "other"
    }
}

/// The kind from what a Bluetooth LE device says that it looks like: 15 is what
/// is handled, 33 and 37 are heard.
pub fn kind_from_look(look: u16) -> Option<&'static str> {
    match (look >> 6, look & 0x3f) {
        (15, 1) => Some("keyboard"),
        (15, 2) => Some("mouse"),
        (15, 3 | 4) => Some("gamepad"),
        (33 | 34 | 37, _) => Some("headset"),
        _ => None,
    }
}

/// Everything paired with this PC over Bluetooth, in either of its two ways,
/// here or not. Windows only tells the battery of some, and only while here.
fn paired() -> windows::core::Result<Vec<Paired>> {
    const CLASSIC: &str = "{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}";
    const LE: &str = "{bb7bb05e-5972-42b5-94fc-76eaa7084d49}";
    const HERE: &str = "System.Devices.Aep.IsConnected";
    const MAJOR: &str = "System.Devices.Aep.Bluetooth.Cod.Major";
    const MINOR: &str = "System.Devices.Aep.Bluetooth.Cod.Minor";
    const LOOKS: &str = "System.Devices.Aep.Bluetooth.Le.Appearance";
    let mut out: Vec<Paired> = Vec::new();
    for way in [CLASSIC, LE] {
        let asks = format!(
            "System.Devices.Aep.ProtocolId:=\"{way}\" AND \
             System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True"
        );
        let wanted: windows_collections::IIterable<HSTRING> = [HERE, MAJOR, MINOR, LOOKS]
            .map(HSTRING::from)
            .to_vec()
            .into();
        let found = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
            &HSTRING::from(asks),
            &wanted,
            DeviceInformationKind::AssociationEndpoint,
        )?
        .join()?;
        for i in 0..found.Size()? {
            let Ok(device) = found.GetAt(i) else { continue };
            let (Ok(name), Ok(props)) = (device.Name(), device.Properties()) else {
                continue;
            };
            let name = own_name(&name.to_string_lossy());
            if name.is_empty() {
                continue;
            }
            let read = |key: &str| props.Lookup(&HSTRING::from(key)).ok();
            let number =
                |key: &str| read(key).and_then(|v| v.cast::<IReference<u16>>().ok()?.Value().ok());
            let connected = read(HERE)
                .and_then(|v| v.cast::<IReference<bool>>().ok()?.Value().ok())
                .unwrap_or(false);
            let class = number(MAJOR).zip(number(MINOR));
            let class = class
                .map(|(major, minor)| u32::from(major & 0x1f) << 8 | u32::from(minor & 0x3f) << 2);
            let kind = class
                .and_then(kind_from_class)
                .or_else(|| number(LOOKS).and_then(kind_from_look))
                .unwrap_or_else(|| kind_from_name(&name));
            match out.iter_mut().find(|one| one.name == name) {
                Some(one) => one.connected |= connected,
                None => out.push(Paired {
                    name,
                    kind,
                    connected,
                }),
            }
        }
    }
    Ok(out)
}

/// Ask every source once. Slow (seconds when nothing answers) and never twice
/// at a time: see `device_battery`.
pub fn device_batteries() -> Look {
    let mut look = Look::default();
    // Listening takes seconds: it goes on while the others are asked.
    let pods = std::thread::spawn(super::airpods::batteries);
    match query() {
        Ok(found) => look.found.extend(found),
        Err(error) => {
            log::debug!("bluetooth batteries: {error}");
            look.silent.push("bluetooth");
        }
    }
    match paired() {
        Ok(all) => look.paired = Some(all),
        Err(error) => log::debug!("paired devices: {error}"),
    }
    match headsetcontrol() {
        Some(found) => look.found.extend(found),
        None => look.silent.push("headsetcontrol"),
    }
    // Two programs at once on a receiver of Logitech steal each other's answers.
    if !crate::kin::logi::batteries(&mut look) {
        super::logitech::batteries(&mut look);
    }
    match pods.join().ok().flatten() {
        Some(found) => look.found.extend(found),
        None => look.silent.push("airpods"),
    }
    look
}

/// Wireless headsets on a USB dongle (SteelSeries Arctis, Logitech G,
/// Corsair, HyperX…) never show up as Bluetooth. When the open-source
/// HeadsetControl tool is installed, Booki asks it, as a separate program,
/// for their battery. Nothing is asked when it is not on the PATH.
/// None when it was not asked or did not answer. It is a program to start, so
/// it is asked every other time.
fn headsetcontrol() -> Option<Vec<DeviceBattery>> {
    static TURN: AtomicBool = AtomicBool::new(false);
    if TURN.fetch_xor(true, Ordering::Relaxed) {
        return None;
    }
    // The copy installed from Settings comes first, then one on the PATH.
    let program = crate::plugins::find("headsetcontrol")
        .and_then(crate::plugins::executable)
        .unwrap_or_else(|| "headsetcontrol".into());
    // A receiver that stops answering must not hold the widget forever.
    let text = crate::plugin_tools::capture(&program, &["-b", "-o", "json"], 10).ok()?;
    Some(parse_headsetcontrol(&text))
}

/// HeadsetControl's JSON: `{"devices": [{"device"|"product": name,
/// "battery": {"status": "BATTERY_AVAILABLE"|"BATTERY_CHARGING"…, "level": n}}]}`.
fn parse_headsetcontrol(text: &str) -> Vec<DeviceBattery> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(devices) = json.get("devices").and_then(|d| d.as_array()) else {
        return Vec::new();
    };
    devices
        .iter()
        .filter_map(|device| {
            let battery = device.get("battery")?;
            let status = battery.get("status")?.as_str()?;
            if !matches!(status, "BATTERY_AVAILABLE" | "BATTERY_CHARGING") {
                return None;
            }
            let level = battery.get("level")?.as_i64()?;
            let name = device
                .get("device")
                .or_else(|| device.get("product"))?
                .as_str()?
                .trim()
                .to_string();
            ((0..=100).contains(&level) && !name.is_empty()).then_some(DeviceBattery {
                name,
                level: level as u8,
                source: "headsetcontrol",
                kind: "headset",
                charging: status == "BATTERY_CHARGING",
                settled: true,
                parts: None,
                away: false,
                mute: false,
            })
        })
        .collect()
}

/// Windows files the battery under a part of the device, "Freestyle Hands-Free
/// AG": the name without that.
fn own_name(name: &str) -> String {
    const PARTS: [&str; 4] = [
        " hands-free ag",
        " hands-free",
        " stereo",
        " avrcp transport",
    ];
    let name = name.trim();
    let lower = name.to_lowercase();
    let part = PARTS.iter().find(|part| lower.ends_with(*part));
    part.and_then(|part| name.get(..name.len() - part.len()))
        .unwrap_or(name)
        .to_string()
}

fn query() -> windows::core::Result<Vec<DeviceBattery>> {
    let wanted: windows_collections::IIterable<HSTRING> = vec![
        HSTRING::from(BATTERY),
        HSTRING::from(CONNECTED),
        HSTRING::from(NAME),
        HSTRING::from(CLASS_OF_DEVICE),
    ]
    .into();
    // Ask only for devices that carry a battery level. If this Windows build
    // rejects the filter, list every device and skip the ones without it.
    let found = match PnpObject::FindAllAsyncAqsFilter(
        PnpObjectType::Device,
        &wanted,
        &HSTRING::from(format!("{BATTERY}:<>[]")),
    )
    .and_then(|op| op.join())
    {
        Ok(found) => found,
        Err(_) => PnpObject::FindAllAsync(PnpObjectType::Device, &wanted)?.join()?,
    };
    let mut out: Vec<DeviceBattery> = Vec::new();
    for i in 0..found.Size()? {
        let Ok(device) = found.GetAt(i) else { continue };
        let Ok(props) = device.Properties() else {
            continue;
        };
        let read = |key: &str| props.Lookup(&HSTRING::from(key)).ok();
        let Some(level) = read(BATTERY).and_then(|v| v.cast::<IReference<u8>>().ok()?.Value().ok())
        else {
            continue;
        };
        // Windows keeps the last level of devices that went away; only the
        // ones in use belong in the dock.
        let connected = read(CONNECTED)
            .and_then(|v| v.cast::<IReference<bool>>().ok()?.Value().ok())
            .unwrap_or(true);
        if !connected || level > 100 {
            continue;
        }
        let name = read(NAME)
            .and_then(|v| v.cast::<IReference<HSTRING>>().ok()?.Value().ok())
            .map(|s| own_name(&s.to_string_lossy()))
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let kind = read(CLASS_OF_DEVICE)
            .and_then(|v| v.cast::<IReference<u32>>().ok()?.Value().ok())
            .and_then(kind_from_class)
            .unwrap_or_else(|| kind_from_name(&name));
        out.push(DeviceBattery {
            name,
            level,
            source: "bluetooth",
            kind,
            charging: false,
            settled: true,
            parts: None,
            away: false,
            mute: false,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headsetcontrol_json_gives_available_and_charging_levels() {
        let json = r#"{"devices":[
            {"device":"SteelSeries Arctis Nova 7","battery":{"status":"BATTERY_AVAILABLE","level":62}},
            {"product":"G Pro X","battery":{"status":"BATTERY_CHARGING","level":30}},
            {"device":"Off","battery":{"status":"BATTERY_UNAVAILABLE","level":-1}}]}"#;
        let list = parse_headsetcontrol(json);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "SteelSeries Arctis Nova 7");
        assert_eq!(list[1].level, 30);
        assert!(parse_headsetcontrol("not json").is_empty());
    }

    #[test]
    fn a_device_is_named_without_its_profile() {
        assert_eq!(own_name("Mondo Freestyle Hands-Free AG"), "Mondo Freestyle");
        assert_eq!(own_name(" Buds "), "Buds");
    }

    #[test]
    fn device_kinds_from_class_and_name() {
        assert_eq!(kind_from_class(0x240404), Some("headset"));
        assert_eq!(kind_from_class(0x002540), Some("keyboard"));
        assert_eq!(kind_from_class(0x002580), Some("mouse"));
        assert_eq!(kind_from_class(0x002508), Some("gamepad"));
        assert_eq!(kind_from_class(0x000100), None);
        assert_eq!(kind_from_name("Galaxy Buds2 Pro"), "headset");
        assert_eq!(kind_from_name("MX Master 3S"), "mouse");
        assert_eq!(kind_from_name("MX Keys S"), "keyboard");
        assert_eq!(kind_from_name("Xbox Wireless Controller"), "gamepad");
        assert_eq!(kind_from_name("Pixel Watch"), "other");
    }
}
