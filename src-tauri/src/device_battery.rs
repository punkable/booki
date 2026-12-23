//! The battery of headsets, mice, keyboards and controllers, remembered.
//!
//! One look asks several sources (Windows, Logitech receivers, HeadsetControl)
//! and any of them can stay silent for a moment: a mouse asleep on its receiver
//! does not answer, and neither does a tool that is busy. Silence is not a
//! disconnect. This keeps what is known of each device, changes it only when a
//! reading says otherwise, and tells the pages only when something changed.
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DeviceBattery {
    pub name: String,
    pub level: u8,
    /// Where the reading came from: "bluetooth", "logitech" or a plugin id
    /// such as "headsetcontrol", so the widget can say so.
    pub source: &'static str,
    /// What the device is, for its icon: "headset", "mouse", "keyboard",
    /// "gamepad" or "other".
    pub kind: &'static str,
    /// Charging right now, when the source says so (HeadsetControl does).
    pub charging: bool,
    /// Later readings have agreed with this level. The first one after Booki
    /// starts can be a stray one: it is shown, but no alarm is raised for it.
    pub settled: bool,
    /// Left, right and case, for earbuds that tell them apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<[Option<u8>; 3]>,
}

/// What one look brought.
#[derive(Default, Debug)]
pub struct Look {
    pub found: Vec<DeviceBattery>,
    /// Sources that could not be asked: they say nothing about their devices.
    pub silent: Vec<&'static str>,
    /// Devices still paired that did not answer: asleep, or switched off.
    pub asleep: Vec<String>,
}

/// A device that stops answering is believed for this long. A mouse left alone
/// sleeps for hours and its battery does not move meanwhile.
const ASLEEP: Duration = Duration::from_secs(8 * 3600);
/// Looks in a row without a device before it counts as gone.
const GONE_AFTER: u8 = 2;
/// Two sources measure the same battery differently. The better one keeps a
/// device for this long after its last answer.
const LOYAL: Duration = Duration::from_secs(600);
/// A battery moves slowly: more than this between two looks is a stray reading
/// until as many as `AGREE` in a row say the same.
const JUMP: u8 = 8;
const AGREE: u8 = 3;
/// After this long without an answer any level is possible.
const LONG_AGO: Duration = Duration::from_secs(1800);

struct Known {
    device: DeviceBattery,
    answered: Instant,
    missed: u8,
    /// Readings that agreed with the level shown.
    agreed: u8,
    /// A level far from the one shown, and how many looks have brought it.
    odd: Option<(u8, u8)>,
}

#[derive(Default)]
struct Book {
    known: Vec<Known>,
    read: bool,
}

impl Book {
    fn list(&self) -> Vec<DeviceBattery> {
        let mut list: Vec<_> = self.known.iter().map(|k| k.device.clone()).collect();
        list.sort_by(|a, b| a.level.cmp(&b.level).then(a.name.cmp(&b.name)));
        list
    }

    fn note(&mut self, look: Look, now: Instant) {
        self.read = true;
        let Look {
            found,
            silent,
            asleep,
        } = look;
        self.known.retain_mut(|known| {
            let device = &known.device;
            if found.iter().any(|d| same(d, device)) || silent.contains(&device.source) {
                return true;
            }
            if asleep.contains(&device.name) {
                return now.duration_since(known.answered) < ASLEEP;
            }
            known.missed += 1;
            known.missed < GONE_AFTER
        });
        for device in merge(found) {
            match self.known.iter_mut().find(|k| same(&k.device, &device)) {
                Some(known) => {
                    let worse = precise(known.device.source) && !precise(device.source);
                    if worse && now.duration_since(known.answered) < LOYAL {
                        known.missed = 0;
                        continue;
                    }
                    known.update(device, now);
                }
                None => self.known.push(Known {
                    device: DeviceBattery {
                        settled: false,
                        ..device
                    },
                    answered: now,
                    missed: 0,
                    agreed: 0,
                    odd: None,
                }),
            }
        }
    }
}

