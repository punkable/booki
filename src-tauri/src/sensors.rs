//! Temperatures and fans, from LibreHardwareMonitor. It reads them (it needs
//! administrator rights, Booki does not) and answers on this PC's own address;
//! Booki sets that up in the copy it downloaded, so there is no menu to look
//! for, and picks the few readings that say something.
use crate::{apps, plugins, util};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const ID: &str = "librehardwaremonitor";
const PORT: &str = "8085";
/// How long Windows' permission prompt and its first readings may take.
const PATIENCE: Duration = Duration::from_secs(45);

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct Sensor {
    /// The part it belongs to: "AMD Ryzen 7 5800X".
    name: String,
    /// "cpu", "gpu", "disk", "board" or "other", for its icon.
    part: &'static str,
    /// The hottest or the representative one, in °C.
    celsius: Option<f64>,
    /// Fans that turn, in RPM.
    fans: Vec<f64>,
}

/// "54,0 °C" or "1.250 RPM": LibreHardwareMonitor writes in Windows' language.
fn number(text: &str) -> Option<f64> {
    let digits: String = text
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '\u{a0}' | '\u{202f}'))
        .filter(|c| !matches!(c, '\u{a0}' | '\u{202f}'))
        .collect();
    // The last separator is the decimal one unless three digits follow it.
    let at = digits.rfind(['.', ',']);
    let (whole, part) = match at {
        Some(at) if digits.len() - at - 1 != 3 => (&digits[..at], &digits[at + 1..]),
        _ => (digits.as_str(), ""),
    };
    let whole: String = whole.chars().filter(|c| !matches!(c, '.' | ',')).collect();
    if !whole.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    format!("{whole}.{part}0").parse().ok()
}

fn part_of(image: &str) -> Option<&'static str> {
    let image = image.rsplit('/').next()?.to_ascii_lowercase();
    Some(match image.trim_end_matches(".png") {
        "cpu" => "cpu",
        "nvidia" | "ati" | "amd" | "intel" | "gpu" => "gpu",
        "hdd" | "ssd" | "nvme" => "disk",
        "mainboard" | "chip" => "board",
        "bulb" | "ram" | "battery" | "nic" | "psu" | "powermonitor" => "other",
        _ => return None,
    })
}

/// The readings under a piece of hardware, its chips' included.
fn leaves<'a>(node: &'a Value, out: &mut Vec<(&'a str, &'a str)>) {
    let text = |key| node.get(key).and_then(Value::as_str).unwrap_or("");
    let children = node.get("Children").and_then(Value::as_array);
    match children {
        Some(children) if !children.is_empty() => children.iter().for_each(|c| leaves(c, out)),
        _ => out.push((text("Text"), text("Value"))),
    }
}

/// The names of the reading that stands for the whole part.
const TELLING: [&str; 7] = [
    "cpu package",
    "core (tctl/tdie)",
    "gpu core",
    "composite",
    "temperature",
    "core average",
    "core max",
];

pub(crate) fn pick(tree: &Value) -> Vec<Sensor> {
    let pcs = tree.get("Children").and_then(Value::as_array);
    let mut out = Vec::new();
    for hardware in pcs
        .into_iter()
        .flatten()
        .filter_map(|pc| pc.get("Children").and_then(Value::as_array))
        .flatten()
    {
        let text = |key| hardware.get(key).and_then(Value::as_str).unwrap_or("");
        let mut readings = Vec::new();
        leaves(hardware, &mut readings);
        let temperatures: Vec<(String, f64)> = readings
            .iter()
            .filter(|(_, value)| value.contains("°C"))
            // "Distance to TjMax" counts down, it is not a temperature.
            .filter(|(name, _)| !name.to_lowercase().contains("distance"))
            .filter_map(|(name, value)| Some((name.to_lowercase(), number(value)?)))
            .filter(|(_, celsius)| *celsius > 0.0 && *celsius < 150.0)
            .collect();
        let telling = TELLING
            .iter()
            .find_map(|wanted| temperatures.iter().find(|(name, _)| name == wanted));
        let hottest = temperatures.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        let fans: Vec<f64> = readings
            .iter()
            .filter(|(_, value)| value.ends_with("RPM"))
            .filter_map(|(_, value)| number(value))
            .filter(|rpm| *rpm > 0.0)
            .collect();
        let celsius = telling.or(hottest).map(|(_, celsius)| *celsius);
        if celsius.is_some() || !fans.is_empty() {
            out.push(Sensor {
                name: text("Text").trim().to_string(),
                part: part_of(text("ImageURL")).unwrap_or("other"),
                celsius,
                fans,
            });
        }
    }
    let order = ["cpu", "gpu", "disk", "board", "other"];
    out.sort_by_key(|sensor| order.iter().position(|part| *part == sensor.part));
    out
}

fn ask() -> Option<Vec<Sensor>> {
    let mut response = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .new_agent()
        .get(format!("http://127.0.0.1:{PORT}/data.json"))
        .call()
        .ok()?;
    let text = response
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .ok()?;
    Some(pick(&serde_json::from_str(&text).ok()?))
}

/// What LibreHardwareMonitor needs in its settings to answer and to stay out
/// of the way: the local server, and starting in the notification area.
const WANTED: [(&str, &str); 4] = [
    ("runWebServerMenuItem", "true"),
    ("listenerPort", PORT),
    ("startMinMenuItem", "true"),
    ("minTrayMenuItem", "true"),
];

