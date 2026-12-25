//! Battery of Logitech mice and keyboards on a Bolt or Unifying receiver
//! (or connected directly), through Logitech's documented HID++ 2.0
//! protocol. Logi Options+ can keep running: requests carry Booki's own
//! software id and only answers with that id are read.
use crate::device_battery::{DeviceBattery, Look};
use hidapi::{HidApi, HidDevice};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const LOGITECH: u16 = 0x046d;
/// The vendor collection that carries HID++ long reports: 0xff00/0x0002 on
/// receivers and USB, 0xff43/0x0202 on devices paired over Bluetooth LE
/// (MX Keys, MX Master…), where Windows itself only reports a percent and
/// never whether the device is charging.
const HIDPP_USAGE_PAGE: u16 = 0xff00;
const HIDPP_LONG_USAGE: u16 = 0x0002;
const HIDPP_BLE_USAGE_PAGE: u16 = 0xff43;
const HIDPP_BLE_USAGE: u16 = 0x0202;

/// True for a HID collection that speaks HID++ long reports.
pub fn is_hidpp_collection(usage_page: u16, usage: u16) -> bool {
    (usage_page == HIDPP_USAGE_PAGE && usage == HIDPP_LONG_USAGE)
        || (usage_page == HIDPP_BLE_USAGE_PAGE && usage == HIDPP_BLE_USAGE)
}
const LONG: u8 = 0x11;
const SHORT: u8 = 0x10;
/// Booki's software id (low nibble of the function byte).
const SW: u8 = 0x0b;
const ROOT: u8 = 0x00;
const DEVICE_NAME: u16 = 0x0005;
const BATTERY_STATUS: u16 = 0x1000;
const UNIFIED_BATTERY: u16 = 0x1004;
/// Receivers address paired devices 1–6; a device plugged in or on
/// Bluetooth answers on 0xff.
const RECEIVER_SLOTS: std::ops::RangeInclusive<u8> = 1..=6;
const DIRECT: u8 = 0xff;

/// Why a request brought no answer.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Silence {
    /// No device is paired in that slot of the receiver.
    Empty,
    /// The device answered that it cannot do that.
    Refused,
    /// Nothing came back: the device is asleep, off or out of reach.
    Asleep,
}

/// What a device said about itself. Asking again every time would mean ten
/// requests per look, each one waking a mouse up, to hear the same.
#[derive(Clone)]
struct Identity {
    name: String,
    kind: &'static str,
    unified: Option<u8>,
    /// The unified feature measures a percentage. Some devices only have four
    /// steps there (critical, low, good, full).
    percent: bool,
    legacy: Option<u8>,
    /// The last percentage that made sense, of this device and no other.
    level: Option<u8>,
    asked: Instant,
}

/// Another device can be paired in the same slot: ask who it is now and then.
const IDENTITY: Duration = Duration::from_secs(600);
static IDENTITIES: Mutex<Option<HashMap<(String, u8), Identity>>> = Mutex::new(None);

pub fn batteries(look: &mut Look) {
    let Ok(api) = HidApi::new() else {
        look.silent.push("logitech");
        return;
    };
    let mut identities = IDENTITIES.lock().unwrap_or_else(|e| e.into_inner());
    let identities = identities.get_or_insert_with(HashMap::new);
    for info in api.device_list() {
        if info.vendor_id() != LOGITECH || !is_hidpp_collection(info.usage_page(), info.usage()) {
            continue;
        }
        let path = info.path().to_string_lossy().into_owned();
        let receiver = info
            .product_string()
            .is_some_and(|p| p.to_ascii_lowercase().contains("receiver"));
        let slots = if receiver {
            RECEIVER_SLOTS
        } else {
            DIRECT..=DIRECT
        };
        let device = info.open_device(&api).ok();
        for slot in slots {
            let key = (path.clone(), slot);
            let known = identities.get(&key).cloned();
            let answer = match &device {
                Some(device) => read_device(device, slot, known.clone()),
                // Another program holds it for a moment.
                None => Err(Silence::Asleep),
            };
            match (answer, known) {
                (Ok((identity, battery)), _) => {
                    match battery {
                        Some(battery) => look.found.push(battery),
                        None => look.asleep.push(identity.name.clone()),
                    }
                    identities.insert(key, identity);
                }
                (Err(Silence::Asleep), Some(known)) => look.asleep.push(known.name),
                (Err(Silence::Asleep), None) => {}
                (Err(Silence::Empty | Silence::Refused), _) => {
                    identities.remove(&key);
                }
            }
        }
    }
}

