//! The battery of headsets, mice, keyboards and controllers, remembered.
//!
//! One look asks several sources (Windows, Logitech receivers, HeadsetControl)
//! and any of them can stay silent for a moment: a mouse asleep on its receiver
//! does not answer, and neither does a tool that is busy. Silence is not a
//! disconnect. This keeps what is known of each device, changes it only when a
//! reading says otherwise, and tells the pages only when something changed. One
//! that is switched off stays known, with the last that was heard of it, also
//! after Booki is shut.
use crate::host::AppHandle;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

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
    /// Switched off or out of reach: its level is the last that was heard.
    pub away: bool,
    /// It is here and says nothing of its battery.
    pub mute: bool,
}

/// One that is paired over Bluetooth, whether it tells its battery or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Paired {
    pub name: String,
    pub kind: &'static str,
    pub connected: bool,
}

/// What one look brought.
#[derive(Default, Debug)]
pub struct Look {
    pub found: Vec<DeviceBattery>,
    /// Sources that could not be asked: they say nothing about their devices.
    pub silent: Vec<&'static str>,
    /// Devices still paired that did not answer: asleep, or switched off.
    pub asleep: Vec<String>,
    /// All that is paired over Bluetooth. None when it could not be asked.
    pub paired: Option<Vec<Paired>>,
}

/// A device that stops answering is believed for this long. A mouse left alone
/// sleeps for hours and its battery does not move meanwhile.
const ASLEEP: Duration = Duration::from_secs(8 * 3600);
/// A keyboard or a mouse over Bluetooth lets go of the PC while nobody uses it,
/// and is back with the first key: this long is only a rest.
const RESTS: Duration = Duration::from_secs(20 * 60);
/// One that nobody has seen for this long is not kept.
const FORGOTTEN: i64 = 60 * 86_400_000;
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
    /// The last time it was here, on the clock of the wall.
    seen: i64,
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
    /// Those here first, the emptiest before; then the rest, the last seen before.
    fn list(&self) -> Vec<DeviceBattery> {
        let mut list: Vec<&Known> = self.known.iter().collect();
        list.sort_by(|a, b| {
            let of = |one: &Known| {
                let device = &one.device;
                let late = if device.away { -one.seen } else { 0 };
                (device.away, device.mute, late, device.level)
            };
            of(a).cmp(&of(b)).then(a.device.name.cmp(&b.device.name))
        });
        list.into_iter().map(|known| known.device.clone()).collect()
    }

    fn note(&mut self, look: Look, now: Instant) {
        let clock = crate::clock::now_ms();
        self.read = true;
        let Look {
            found,
            silent,
            asleep,
            paired,
        } = look;
        let of = |name: &str| {
            let all = paired.iter().flatten();
            let mut alike = all.filter(|one| one.name == name || model(&one.name) == model(name));
            // The same one can be paired twice, one way and the other.
            let first = alike.next()?;
            Some(first.connected || alike.any(|one| one.connected))
        };
        self.known.retain_mut(|known| {
            let device = &mut known.device;
            if found.iter().any(|d| same(d, device)) || silent.contains(&device.source) {
                return true;
            }
            let idle = now.duration_since(known.answered);
            match of(&device.name) {
                Some(true) => {
                    (device.away, known.missed) = (false, 0);
                    (known.answered, known.seen) = (now, clock);
                }
                Some(false) => {
                    let rests = matches!(device.kind, "keyboard" | "mouse") && idle < RESTS;
                    device.away |= !rests;
                }
                // It was taken off the PC.
                None if paired.is_some() && device.source == "bluetooth" => return false,
                None if asleep.contains(&device.name) => device.away |= idle >= ASLEEP,
                None => {
                    known.missed = known.missed.saturating_add(1);
                    device.away |= known.missed >= GONE_AFTER;
                }
            }
            if device.away {
                device.charging = false;
            }
            clock - known.seen < FORGOTTEN
        });
        for device in merge(found) {
            match self.known.iter_mut().find(|k| same(&k.device, &device)) {
                Some(known) => {
                    let worse = precise(known.device.source) && !precise(device.source);
                    known.seen = clock;
                    if worse && !known.device.away && now.duration_since(known.answered) < LOYAL {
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
                    seen: clock,
                    answered: now,
                    missed: 0,
                    agreed: 0,
                    odd: None,
                }),
            }
        }
        // The ones that say nothing of their battery are here all the same.
        for one in paired.into_iter().flatten() {
            let known =
                |k: &Known| k.device.name == one.name || model(&k.device.name) == model(&one.name);
            // Of a telephone or a PC only that it is here says something.
            if self.known.iter().any(known) || (one.kind == "other" && !one.connected) {
                continue;
            }
            self.known.push(Known::kept(
                Kept {
                    name: one.name,
                    kind: one.kind.into(),
                    source: "bluetooth".into(),
                    mute: true,
                    seen: clock,
                    ..Default::default()
                },
                now,
            ));
            if let Some(new) = self.known.last_mut() {
                new.device.away = !one.connected;
            }
        }
    }

    fn keeps(&self) -> Vec<Kept> {
        let kept = self.known.iter().map(|known| Kept {
            name: known.device.name.clone(),
            kind: known.device.kind.into(),
            source: known.device.source.into(),
            level: known.device.level,
            parts: known.device.parts,
            mute: known.device.mute,
            seen: known.seen,
        });
        kept.collect()
    }
}

/// What is written down of each, for the next time Booki is opened.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
struct Kept {
    name: String,
    kind: String,
    source: String,
    level: u8,
    parts: Option<[Option<u8>; 3]>,
    mute: bool,
    seen: i64,
}

fn one_of(text: &str, all: &[&'static str], or: &'static str) -> &'static str {
    all.iter().find(|one| **one == text).copied().unwrap_or(or)
}

