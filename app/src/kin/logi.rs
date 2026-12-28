//! OpenLogi: the mice and keyboards of Logitech, without Logitech's program.
//!
//! Its command line answers with one line of JSON (`openlogi api …`), through
//! its own agent. Only one program at a time can talk with a receiver: while
//! that agent is there, Booki asks it and leaves the receiver alone.
use crate::device_battery::{DeviceBattery, Look};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(6);

/// Why there is no answer.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Why {
    /// It is not on this PC.
    Absent,
    /// It is, and is not running.
    Shut,
    /// It answered that it cannot: its own word for it.
    No(String),
}

/// What is known of a device besides its battery.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Fine {
    pub id: String,
    pub name: String,
    /// How fast the pointer goes, and the speeds it can have.
    pub speed: Option<(u32, Vec<u32>)>,
    /// The wheel turns freely.
    pub free: Option<bool>,
    /// How many times a second it tells where it is.
    pub rate: Option<u32>,
    /// The computers it is paired with: the number, the name and whether it is
    /// this one.
    pub homes: Vec<(u64, String, bool)>,
}

fn program() -> Option<PathBuf> {
    if let Some(feigned) = super::feigned("BOOKI_OPENLOGI") {
        return Some(feigned);
    }
    let usual = dirs::data_local_dir().map(|local| {
        let own = local.join("Programs").join("OpenLogi");
        own.join("bin").join("openlogi.exe")
    });
    super::found(usual, "openlogi.exe")
}

pub(crate) fn there() -> bool {
    program().is_some()
}

/// Its window, for who wants all of it.
pub(crate) fn window() -> Option<PathBuf> {
    let own = program()?.parent()?.parent()?.join("OpenLogi.exe");
    own.is_file().then_some(own)
}

fn ask(args: &[&str]) -> Result<Value, Why> {
    let program = program().ok_or(Why::Absent)?;
    let all: Vec<&str> = std::iter::once("api").chain(args.iter().copied()).collect();
    let (_, text) = crate::partners::run(&program, &all, None, WAIT).map_err(|_| Why::Shut)?;
    answered(&text)
}

/// The one way of answering that this Booki knows, whatever its code was.
fn answered(text: &str) -> Result<Value, Why> {
    let line = text
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'));
    let all: Value = line
        .and_then(|line| serde_json::from_str(line).ok())
        .ok_or(Why::Shut)?;
    if all["schema_version"] != 1 {
        return Err(Why::No("schema_version".into()));
    }
    if all["ok"] == true {
        return Ok(all["data"].clone());
    }
    let code = all["error"]["code"].as_str().unwrap_or("").to_string();
    Err(match code.as_str() {
        "agent_unavailable" | "handshake_failed" | "timeout" | "disconnected" => Why::Shut,
        _ => Why::No(code),
    })
}

fn kind_of(kind: &str, name: &str) -> &'static str {
    let kind = kind.to_ascii_lowercase();
    let known = [
        ("mouse", "mouse"),
        ("trackball", "mouse"),
        ("touchpad", "mouse"),
        ("trackpad", "mouse"),
        ("keyboard", "keyboard"),
        ("numpad", "keyboard"),
        ("headset", "headset"),
        ("gamepad", "gamepad"),
        ("joystick", "gamepad"),
    ];
    let found = known.iter().find(|(word, _)| kind.contains(word));
    found.map_or_else(|| crate::win::kind_from_name(name), |(_, own)| own)
}

/// Some only know in which part of its battery they are: its middle.
fn step(level: &str) -> Option<u8> {
    match level.to_ascii_lowercase().as_str() {
        "full" => Some(95),
        "good" | "high" => Some(60),
        "low" => Some(20),
        "critical" | "empty" => Some(5),
        _ => None,
    }
}

