//! Readings that change all the time and only matter while someone sees them:
//! the load of the PC, Wi-Fi, Bluetooth and the battery of each device. The dock says which are on the
//! screen; with none, or with the display off, this thread sleeps.
use crate::{connectivity, device_battery, metrics, win};
use serde::Serialize;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Shown {
    Stats,
    Wifi,
    Bluetooth,
    Devices,
}

impl Shown {
    const ALL: [Self; 4] = [Self::Stats, Self::Wifi, Self::Bluetooth, Self::Devices];

    /// Windows announces Wi-Fi changes; the rest of its looks follow the signal.
    fn every(self) -> Duration {
        match self {
            Self::Stats => Duration::from_millis(2400),
            Self::Wifi => Duration::from_secs(30),
            Self::Bluetooth => Duration::from_secs(15),
            // Batteries move slowly, and asking wakes a wireless mouse up.
            Self::Devices => Duration::from_secs(30),
        }
    }
}

const NAME_SOON: Duration = Duration::from_secs(3);

enum Wake {
    Show(Vec<Shown>),
    Look(Shown),
}

static WAKE: OnceLock<Mutex<Sender<Wake>>> = OnceLock::new();

fn send(wake: Wake) {
    if let Some(tx) = WAKE.get() {
        let _ = tx.lock().map(|tx| tx.send(wake));
    }
}

/// Which of them are on the screen now.
#[tauri::command]
pub(crate) fn follow_readings(kinds: Vec<Shown>) {
    follow(0, kinds);
}

/// The page (0) and the bar that Rust draws (1) each show their own.
pub(crate) fn follow(who: usize, kinds: Vec<Shown>) {
    static WANTED: Mutex<[Vec<Shown>; 2]> = Mutex::new([Vec::new(), Vec::new()]);
    let mut wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner());
    if wanted[who] == kinds {
        return;
    }
    wanted[who] = kinds;
    let mut all = Vec::new();
    for kind in wanted.concat() {
        if !all.contains(&kind) {
            all.push(kind);
        }
    }
    send(Wake::Show(all));
}

/// A device was plugged in, paired or woke up with the PC.
#[cfg(windows)]
pub(crate) fn devices_moved() {
    send(Wake::Look(Shown::Devices));
}

/// When each reading is due. Pure, so the pace can be tested.
#[derive(Default)]
struct Plan {
    shown: Vec<Shown>,
    due: [Option<Instant>; 4],
    /// When the batteries may be asked again, on the screen or not.
    devices_rest: Option<Instant>,
}

impl Plan {
    /// What comes on the screen is read at once; what stays keeps its pace. The
    /// batteries keep it too when a dock that hides itself comes and goes.
    fn show(&mut self, shown: Vec<Shown>, now: Instant) {
        for kind in Shown::ALL {
            let slot = &mut self.due[kind as usize];
            let first = match (kind, self.devices_rest) {
                (Shown::Devices, Some(rest)) => now.max(rest),
                _ => now,
            };
            *slot = shown.contains(&kind).then(|| slot.unwrap_or(first));
        }
        self.shown = shown;
    }
    fn look(&mut self, kind: Shown, at: Instant) {
        if self.shown.contains(&kind) {
            self.due[kind as usize] = Some(at);
        }
    }
    fn take(&mut self, now: Instant, slowdown: u32) -> Vec<Shown> {
        let mut out = Vec::new();
        for kind in Shown::ALL {
            if self.due[kind as usize].is_some_and(|due| due <= now) {
                let next = now + kind.every() * slowdown;
                self.due[kind as usize] = Some(next);
                if kind == Shown::Devices {
                    self.devices_rest = Some(next);
                }
                out.push(kind);
            }
        }
        out
    }
    fn next(&self) -> Option<Instant> {
        self.due.iter().flatten().min().copied()
    }
}

fn environment() -> (bool, u32) {
    #[cfg(windows)]
    {
        use std::sync::atomic::Ordering;
        (
            win::system_events::DISPLAY_ON.load(Ordering::Relaxed),
            // Energy Saver: half as often.
            1 + u32::from(win::system_events::energy_saver()),
        )
    }
    #[cfg(not(windows))]
    {
        (true, 1)
    }
}