impl Known {
    fn update(&mut self, mut device: DeviceBattery, now: Instant) {
        let shown = self.device.level;
        let level = device.level;
        // Plugged in or taken off the charger, or back after a long while.
        let anything = device.charging
            || self.device.charging
            || now.duration_since(self.answered) > LONG_AGO
            || device.source != self.device.source;
        if level.abs_diff(shown) <= JUMP || anything {
            self.odd = None;
            self.agreed = self.agreed.saturating_add(1);
        } else {
            let times = match self.odd {
                Some((odd, times)) if odd.abs_diff(level) <= JUMP => times + 1,
                _ => 1,
            };
            if times >= AGREE {
                self.odd = None;
                self.agreed = times;
            } else {
                self.odd = Some((level, times));
                device.level = shown;
            }
        }
        if device.level != shown {
            log::info!(
                "battery {}: {shown} -> {} ({})",
                device.name,
                device.level,
                device.source
            );
        }
        device.settled = self.agreed >= AGREE - 1;
        // The name it already has: a card may be waiting for it.
        device.name = std::mem::take(&mut self.device.name);
        self.device = device;
        self.answered = now;
        self.missed = 0;
    }
}

/// The name without what each source adds to it: "Logitech MX Keys Mini" from
/// one and "MX Keys Mini Keyboard" from another are one keyboard.
fn model(name: &str) -> String {
    let name = name.to_lowercase();
    let mut words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() > 1 && matches!(words[0], "logitech" | "logi") {
        words.remove(0);
    }
    while words.len() > 1
        && matches!(
            words[words.len() - 1],
            "keyboard" | "mouse" | "wireless" | "bluetooth" | "lightspeed"
        )
    {
        words.pop();
    }
    words.join(" ")
}

/// Sources that ask the device itself, over what Windows was once told.
fn precise(source: &str) -> bool {
    matches!(source, "logitech" | "airpods")
}

fn same(a: &DeviceBattery, b: &DeviceBattery) -> bool {
    a.name == b.name || model(&a.name) == model(&b.name)
}

/// One entry per device (it can appear once per profile, such as LE
/// and Classic). Logitech's own protocol is the steadiest reading for a device
/// it also shares over Bluetooth, so it wins; otherwise the lowest level does.
fn merge(mut list: Vec<DeviceBattery>) -> Vec<DeviceBattery> {
    list.sort_by_key(|d| (!precise(d.source), d.level));
    let mut out: Vec<DeviceBattery> = Vec::new();
    for device in list {
        match out.iter_mut().find(|known| same(known, &device)) {
            // A device that one source reports as charging is charging,
            // whichever reading is kept.
            Some(first) => first.charging |= device.charging,
            None => out.push(device),
        }
    }
    out
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);
/// One look at a time: two at once steal each other's answers from a receiver.
static LOOKING: Mutex<Option<Instant>> = Mutex::new(None);
static QUEUED: AtomicBool = AtomicBool::new(false);

fn with_book<T>(act: impl FnOnce(&mut Book) -> T) -> T {
    let mut book = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    act(book.get_or_insert_with(Book::default))
}

/// Ask every source and note the answers. Slow: seconds when nothing answers.
fn look() -> Vec<DeviceBattery> {
    let mut last = LOOKING.lock().unwrap_or_else(|e| e.into_inner());
    // Whoever waited for a look that has just finished has its answer.
    if last.map_or(true, |at| at.elapsed() > Duration::from_secs(2)) {
        let found = crate::win::device_batteries();
        with_book(|book| book.note(found, Instant::now()));
        *last = Some(Instant::now());
    }
    with_book(|book| book.list())
}

/// Look again away from the caller and tell the pages if anything changed.
pub(crate) fn look_soon(app: &AppHandle) {
    if QUEUED.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let before = with_book(|book| book.read.then(|| book.list()));
        let now = look();
        QUEUED.store(false, Ordering::Release);
        if before.as_ref() != Some(&now) {
            let _ = app.emit("booki://devices-changed", now);
        }
    });
}