/// The devices that are on, and the names of those that are not.
fn devices(data: &Value) -> Option<(Vec<DeviceBattery>, Vec<String>)> {
    // Looking for them is not that there are none.
    if data["inventory"] != "ready" {
        return None;
    }
    let (mut here, mut asleep) = (Vec::new(), Vec::new());
    for one in data["devices"].as_array()? {
        let name = one["name"].as_str().unwrap_or("").trim();
        // Lights have no battery to tell, nor a name to tell apart.
        if name.is_empty() || !one["light_capabilities"].is_null() {
            continue;
        }
        if one["online"] != true {
            asleep.push(name.to_string());
            continue;
        }
        let battery = &one["battery"];
        let level = battery["percentage"]
            .as_u64()
            .map(|level| level.min(100) as u8);
        let level = level.or_else(|| step(battery["level"].as_str()?));
        let state = battery["status"]
            .as_str()
            .unwrap_or("")
            .to_ascii_lowercase();
        let charging =
            state.contains("charging") && !state.contains("dis") && !state.contains("not");
        here.push(DeviceBattery {
            name: name.into(),
            level: level.unwrap_or(0),
            source: "openlogi",
            kind: kind_of(one["kind"].as_str().unwrap_or(""), name),
            charging,
            settled: true,
            parts: None,
            away: false,
            // One that is plugged in may have none.
            mute: level.is_none(),
        });
    }
    Some((here, asleep))
}

/// Ask it for the devices. False when it has nothing to say, and Booki looks
/// by itself.
pub(crate) fn batteries(look: &mut Look) -> bool {
    match ask(&["devices"]) {
        Ok(data) => {
            match devices(&data) {
                Some((here, asleep)) => {
                    look.found.extend(here);
                    look.asleep.extend(asleep);
                }
                None => look.silent.push("openlogi"),
            }
            true
        }
        Err(Why::No(code)) => {
            // It has the receiver all the same.
            log::debug!("OpenLogi: {code}");
            look.silent.push("openlogi");
            true
        }
        Err(_) => false,
    }
}

/// All that it knows of each of them that is on.
pub(crate) fn fine() -> Vec<Fine> {
    let Ok(data) = ask(&["devices"]) else {
        return Vec::new();
    };
    let all = data["devices"].as_array().cloned().unwrap_or_default();
    let on = all.iter().filter(|one| one["online"] == true);
    on.filter_map(|one| {
        let (id, name) = (one["id"].as_str()?, one["name"].as_str()?);
        // Each one answers for what it has, and refuses the rest.
        let of = |what: &str| ask(&[what, "--device", id]).ok();
        Some(Fine {
            id: id.into(),
            name: name.trim().into(),
            speed: of("dpi").as_ref().and_then(speed),
            free: of("smartshift").as_ref().and_then(free),
            rate: of("report-rate").and_then(|rate| Some(rate["current"].as_u64()? as u32)),
            homes: of("easy-switch").as_ref().map(homes).unwrap_or_default(),
        })
    })
    .collect()
}

fn speed(data: &Value) -> Option<(u32, Vec<u32>)> {
    let all = data["supported"].as_array()?.iter();
    let mut all: Vec<u32> = all.filter_map(|one| Some(one.as_u64()? as u32)).collect();
    all.sort_unstable();
    all.dedup();
    Some((data["current"].as_u64()? as u32, all))
}
fn free(data: &Value) -> Option<bool> {
    match data["mode"].as_str()? {
        "free" => Some(true),
        "ratchet" => Some(false),
        _ => None,
    }
}
fn homes(data: &Value) -> Vec<(u64, String, bool)> {
    let now = data["current_channel"].as_u64();
    let all = data["channels"].as_array().into_iter().flatten();
    let paired = all.filter(|one| one["paired"] == true);
    paired
        .filter_map(|one| {
            let number = one["channel"].as_u64()?;
            let name = one["name"].as_str().or(one["os"].as_str()).unwrap_or("");
            Some((number, name.trim().to_string(), now == Some(number)))
        })
        .collect()
}