type Answer = (Identity, Option<DeviceBattery>);

fn read_device(device: &HidDevice, slot: u8, known: Option<Identity>) -> Result<Answer, Silence> {
    let mut identity = match known {
        Some(known) if known.asked.elapsed() < IDENTITY => known,
        known => match (identify(device, slot), known) {
            (Ok(new), Some(old)) if new.name == old.name => Identity {
                level: old.level,
                ..new
            },
            (Ok(identity), _) => identity,
            (Err(Silence::Asleep), Some(known)) => known,
            (Err(silence), _) => return Err(silence),
        },
    };
    let unified = match identity.unified {
        Some(index) => Some(unified_battery(device, slot, index)?),
        None => None,
    };
    // MX Keys Mini often reports a percent on 0x1004 with charging status 0
    // while it is on the charger. The legacy feature still says so.
    let legacy = match identity.legacy {
        Some(index) if !unified.is_some_and(|u| u.charging) => battery_status(device, slot, index)?,
        _ => None,
    };
    // One measure per device. The legacy feature counts in steps (90, 50, 20…)
    // and jumping between it and the percentage is what made a level dance.
    let level = match unified {
        Some(unified) if identity.percent => {
            if unified.sensible() {
                identity.level = Some(unified.percent);
            }
            identity.level
        }
        Some(unified) => legacy.map(|(level, _)| level).or(unified.step()),
        None => legacy.map(|(level, _)| level),
    };
    let charging =
        unified.is_some_and(|u| u.charging) || legacy.is_some_and(|(_, charging)| charging);
    let battery = level.map(|level| DeviceBattery {
        name: identity.name.clone(),
        level,
        source: "logitech",
        kind: identity.kind,
        charging,
        settled: true,
        parts: None,
        away: false,
        mute: false,
    });
    Ok((identity, battery))
}

/// Who is in this slot and where its battery features live.
fn identify(device: &HidDevice, slot: u8) -> Result<Identity, Silence> {
    let unified = feature_index(device, slot, UNIFIED_BATTERY)?;
    let percent = match unified {
        // get_capabilities: the steps it knows, then flags (2: a percentage).
        Some(index) => match request(device, slot, index, 0, &[]) {
            Ok(reply) => reply[5] & 2 != 0,
            Err(Silence::Refused) => true,
            Err(silence) => return Err(silence),
        },
        None => false,
    };
    let legacy = feature_index(device, slot, BATTERY_STATUS)?;
    let about = feature_index(device, slot, DEVICE_NAME)?;
    let name = match about {
        Some(index) => device_name(device, slot, index)?,
        None => None,
    }
    .unwrap_or_else(|| "Logitech".to_string());
    let kind = match about {
        Some(index) => device_type(device, slot, index)?,
        None => None,
    }
    .unwrap_or_else(|| super::devices::kind_from_name(&name));
    Ok(Identity {
        name,
        kind,
        unified,
        percent,
        legacy,
        level: None,
        asked: Instant::now(),
    })
}

/// Feature 0x1004, get_status. Parameters, from the first one: percent,
/// level flags (1 critical, 2 low, 4 good, 8 full), charging status
/// (0 discharging, 1 charging, 2 slow, 3 complete, 4 error), external power
/// (1 when the cable is in).
pub fn unified_charging(params: &[u8]) -> bool {
    let status = params.get(2).copied().unwrap_or(0);
    let external = params.get(3).copied().unwrap_or(0);
    // Firmware differs on what it puts in "external power": some send 1 for
    // the cable, others a bit set or 2. Any non-zero value means plugged in.
    matches!(status, 1..=3) || external != 0
}

fn unified_battery(device: &HidDevice, slot: u8, index: u8) -> Result<Unified, Silence> {
    let reply = request(device, slot, index, 1, &[])?;
    Ok(Unified {
        percent: reply[4],
        steps: reply[5],
        charging: unified_charging(&reply[4..]),
    })
}

/// What feature 0x1004 answered.
#[derive(Clone, Copy)]
struct Unified {
    percent: u8,
    /// 1 critical, 2 low, 4 good, 8 full.
    steps: u8,
    charging: bool,
}

