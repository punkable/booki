//! How loud what sounds is, for the bars that dance with it. It is only
//! listened to while somebody asks: with nothing on screen it sleeps.
use super::audio::AudioRuntime;
use std::sync::{Condvar, Mutex, Once};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// As often as it is seen to follow, and no more.
const EACH: Duration = Duration::from_millis(80);
/// Who asked and does not ask again has gone.
const WANTED: Duration = Duration::from_millis(1500);
/// The headphones may have been put on meanwhile.
const AGAIN: Duration = Duration::from_secs(3);

struct Heard {
    until: Option<Instant>,
    /// From nothing (0) to as loud as this song gets (1).
    level: Option<f32>,
}
static HEARD: Mutex<Heard> = Mutex::new(Heard {
    until: None,
    level: None,
});
static CALLED: Condvar = Condvar::new();
static STARTS: Once = Once::new();

fn meter() -> Option<IAudioMeterInformation> {
    unsafe {
        let all: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = all.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        device.Activate(CLSCTX_ALL, None).ok()
    }
}

/// It is wanted from now on; `tells` is called for each new level.
pub(crate) fn hear_beat(tells: fn()) {
    let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
    heard.until = Some(Instant::now() + WANTED);
    drop(heard);
    CALLED.notify_one();
    STARTS.call_once(|| {
        crate::util::quietly(move || listen(tells));
    });
}
/// How loud it is now; None when Windows does not say.
pub(crate) fn beat() -> Option<f32> {
    HEARD.lock().unwrap_or_else(|e| e.into_inner()).level
}

fn listen(tells: fn()) {
    let _runtime = AudioRuntime::new();
    let mut loudness = crate::beats::Loudness::default();
    let (mut from, mut at) = (None, Instant::now());
    loop {
        let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
        let wanted = |heard: &Heard| heard.until.is_some_and(|until| Instant::now() < until);
        if !wanted(&heard) {
            // What was heard is not what will sound.
            heard.level = None;
            from = None;
            while !wanted(&heard) {
                heard = CALLED.wait(heard).unwrap_or_else(|e| e.into_inner());
            }
        }
        drop(heard);
        if from.is_none() || at.elapsed() > AGAIN {
            (from, at) = (meter(), Instant::now());
        }
        let peak = from
            .as_ref()
            .and_then(|meter: &IAudioMeterInformation| unsafe { meter.GetPeakValue() }.ok());
        // The PC of the tests has nothing to sound with; never in a published
        // Booki.
        #[cfg(debug_assertions)]
        let peak = std::env::var_os("BOOKI_BEAT").map_or(peak, |_| {
            let ms = crate::clock::now_ms() as f32;
            Some(0.35 + 0.3 * (ms / 170.0).sin().abs() * (ms / 1100.0).cos().abs())
        });
        let level = peak.map(|peak| loudness.hear(peak));
        let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
        let new = heard.level != level;
        heard.level = level;
        drop(heard);
        if new {
            tells();
        }
        std::thread::sleep(EACH);
    }
}