/// Its settings file with those values; whatever else is in it stays.
fn settings(before: &str) -> String {
    let empty = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <appSettings>\n  </appSettings>\n</configuration>\n";
    let mut text = if before.contains("</appSettings>") {
        before.to_string()
    } else {
        empty.to_string()
    };
    for (key, value) in WANTED {
        let line = format!("<add key=\"{key}\" value=\"{value}\" />");
        let mark = format!("<add key=\"{key}\"");
        match text.find(&mark) {
            Some(start) => {
                let end = text[start..]
                    .find('>')
                    .map_or(text.len(), |i| start + i + 1);
                text.replace_range(start..end, &line);
            }
            None => {
                let at = text.find("</appSettings>").unwrap_or(text.len());
                text.insert_str(at, &format!("  {line}\n  "));
            }
        }
    }
    text
}

fn is_running() -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};
    let mut system = System::new_with_specifics(RefreshKind::nothing());
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().any(|process| {
        process
            .name()
            .to_string_lossy()
            .to_ascii_lowercase()
            .starts_with("librehardwaremonitor")
    })
}

fn prepare(program: &Path) -> std::io::Result<()> {
    let file = program.with_extension("config");
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let now = settings(&before);
    if now != before {
        std::fs::write(file, now)?;
    }
    Ok(())
}

/// None while nothing answers: not started, or without its local server.
#[tauri::command]
pub(crate) async fn sensors() -> Option<Vec<Sensor>> {
    util::blocking(ask).await.ok().flatten()
}

/// Set LibreHardwareMonitor up, start it and wait for its first readings.
#[tauri::command]
pub(crate) async fn sensors_start() -> Result<Vec<Sensor>, String> {
    util::blocking(|| {
        if let Some(sensors) = ask() {
            return Ok(sensors);
        }
        let plugin = plugins::find(ID).ok_or("unknown plugin")?;
        let program = plugins::executable(plugin).ok_or("install the plugin first")?;
        // It writes its settings when it closes, over anything changed meanwhile.
        if is_running() {
            return Err("close LibreHardwareMonitor first".into());
        }
        if let Err(error) = prepare(&program) {
            log::warn!("sensors: settings not written ({error})");
        }
        apps::launch_elevated(&program.to_string_lossy(), &[])?;
        let started = std::time::Instant::now();
        while started.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(800));
            if let Some(sensors) = ask().filter(|sensors| !sensors.is_empty()) {
                return Ok(sensors);
            }
        }
        Err("Remote Web Server did not answer".into())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_are_read_in_any_language() {
        assert_eq!(number("54.0 °C"), Some(54.0));
        assert_eq!(number("54,5 °C"), Some(54.5));
        assert_eq!(number("1250 RPM"), Some(1250.0));
        assert_eq!(number("1.250 RPM"), Some(1250.0));
        assert_eq!(number("1,250 RPM"), Some(1250.0));
        assert_eq!(number("- °C"), None);
        assert_eq!(number(""), None);
    }

    #[test]
    fn each_part_has_one_telling_temperature_and_its_fans() {
        let leaf =
            |name: &str, value: &str| json!({ "Text": name, "Value": value, "Children": [] });
        let tree = json!({ "Children": [{ "Text": "PC", "Children": [
            { "Text": "ASUS B550", "ImageURL": "images_icon/mainboard.png", "Children": [
                { "Text": "Nuvoton", "ImageURL": "images_icon/chip.png", "Children": [
                    { "Text": "Fans", "Children": [leaf("Fan #1", "890 RPM"), leaf("Fan #2", "0 RPM")] }] }] },
            { "Text": "NVIDIA GeForce RTX 3070", "ImageURL": "images_icon/nvidia.png", "Children": [
                { "Text": "Temperatures", "Children": [leaf("GPU Hot Spot", "61.0 °C"), leaf("GPU Core", "48.0 °C")] },
                { "Text": "Load", "Children": [leaf("GPU Core", "12.0 %")] }] },
            { "Text": "AMD Ryzen 7 5800X", "ImageURL": "images_icon/cpu.png", "Children": [
                { "Text": "Temperatures", "Children": [leaf("CCD1 (Tdie)", "50,1 °C"), leaf("Core (Tctl/Tdie)", "54,3 °C"), leaf("Core #1 Distance to TjMax", "88 °C")] }] },
            { "Text": "Generic Memory", "ImageURL": "images_icon/ram.png", "Children": [
                { "Text": "Load", "Children": [leaf("Memory", "40.0 %")] }] },
        ] }] });
        let seen = pick(&tree);
        let brief: Vec<_> = seen
            .iter()
            .map(|s| (s.part, s.celsius, s.fans.as_slice()))
            .collect();
        assert_eq!(
            brief,
            [
                ("cpu", Some(54.3), &[][..]),
                ("gpu", Some(48.0), &[][..]),
                ("board", None, &[890.0][..]),
            ]
        );
    }

    #[test]
    fn its_settings_keep_what_the_person_chose() {
        let fresh = settings("");
        for (key, value) in WANTED {
            assert!(fresh.contains(&format!("key=\"{key}\" value=\"{value}\"")));
        }
        assert_eq!(settings(&fresh), fresh, "nothing to change the second time");
        let theirs = "<configuration>\n  <appSettings>\n    <add key=\"theme\" value=\"dark\" />\n    <add key=\"runWebServerMenuItem\" value=\"false\" />\n  </appSettings>\n</configuration>";
        let now = settings(theirs);
        assert!(now.contains("key=\"theme\" value=\"dark\""));
        assert!(!now.contains("value=\"false\""));
        assert_eq!(now.matches("runWebServerMenuItem").count(), 1);
    }
}