impl Unified {
    /// The percent has been seen to drop to 15 right after unplugging while
    /// the steps (and Logi Options+) still said the battery was good. When the
    /// two disagree, the percent is not believed.
    fn sensible(self) -> bool {
        (1..=100).contains(&self.percent) && level_agrees(self.percent, self.steps)
    }

    /// The middle of the step a device is in, when that is all it knows.
    fn step(self) -> Option<u8> {
        match self.steps & 0x0f {
            0 => None,
            s if s & 8 != 0 => Some(90),
            s if s & 4 != 0 => Some(55),
            s if s & 2 != 0 => Some(20),
            _ => Some(5),
        }
    }
}

/// Does a 0x1004 percent fit its level flags (1 critical, 2 low, 4 good,
/// 8 full)? Firmware without flags (0) is taken at its word.
pub fn level_agrees(percent: u8, flags: u8) -> bool {
    if flags & 0x0c != 0 && percent <= 20 {
        return false; // "good" or "full", yet nearly empty
    }
    if flags & 0x03 != 0 && flags & 0x0c == 0 && percent >= 60 {
        return false; // "critical" or "low", yet more than half full
    }
    true
}

/// Feature 0x1000, GetBatteryLevelStatus: level in percent, the next level,
/// then the status (1 recharging, 2 almost full, 3 full, 4 slow recharge;
/// 0 discharging, above 4 an error).
fn battery_status(device: &HidDevice, slot: u8, index: u8) -> Result<Option<(u8, bool)>, Silence> {
    let reply = request(device, slot, index, 0, &[])?;
    let level = reply[4];
    let charging = matches!(reply[6], 1..=4);
    Ok((1..=100).contains(&level).then_some((level, charging)))
}

/// Feature 0x0005: the marketing name, 16 characters per request.
fn device_name(device: &HidDevice, slot: u8, index: u8) -> Result<Option<String>, Silence> {
    let length = (request(device, slot, index, 0, &[])?[4] as usize).min(64);
    let mut bytes = Vec::with_capacity(length);
    while bytes.len() < length {
        let reply = request(device, slot, index, 1, &[bytes.len() as u8])?;
        let take = (length - bytes.len()).min(16);
        bytes.extend_from_slice(&reply[4..4 + take]);
    }
    let name = String::from_utf8_lossy(&bytes)
        .trim_matches('\0')
        .trim()
        .to_string();
    Ok((!name.is_empty()).then_some(name))
}

/// DeviceTypeAndName, getDeviceType: 0 keyboard, 2 numpad, 3 mouse,
/// 4 trackpad, 5 trackball, 8 headset.
fn device_type(device: &HidDevice, slot: u8, index: u8) -> Result<Option<&'static str>, Silence> {
    Ok(match request(device, slot, index, 2, &[])?[4] {
        0 | 2 => Some("keyboard"),
        3..=5 => Some("mouse"),
        8 => Some("headset"),
        _ => None,
    })
}

/// Root feature, getFeature: where a feature lives on this device, or None
/// when it has none.
fn feature_index(device: &HidDevice, slot: u8, feature: u16) -> Result<Option<u8>, Silence> {
    let [hi, lo] = feature.to_be_bytes();
    match request(device, slot, ROOT, 0, &[hi, lo]) {
        Ok(reply) => Ok((reply[4] != 0).then_some(reply[4])),
        Err(Silence::Refused) => Ok(None),
        Err(silence) => Err(silence),
    }
}

/// One HID++ 2.0 request: the 20-byte answer, or why there is none.
fn request(
    device: &HidDevice,
    slot: u8,
    feature: u8,
    function: u8,
    params: &[u8],
) -> Result<[u8; 20], Silence> {
    let mut message = [0u8; 20];
    message[0] = LONG;
    message[1] = slot;
    message[2] = feature;
    message[3] = (function << 4) | SW;
    message[4..4 + params.len()].copy_from_slice(params);
    device.write(&message).map_err(|_| Silence::Asleep)?;
    let deadline = Instant::now() + Duration::from_millis(400);
    let mut buffer = [0u8; 64];
    while Instant::now() < deadline {
        let read = device
            .read_timeout(&mut buffer, 100)
            .map_err(|_| Silence::Asleep)?;
        if read < 7 || buffer[1] != slot {
            continue;
        }
        match classify(&buffer[..read], feature, message[3]) {
            Reply::Answer => {
                let mut reply = [0u8; 20];
                reply.copy_from_slice(&buffer[..20]);
                return Ok(reply);
            }
            Reply::Error(silence) => return Err(silence),
            Reply::Other => continue,
        }
    }
    Err(Silence::Asleep)
}

