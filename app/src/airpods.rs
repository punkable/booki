//! The battery of AirPods and Beats. Windows never gets it: they only say it
//! out loud, over Bluetooth, for whoever is near (win/airpods.rs hears it).
//! The message starts with their model, which is also the product id Windows
//! kept when they were paired, so a neighbour's are not taken for one's own.
#![cfg_attr(not(windows), allow(dead_code))]
use crate::device_battery::DeviceBattery;

/// Apple's company id in Bluetooth announcements.
pub(crate) const APPLE: u16 = 0x004C;
/// Further than the same desk or room.
pub(crate) const TOO_FAR_DBM: i16 = -82;

#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) struct Heard {
    pub(crate) model: u16,
    left: Option<u8>,
    right: Option<u8>,
    case: Option<u8>,
    /// One of the two is charging: they are in the case.
    charging: bool,
}

/// The pairing announcement: `07 19 01 <model> <status> <pods> <flags|case> …`.
/// Levels go from 0 to 10, and 15 is "I do not know".
pub(crate) fn heard(data: &[u8]) -> Option<Heard> {
    let [0x07, 0x19, _, low, high, status, pods, flags, ..] = *data else {
        return None;
    };
    let level = |nibble: u8| (nibble <= 10).then_some(nibble * 10);
    let (first, second) = (level(pods >> 4), level(pods & 0x0F));
    // The one that speaks comes last; this bit says it is the left one.
    let left_speaks = status & 0x20 != 0;
    let (left, right) = if left_speaks {
        (second, first)
    } else {
        (first, second)
    };
    Some(Heard {
        model: u16::from_le_bytes([low, high]),
        left,
        right,
        case: level(flags & 0x0F),
        charging: flags & 0x30 != 0,
    })
}

impl Heard {
    /// As one more device of the list: the emptier of the two is its level.
    pub(crate) fn device(self, name: String) -> Option<DeviceBattery> {
        let level = [self.left, self.right]
            .into_iter()
            .flatten()
            .min()
            .or(self.case)?;
        Some(DeviceBattery {
            name,
            level,
            source: "airpods",
            kind: "headset",
            charging: self.charging,
            settled: true,
            parts: Some([self.left, self.right, self.case]),
            away: false,
            mute: false,
        })
    }
}

/// "{0000110b-…}_VID&0001004c_PID&2030" → 0x2030, for Apple's devices.
pub(crate) fn model_of(service: &str) -> Option<u16> {
    let service = service.to_ascii_lowercase();
    let (_, model) = service.split_once("_vid&0001004c_pid&")?;
    u16::from_str_radix(model.get(..4)?, 16).ok()
}

/// "8&1a2b3c4&0&001122AABBCC_C00000000" → "001122AABBCC".
pub(crate) fn address_of(instance: &str) -> Option<&str> {
    let address = instance.rsplit('&').next()?.split('_').next()?;
    (address.len() == 12 && address.chars().all(|c| c.is_ascii_hexdigit())).then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_announcement_is_read() {
        // As heard from a pair in use, its case away.
        let data = [0x07, 0x19, 0x01, 0x30, 0x20, 0x0B, 0x77, 0x8F, 0x10, 0x00];
        let pods = heard(&data).unwrap();
        assert_eq!(
            pods,
            Heard {
                model: 0x2030,
                left: Some(70),
                right: Some(70),
                case: None,
                charging: false
            }
        );
        let device = pods.device("AirPods".into()).unwrap();
        assert_eq!(device.level, 70);
        assert_eq!(device.parts, Some([Some(70), Some(70), None]));
    }

    #[test]
    fn sides_case_and_charge_are_told_apart() {
        let with = |status, pods, flags| {
            heard(&[0x07, 0x19, 0x01, 0x0E, 0x20, status, pods, flags, 0, 0]).unwrap()
        };
        let right_speaks = with(0x01, 0x95, 0x04);
        assert_eq!(
            (right_speaks.left, right_speaks.right, right_speaks.case),
            (Some(90), Some(50), Some(40))
        );
        let left_speaks = with(0x21, 0x95, 0x04);
        assert_eq!((left_speaks.left, left_speaks.right), (Some(50), Some(90)));
        assert!(with(0x01, 0xAA, 0x35).charging);
        // One out of reach: the other says the level. Nothing known: nothing shown.
        assert_eq!(with(0x01, 0xF6, 0x0F).device("x".into()).unwrap().level, 60);
        assert!(with(0x01, 0xFF, 0x0F).device("x".into()).is_none());
        assert!(heard(&[0x10, 0x05, 1, 2, 3, 4, 5, 6]).is_none());
        assert!(heard(&[0x07, 0x19]).is_none());
    }

    #[test]
    fn paired_ones_are_known_by_model_and_address() {
        assert_eq!(
            model_of("{0000110b-0000-1000-8000-00805f9b34fb}_VID&0001004c_PID&2030"),
            Some(0x2030)
        );
        assert_eq!(model_of("{0000110c-0000}_VID&000105D6_PID&000A"), None);
        assert_eq!(
            address_of("8&1a2b3c4&0&001122AABBCC_C00000000"),
            Some("001122AABBCC")
        );
        assert_eq!(address_of("8&1a2b3c4&0&LOCALMFG"), None);
    }

    #[test]
    fn nothing_in_the_air_can_end_the_dock() {
        let data = [0x07, 0x19, 0x01, 0x30, 0x20, 0x0B, 0x77, 0x8F, 0x10, 0x00];
        crate::util::batter::bytes(&[&data], |all| {
            let _ = heard(all);
        });
        let names = [
            "{0000180a}_VID&0001004c_PID&2024",
            "BTHENUM\\\\DEV_AABBCCDDEEFF\\\\7&1",
        ];
        crate::util::batter::texts(&names, |text| {
            let _ = (model_of(text), address_of(text));
        });
    }
}