/// Battery of the connected devices, lowest first. What is known comes back at
/// once; `fresh` (the refresh button) asks the devices again.
#[tauri::command]
pub(crate) async fn device_batteries(app: AppHandle, fresh: Option<bool>) -> Vec<DeviceBattery> {
    let known = with_book(|book| book.read.then(|| book.list()));
    if let (Some(known), false) = (&known, fresh.unwrap_or(false)) {
        return known.clone();
    }
    let now = crate::util::blocking(look).await.unwrap_or_default();
    if known.is_some_and(|known| known != now) {
        let _ = app.emit("booki://devices-changed", now.clone());
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, level: u8, source: &'static str) -> DeviceBattery {
        DeviceBattery {
            name: name.into(),
            level,
            source,
            kind: "other",
            charging: false,
            settled: true,
            parts: None,
        }
    }
    /// What is listed, without `settled`.
    fn levels(book: &Book) -> Vec<DeviceBattery> {
        let settled = |d| DeviceBattery { settled: true, ..d };
        book.list().into_iter().map(settled).collect()
    }
    fn found(devices: &[DeviceBattery]) -> Look {
        Look {
            found: devices.to_vec(),
            ..Look::default()
        }
    }

    #[test]
    fn a_sleeping_mouse_keeps_its_level() {
        let start = Instant::now();
        let mut book = Book::default();
        let mouse = device("MX Master 3S", 70, "logitech");
        book.note(found(std::slice::from_ref(&mouse)), start);
        let asleep = || Look {
            asleep: vec![mouse.name.clone()],
            ..Look::default()
        };
        for minute in 1..60 {
            book.note(asleep(), start + Duration::from_secs(60 * minute));
        }
        assert_eq!(levels(&book), vec![mouse.clone()]);
        book.note(asleep(), start + ASLEEP);
        assert!(book.list().is_empty(), "nobody has heard of it all day");
    }

    #[test]
    fn one_empty_answer_is_not_a_disconnect_and_two_are() {
        let now = Instant::now();
        let mut book = Book::default();
        let buds = device("Buds", 80, "bluetooth");
        book.note(found(std::slice::from_ref(&buds)), now);
        book.note(Look::default(), now);
        assert_eq!(levels(&book), vec![buds.clone()]);
        book.note(found(std::slice::from_ref(&buds)), now);
        book.note(Look::default(), now);
        assert_eq!(book.list().len(), 1, "an answer starts the count again");
        book.note(Look::default(), now);
        assert!(book.list().is_empty());
    }

    #[test]
    fn a_source_that_was_not_asked_says_nothing() {
        let now = Instant::now();
        let mut book = Book::default();
        book.note(
            found(&[
                device("Arctis", 60, "headsetcontrol"),
                device("Buds", 80, "bluetooth"),
            ]),
            now,
        );
        for _ in 0..5 {
            book.note(
                Look {
                    silent: vec!["headsetcontrol"],
                    ..Look::default()
                },
                now,
            );
        }
        assert_eq!(levels(&book), [device("Arctis", 60, "headsetcontrol")]);
    }

    #[test]
    fn a_keyboard_that_two_sources_measure_keeps_the_better_one() {
        let start = Instant::now();
        let mut book = Book::default();
        book.note(found(&[device("MX Keys Mini", 50, "logitech")]), start);
        // Logitech does not answer and Windows says something else.
        for second in [30, 60, 90, 120] {
            book.note(
                found(&[device("Logitech MX Keys Mini", 10, "bluetooth")]),
                start + Duration::from_secs(second),
            );
            assert_eq!(levels(&book), [device("MX Keys Mini", 50, "logitech")]);
        }
        // It has not answered for ten minutes: better Windows than nothing.
        book.note(
            found(&[device("Logitech MX Keys Mini", 10, "bluetooth")]),
            start + LOYAL,
        );
        assert_eq!(levels(&book), [device("MX Keys Mini", 10, "bluetooth")]);
    }

    #[test]
    fn a_level_that_dances_is_not_followed() {
        let mut book = Book::default();
        let mut shown = |level| {
            book.note(found(&[device("Keys", level, "bluetooth")]), Instant::now());
            (book.list()[0].level, book.list()[0].settled)
        };
        assert_eq!(
            shown(50),
            (50, false),
            "shown, but no alarm for one reading"
        );
        assert_eq!(shown(10), (50, false));
        assert_eq!(shown(49), (49, false));
        assert_eq!(shown(48), (48, true));
        for stray in [10, 90, 20, 5, 48, 100, 100] {
            assert_eq!(shown(stray), (48, true), "{stray}");
        }
        // Three in a row that agree are a real change.
        assert_eq!(shown(99), (99, true));
    }

    #[test]
    fn the_charger_moves_it_at_once() {
        let mut book = Book::default();
        let now = Instant::now();
        book.note(found(&[device("Mouse", 12, "logitech")]), now);
        let charging = DeviceBattery {
            charging: true,
            ..device("Mouse", 60, "logitech")
        };
        book.note(found(std::slice::from_ref(&charging)), now);
        assert_eq!(levels(&book), [charging]);
    }

    #[test]
    fn merge_keeps_one_lowest_reading_per_device() {
        let d = |name, level| device(name, level, "bluetooth");
        let merged = merge(vec![d("Buds", 80), d("Mouse", 40), d("Buds", 75)]);
        assert_eq!(merged, [d("Mouse", 40), d("Buds", 75)]);
    }
}