pub(crate) fn start(app: &AppHandle) {
    let (tx, rx) = channel();
    if WAKE.set(Mutex::new(tx)).is_err() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || run(&app, &rx));
}

fn run(app: &AppHandle, wake: &Receiver<Wake>) {
    let mut plan = Plan::default();
    let mut watching_wifi = false;
    let mut wifi = None;
    let mut bluetooth = None;
    loop {
        let (display, slowdown) = environment();
        if display {
            for kind in plan.take(Instant::now(), slowdown) {
                match kind {
                    // The load is never twice the same.
                    Shown::Stats => {
                        let _ = app.emit("booki://stats-changed", metrics::system_stats_now());
                    }
                    Shown::Wifi => {
                        if !watching_wifi {
                            watching_wifi = true;
                            win::watch_wifi(|| send(Wake::Look(Shown::Wifi)));
                        }
                        let now = win::wifi_status();
                        if now.connected && now.ssid.is_empty() {
                            // Just joined: Windows gives the name a moment later.
                            plan.look(Shown::Wifi, Instant::now() + NAME_SOON);
                        }
                        offer(app, "booki://wifi-changed", &mut wifi, now);
                    }
                    // Seconds long when a device sleeps: on a thread of its own.
                    Shown::Devices => device_battery::look_soon(app),
                    Shown::Bluetooth => offer(
                        app,
                        "booki://bluetooth-changed",
                        &mut bluetooth,
                        connectivity::Radio {
                            on: win::bluetooth_radio(None),
                        },
                    ),
                }
            }
        }
        let message = match plan.next() {
            None => wake.recv().map_err(|_| RecvTimeoutError::Disconnected),
            // With the display off, look now and then whether it is back.
            Some(_) if !display => wake.recv_timeout(Duration::from_secs(1)),
            Some(due) => wake.recv_timeout(due.saturating_duration_since(Instant::now())),
        };
        match message {
            Ok(Wake::Show(shown)) => plan.show(shown, Instant::now()),
            Ok(Wake::Look(kind)) => plan.look(kind, Instant::now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn offer<T: Serialize + Clone + PartialEq>(
    app: &AppHandle,
    event: &str,
    last: &mut Option<T>,
    now: T,
) {
    if last.as_ref() != Some(&now) {
        let _ = app.emit(event, now.clone());
        *last = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_shown_is_read_and_at_its_own_pace() {
        let start = Instant::now();
        let mut plan = Plan::default();
        assert_eq!(plan.next(), None, "nothing on the screen, nothing to do");
        plan.show(vec![Shown::Stats, Shown::Wifi], start);
        assert_eq!(plan.take(start, 1), [Shown::Stats, Shown::Wifi]);
        let later = start + Duration::from_secs(3);
        assert_eq!(plan.take(later, 1), [Shown::Stats]);
        // The dock is drawn again: what was already shown is not read early.
        plan.show(vec![Shown::Stats, Shown::Wifi], later);
        assert!(plan.take(later, 1).is_empty());
        plan.look(Shown::Wifi, later);
        plan.look(Shown::Bluetooth, later);
        assert_eq!(plan.take(later, 1), [Shown::Wifi]);
        plan.show(Vec::new(), later);
        assert_eq!(plan.next(), None);
    }

    #[test]
    fn batteries_are_not_asked_again_each_time_the_dock_comes_out() {
        let start = Instant::now();
        let mut plan = Plan::default();
        plan.show(vec![Shown::Devices], start);
        assert_eq!(plan.take(start, 1), [Shown::Devices]);
        for second in 1..10 {
            let now = start + Duration::from_secs(second);
            plan.show(Vec::new(), now);
            plan.show(vec![Shown::Devices], now);
            assert!(plan.take(now, 1).is_empty());
        }
        assert_eq!(plan.next(), Some(start + Shown::Devices.every()));
    }

    #[test]
    fn energy_saver_halves_the_pace() {
        let start = Instant::now();
        let mut plan = Plan::default();
        plan.show(vec![Shown::Stats], start);
        plan.take(start, 2);
        assert_eq!(plan.next(), Some(start + Shown::Stats.every() * 2));
    }
}