#[derive(Debug, PartialEq)]
enum Reply {
    Answer,
    Error(Silence),
    Other,
}

/// Is this report the answer to our request, an error about it, or
/// something else (notifications, other software's traffic)?
fn classify(report: &[u8], feature: u8, function_sw: u8) -> Reply {
    match (report[0], report[2]) {
        // HID++ 2.0 error: [0x11, slot, 0xff, feature, function|sw, code].
        (LONG, 0xff) if report[3] == feature && report[4] == function_sw => {
            Reply::Error(Silence::Refused)
        }
        // HID++ 1.0 error, from the receiver: [0x10, slot, 0x8f, feature,
        // function|sw, code]. 8 is a slot nobody is paired in; the others say
        // that the device is asleep, off or out of reach.
        (SHORT, 0x8f) if report[3] == feature => Reply::Error(if report[5] == 8 {
            Silence::Empty
        } else {
            Silence::Asleep
        }),
        (LONG, f) if f == feature && report[3] == function_sw && report.len() >= 20 => {
            Reply::Answer
        }
        _ => Reply::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percent_that_contradicts_the_level_flags_is_not_trusted() {
        assert!(!level_agrees(15, 0x04)); // good, yet 15 %
        assert!(!level_agrees(10, 0x08)); // full, yet 10 %
        assert!(!level_agrees(85, 0x02)); // low, yet 85 %
        assert!(level_agrees(15, 0x02));
        assert!(level_agrees(90, 0x04));
        assert!(level_agrees(15, 0x00)); // no flags: trust the percent
    }

    #[test]
    fn a_device_without_a_percentage_is_shown_by_its_step() {
        let at = |steps| {
            Unified {
                percent: 0,
                steps,
                charging: false,
            }
            .step()
        };
        assert_eq!(
            [at(8), at(4), at(2), at(1)],
            [Some(90), Some(55), Some(20), Some(5)]
        );
        assert_eq!(at(0), None);
    }

    #[test]
    fn replies_are_matched_by_feature_and_software_id() {
        let mut answer = [0u8; 20];
        answer[..5].copy_from_slice(&[LONG, 1, 0x08, 0x1b, 64]);
        assert_eq!(classify(&answer, 0x08, 0x1b), Reply::Answer);
        // Logi Options+ asking the same feature with its own software id.
        assert_eq!(classify(&answer, 0x08, 0x1a), Reply::Other);
        let mut error = [0u8; 20];
        error[..6].copy_from_slice(&[LONG, 1, 0xff, 0x08, 0x1b, 0x05]);
        assert_eq!(classify(&error, 0x08, 0x1b), Reply::Error(Silence::Refused));
        // A slot nobody is paired in, and a paired mouse that sleeps.
        let receiver = |code| classify(&[SHORT, 3, 0x8f, 0x00, 0x0b, code, 0], 0x00, 0x0b);
        assert_eq!(receiver(8), Reply::Error(Silence::Empty));
        assert_eq!(receiver(9), Reply::Error(Silence::Asleep));
        assert_eq!(receiver(4), Reply::Error(Silence::Asleep));
    }

    #[test]
    fn receiver_usb_and_bluetooth_hidpp_collections_are_read() {
        assert!(is_hidpp_collection(0xff00, 0x0002));
        assert!(is_hidpp_collection(0xff43, 0x0202));
        assert!(!is_hidpp_collection(0xff00, 0x0001));
        assert!(!is_hidpp_collection(0x0001, 0x0006));
    }
    #[test]
    fn mx_keys_on_the_charger_is_charging_and_a_plain_battery_is_not() {
        // percent, level "good", status still discharging, external power on.
        assert!(unified_charging(&[78, 4, 0, 1]));
        assert!(unified_charging(&[40, 2, 1, 0]));
        assert!(unified_charging(&[100, 8, 3, 1]));
        assert!(!unified_charging(&[78, 4, 0, 0]));
        // Status 4 is an error, not "on the charger".
        assert!(!unified_charging(&[10, 1, 4, 0]));
        // A level flag is not external power.
        assert!(!unified_charging(&[50, 0x10, 0, 0]));
        // Firmware that reports the cable as 2 or a bit flag is still plugged in.
        assert!(unified_charging(&[64, 4, 0, 2]));
    }
}
