//! Hears what paired AirPods and Beats announce about their battery.
use super::capture::Key;
use crate::airpods::{address_of, heard, model_of, Heard, APPLE, TOO_FAR_DBM};
use crate::device_battery::DeviceBattery;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher,
    BluetoothLEScanningMode,
};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

/// They speak about once a second.
const LISTEN: Duration = Duration::from_secs(5);
const PAIRED: &str = "SYSTEM\\CurrentControlSet\\Enum\\BTHENUM";

/// The name of a paired device, from its address.
pub(super) fn paired_name(address: &str) -> Option<String> {
    let at = |path: &str| Key::open(HKEY_LOCAL_MACHINE, &format!("{PAIRED}\\{path}"));
    let device = format!("Dev_{address}");
    at(&device)?
        .children()
        .iter()
        .find_map(|inside| at(&format!("{device}\\{inside}"))?.text("FriendlyName"))
}

/// Apple's audio devices paired with this PC: model → the name given to them.
fn paired() -> HashMap<u16, String> {
    let Some(devices) = Key::open(HKEY_LOCAL_MACHINE, PAIRED) else {
        return HashMap::new();
    };
    let mut found = HashMap::new();
    for service in devices.children() {
        let Some(model) = model_of(&service).filter(|model| !found.contains_key(model)) else {
            continue;
        };
        let at = |path: &str| Key::open(HKEY_LOCAL_MACHINE, &format!("{PAIRED}\\{path}"));
        let instances = at(&service).map(|key| key.children()).unwrap_or_default();
        let name = instances
            .iter()
            .find_map(|instance| paired_name(address_of(instance)?));
        if let Some(name) = name {
            found.insert(model, name);
        }
    }
    found
}

type Ears = Arc<(Mutex<HashMap<u16, (i16, Heard)>>, Condvar)>;

fn note(
    ears: &Ears,
    args: &BluetoothLEAdvertisementReceivedEventArgs,
) -> windows::core::Result<()> {
    let strength = args.RawSignalStrengthInDBm()?;
    if strength < TOO_FAR_DBM {
        return Ok(());
    }
    for data in args
        .Advertisement()?
        .GetManufacturerDataByCompanyId(APPLE)?
    {
        let buffer = data.Data()?;
        let mut bytes = vec![0u8; buffer.Length()? as usize];
        DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
        let Some(said) = heard(&bytes) else { continue };
        let mut all = ears.0.lock().unwrap_or_else(|e| e.into_inner());
        // The nearest of that model is the one here.
        let nearer = all
            .get(&said.model)
            .map_or(true, |(before, _)| strength >= *before);
        if nearer {
            all.insert(said.model, (strength, said));
        }
        ears.1.notify_all();
    }
    Ok(())
}

fn listen(names: &HashMap<u16, String>) -> windows::core::Result<HashMap<u16, (i16, Heard)>> {
    let ears: Ears = Arc::default();
    let watcher = BluetoothLEAdvertisementWatcher::new()?;
    // Listening only: nothing is sent to the devices around.
    watcher.SetScanningMode(BluetoothLEScanningMode::Passive)?;
    let hears = ears.clone();
    let token = watcher.Received(&TypedEventHandler::<
        BluetoothLEAdvertisementWatcher,
        BluetoothLEAdvertisementReceivedEventArgs,
    >::new(move |_, args| {
        if let Some(args) = args.as_ref() {
            let _ = note(&hears, args);
        }
        Ok(())
    }))?;
    watcher.Start()?;
    let all = ears.0.lock().unwrap_or_else(|e| e.into_inner());
    let missing =
        |all: &mut HashMap<u16, (i16, Heard)>| names.keys().any(|model| !all.contains_key(model));
    let (all, _) = ears
        .1
        .wait_timeout_while(all, LISTEN, missing)
        .unwrap_or_else(|e| e.into_inner());
    let found = all.clone();
    drop(all);
    let _ = watcher.Stop();
    let _ = watcher.RemoveReceived(token);
    Ok(found)
}

/// None when Bluetooth is off or cannot listen. With nothing of Apple's paired
/// there is nothing to listen for.
pub(crate) fn batteries() -> Option<Vec<DeviceBattery>> {
    let names = paired();
    if names.is_empty() {
        return Some(Vec::new());
    }
    let found = listen(&names).ok()?;
    Some(
        found
            .into_iter()
            .filter_map(|(model, (_, said))| said.device(names.get(&model)?.clone()))
            .collect(),
    )
}