/// Another speed, one of those it has, and for good.
pub(crate) fn set_speed(id: &str, speed: u32) -> Result<(), Why> {
    let speed = speed.to_string();
    ask(&["dpi", "--device", id, "--set", &speed, "--save"]).map(|_| ())
}
/// The wheel turns freely, or goes step by step until it is turned hard.
pub(crate) fn set_free(id: &str, free: bool) -> Result<(), Why> {
    let mode = if free { "free" } else { "ratchet" };
    ask(&["smartshift", "--device", id, "--mode", mode, "--save"]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_what_is_understood_is_an_answer() {
        let well = r#"{"schema_version":1,"ok":true,"data":{"current":1200}}"#;
        assert_eq!(answered(well), Ok(json!({ "current": 1200 })));
        let shut =
            r#"{"schema_version":1,"ok":false,"error":{"code":"agent_unavailable","message":"x"}}"#;
        assert_eq!(answered(shut), Err(Why::Shut));
        let no = r#"{"schema_version":1,"ok":false,"error":{"code":"unsupported_feature","message":"x"}}"#;
        assert_eq!(answered(no), Err(Why::No("unsupported_feature".into())));
        let later = r#"{"schema_version":2,"ok":true,"data":{}}"#;
        assert_eq!(answered(later), Err(Why::No("schema_version".into())));
        assert_eq!(answered(""), Err(Why::Shut));
        assert_eq!(answered("error: no such command"), Err(Why::Shut));
    }

    #[test]
    fn each_device_says_its_own_battery_and_no_other() {
        let data = json!({ "inventory": "ready", "devices": [
            { "id": "a", "name": "MX Master 3S", "kind": "mouse", "online": true,
              "battery": { "percentage": 72, "level": "good", "status": "discharging" }, "light_capabilities": null },
            { "id": "b", "name": "MX Keys", "kind": "keyboard", "online": true,
              "battery": { "percentage": null, "level": "low", "status": "charging" }, "light_capabilities": null },
            { "id": "c", "name": "G502", "kind": "mouse", "online": true, "battery": null, "light_capabilities": null },
            { "id": null, "name": "M720", "kind": "mouse", "online": false, "battery": null, "light_capabilities": null },
            { "id": "l", "name": "Litra", "kind": "light", "online": true, "battery": null, "light_capabilities": {} }
        ] });
        let (here, asleep) = devices(&data).unwrap();
        let told: Vec<_> = here
            .iter()
            .map(|one| {
                (
                    one.name.as_str(),
                    one.level,
                    one.charging,
                    one.kind,
                    one.mute,
                )
            })
            .collect();
        assert_eq!(
            told,
            [
                ("MX Master 3S", 72, false, "mouse", false),
                ("MX Keys", 20, true, "keyboard", false),
                ("G502", 0, false, "mouse", true),
            ]
        );
        assert_eq!(asleep, ["M720"]);
        // While it looks for them it does not say that there are none.
        assert!(devices(&json!({ "inventory": "scanning", "devices": [] })).is_none());
    }

    #[test]
    fn what_a_device_has_is_read_and_what_it_has_not_is_not_made_up() {
        let dpi = json!({ "current": 1200, "supported": [1600, 800, 1200, 800] });
        assert_eq!(speed(&dpi), Some((1200, vec![800, 1200, 1600])));
        assert_eq!(speed(&json!({})), None);
        assert_eq!(free(&json!({ "mode": "ratchet" })), Some(false));
        assert_eq!(free(&json!({ "mode": "other" })), None);
        let all = homes(&json!({ "current_channel": 2, "channels": [
            { "channel": 1, "paired": true, "name": null, "os": "macOS" },
            { "channel": 2, "paired": true, "name": "Work", "os": null },
            { "channel": 3, "paired": false, "name": null, "os": null } ] }));
        assert_eq!(all, [(1, "macOS".into(), false), (2, "Work".into(), true)]);
    }

    #[test]
    fn nothing_it_answers_can_end_the_dock() {
        use crate::util::batter;
        let well = r#"{"schema_version":1,"ok":true,"data":{"current":1200}}"#;
        batter::texts(&[well, "error: x"], |text| drop(answered(text)));
        let all = json!({ "inventory": "ready", "devices": [{ "id": "a", "name": "MX Master 3S", "kind": "mouse",
            "online": true, "battery": { "percentage": 72, "level": "good", "status": "discharging" } }],
            "current": 1200, "supported": [200, 400], "mode": "free", "current_channel": 1,
            "channels": [{ "channel": 1, "paired": true, "name": "Laptop", "os": "macos" }] });
        batter::values(&all, |data| {
            let _ = (devices(data), speed(data), free(data), homes(data));
        });
    }
}