impl Known {
    /// Away until something says that it is here.
    fn kept(kept: Kept, now: Instant) -> Self {
        const KINDS: [&str; 4] = ["headset", "mouse", "keyboard", "gamepad"];
        const SOURCES: [&str; 3] = ["logitech", "airpods", "headsetcontrol"];
        Known {
            device: DeviceBattery {
                name: kept.name,
                level: kept.level.min(100),
                source: one_of(&kept.source, &SOURCES, "bluetooth"),
                kind: one_of(&kept.kind, &KINDS, "other"),
                charging: false,
                settled: false,
                parts: kept.parts,
                away: true,
                mute: kept.mute,
            },
            seen: kept.seen,
            answered: now,
            missed: GONE_AFTER,
            agreed: 0,
            odd: None,
        }
    }

    fn update(&mut self, mut device: DeviceBattery, now: Instant) {
        let shown = self.device.level;
        let level = device.level;
        // Plugged in or taken off the charger, or back after a long while.
        let anything = device.charging
            || self.device.away
            || self.device.mute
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

fn path() -> std::path::PathBuf {
    crate::config::config_dir().join("devices.json")
}

fn with_book<T>(act: impl FnOnce(&mut Book) -> T) -> T {
    let mut book = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    act(book.get_or_insert_with(|| {
        let bytes = std::fs::read(path()).unwrap_or_default();
        let kept: Vec<Kept> = serde_json::from_slice(&bytes).unwrap_or_default();
        let kept = kept.into_iter().filter(|one| !one.name.trim().is_empty());
        Book {
            known: kept
                .take(40)
                .map(|one| Known::kept(one, Instant::now()))
                .collect(),
            read: false,
        }
    }))
}

/// Written down when something but the hour is another one.
fn keep(all: Vec<Kept>) {
    static LAST: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let alike = |a: &Kept, b: &Kept| {
        let day = a.seen.abs_diff(b.seen) < 3_600_000;
        day && Kept {
            seen: b.seen,
            ..a.clone()
        } == *b
    };
    if all.len() == last.len() && all.iter().zip(last.iter()).all(|(a, b)| alike(a, b)) {
        return;
    }
    let bytes = serde_json::to_vec(&all).unwrap_or_default();
    match crate::snapshot::write_bytes(&path(), &bytes) {
        Ok(()) => *last = all,
        Err(error) => log::warn!("devices: they were not kept: {error}"),
    }
}

/// Ask every source and note the answers. Slow: seconds when nothing answers.
fn look() -> Vec<DeviceBattery> {
    let mut last = LOOKING.lock().unwrap_or_else(|e| e.into_inner());
    // Whoever waited for a look that has just finished has its answer.
    if last.is_none_or(|at| at.elapsed() > Duration::from_secs(2)) {
        let found = crate::win::device_batteries();
        keep(with_book(|book| {
            book.note(found, Instant::now());
            book.keeps()
        }));
        *last = Some(Instant::now());
    }
    with_book(|book| book.list())
}

/// Look again away from the caller and tell the pages if anything changed.
pub(crate) fn look_soon(app: &AppHandle) {
    if QUEUED.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = *app;
    crate::util::quietly(move || {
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
            away: false,
            mute: false,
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
        assert!(book.list()[0].away, "nobody has heard of it all day");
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
        let off = &book.list()[0];
        assert!(
            off.away && off.level == 80,
            "it is off, and what it had is known"
        );
        book.note(found(std::slice::from_ref(&buds)), now);
        assert!(!book.list()[0].away);
    }

    #[test]
    fn windows_knows_what_is_paired_and_what_is_on() {
        let start = Instant::now();
        let mut book = Book::default();
        let look = |all: &[(&str, &'static str, bool)], with: &[DeviceBattery]| Look {
            paired: Some(
                all.iter()
                    .map(|(name, kind, connected)| Paired {
                        name: (*name).into(),
                        kind,
                        connected: *connected,
                    })
                    .collect(),
            ),
            ..found(with)
        };
        let buds = device("Buds", 80, "bluetooth");
        let all = |buds, keys| {
            [
                ("Buds", "headset", buds),
                ("Keys", "keyboard", keys),
                ("Phone", "other", false),
            ]
        };
        book.note(look(&all(true, true), &[buds]), start);
        let names = |book: &Book| -> Vec<(String, bool, bool)> {
            let list = book.list().into_iter();
            list.map(|one| (one.name, one.away, one.mute)).collect()
        };
        let both = [
            ("Buds".to_string(), false, false),
            ("Keys".to_string(), false, true),
        ];
        assert_eq!(
            names(&book),
            both,
            "one says its battery and the other does not"
        );
        // Windows says that it is off: there is nothing to wait for.
        book.note(look(&all(false, false), &[]), start);
        assert_eq!(names(&book)[1], ("Buds".into(), true, false));
        assert!(!names(&book)[0].1, "a keyboard only rests");
        book.note(look(&all(false, false), &[]), start + RESTS);
        assert!(names(&book).iter().all(|one| one.1));
        // It comes back as it was after Booki is shut.
        let kept: Vec<Known> = book
            .keeps()
            .into_iter()
            .map(|one| Known::kept(one, start))
            .collect();
        let again = Book {
            known: kept,
            read: false,
        };
        assert_eq!(again.list().iter().map(|one| one.level).max(), Some(80));
        // Taken off the PC, nobody remembers it.
        book.note(look(&[], &[]), start + RESTS);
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
        let away = DeviceBattery {
            away: true,
            ..device("Buds", 80, "bluetooth")
        };
        assert_eq!(
            levels(&book),
            [device("Arctis", 60, "headsetcontrol"), away]
        );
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
