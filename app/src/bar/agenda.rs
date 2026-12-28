//! The calendars the person shares with Booki by a link of theirs: read and
//! never written. Who has such a link reads the whole calendar, so it is kept
//! encrypted and apart from the settings, is never logged, does not go in what
//! is taken to another PC, and does not stay in the clipboard.
use super::ics::{self, Event};
use super::words::days_of;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

/// Nobody has more, and each is a request.
const MOST: usize = 4;
/// Of years of a busy one.
const LARGEST: u64 = 12 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
struct Kept {
    link: String,
    name: String,
}

#[derive(Default)]
struct Book {
    kept: Option<Vec<Kept>>,
    /// What each had the last time it could be read.
    had: HashMap<String, Vec<Event>>,
    busy: bool,
    trouble: Option<&'static str>,
}
static BOOK: Mutex<Option<Book>> = Mutex::new(None);

/// What Settings shows of them: never their links.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Told {
    pub names: Vec<String>,
    pub busy: bool,
    /// The word for what went wrong with the last one.
    pub trouble: Option<&'static str>,
}

fn path() -> std::path::PathBuf {
    crate::config::config_dir().join("calendars.json")
}
fn with<T>(act: impl FnOnce(&mut Book) -> T) -> T {
    let mut book: MutexGuard<Option<Book>> = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    act(book.get_or_insert_with(Book::default))
}
impl Book {
    fn all(&mut self) -> &mut Vec<Kept> {
        self.kept.get_or_insert_with(|| {
            let bytes = crate::sealed::read(&path()).unwrap_or_default();
            serde_json::from_slice(&bytes).unwrap_or_default()
        })
    }
    fn keep(&mut self) -> Result<(), &'static str> {
        let all = self.all();
        if all.is_empty() {
            return crate::snapshot::remove(&path()).map_err(|_| "agenda.err.kept");
        }
        let bytes = serde_json::to_vec(all).map_err(|_| "agenda.err.kept")?;
        crate::sealed::write(&path(), &bytes).map_err(|error| {
            log::warn!("calendars: they were not kept: {error}");
            "agenda.err.kept"
        })
    }
}

pub(crate) fn told() -> Told {
    with(|book| Told {
        names: book.all().iter().map(|one| one.name.clone()).collect(),
        busy: book.busy,
        trouble: book.trouble,
    })
}
pub(crate) fn any() -> bool {
    with(|book| !book.all().is_empty())
}

/// The link as it is asked for. None: it is not one, or it is not private on
/// its way.
fn clean(link: &str) -> Option<String> {
    let link = link.trim();
    let low = link.to_ascii_lowercase();
    // Only for the tests; never in a published Booki.
    if cfg!(debug_assertions) && low.starts_with("http://127.0.0.1:") {
        return Some(link.into());
    }
    let rest = ["https://", "webcals://", "webcal://"]
        .iter()
        .find(|start| low.starts_with(**start))
        .map(|start| &link[start.len()..])?;
    let host = rest.split(['/', '?', '#']).next()?;
    let odd = |c: char| c.is_whitespace() || c.is_control() || c == '"' || c == '<';
    let good = host.contains('.') && !host.contains('@') && !rest.contains(odd);
    (good && rest.len() < 2000).then(|| format!("https://{rest}"))
}

fn agent() -> ureq::Agent {
    static ONE: OnceLock<ureq::Agent> = OnceLock::new();
    let make = || {
        let how = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(25)))
            // It is never asked for in the open, wherever it is sent to.
            .https_only(!cfg!(debug_assertions));
        crate::reach::agent(how.build())
    };
    ONE.get_or_init(make).clone()
}

/// What a link has now. The reason is one of ours: the ones of who asks may
/// have the link in them.
fn ask(link: &str) -> Result<ics::Calendar, &'static str> {
    let mut answer = agent().get(link).call().map_err(|error| match error {
        ureq::Error::StatusCode(401 | 403 | 404 | 410) => "agenda.err.shut",
        _ => "agenda.err.offline",
    })?;
    let mut bytes = Vec::new();
    let body = answer.body_mut().as_reader();
    let read = body.take(LARGEST + 1).read_to_end(&mut bytes);
    read.map_err(|_| "agenda.err.offline")?;
    if bytes.len() as u64 > LARGEST {
        return Err("agenda.err.other");
    }
    ics::read(&String::from_utf8_lossy(&bytes)).ok_or("agenda.err.other")
}

/// From a week ago to a week from now: the days a card can show.
fn near(calendar: &ics::Calendar) -> Vec<Event> {
    let now = crate::clock::local_now();
    let part = |range: std::ops::Range<usize>| now.date[range].parse().unwrap_or(1);
    let today = days_of(part(0..4), part(5..7), part(8..10));
    #[cfg(windows)]
    let here = crate::win::platform::local_minutes;
    // Only to run its tests elsewhere: UTC.
    #[cfg(not(windows))]
    let here = |world| world;
    calendar.between([today - 7, today + 8], here)
}

fn gathered(book: &mut Book) -> Vec<Event> {
    let links: Vec<String> = book.all().iter().map(|one| one.link.clone()).collect();
    book.had.retain(|link, _| links.contains(link));
    let mut all: Vec<Event> = book.had.values().flatten().cloned().collect();
    all.sort_by(|a, b| (a.day, a.at, &a.text).cmp(&(b.day, b.at, &b.text)));
    // The same thing is often in two of them.
    all.dedup();
    all
}

/// All of them, read again; and whether every one could be. Slow.
pub(crate) fn look() -> (Vec<Event>, bool) {
    let links: Vec<String> = with(|book| book.all().iter().map(|one| one.link.clone()).collect());
    let mut well = true;
    for pair in links.chunks(2) {
        let current = with(|book| {
            book.all()
                .iter()
                .map(|entry| entry.link.clone())
                .collect::<Vec<_>>()
        });
        std::thread::scope(|scope| {
            let pending: Vec<_> = pair
                .iter()
                .filter(|link| current.contains(link))
                .map(|link| {
                    (
                        link,
                        scope.spawn(move || ask(link).map(|calendar| near(&calendar))),
                    )
                })
                .collect();
            for (link, job) in pending {
                match job.join().unwrap_or(Err("agenda.err.read")) {
                    Ok(events) => {
                        with(|book| book.had.insert(link.clone(), events));
                    }
                    // What it had before is still the best that is known.
                    Err(why) => {
                        log::warn!("calendars: one could not be read ({why})");
                        well = false;
                    }
                }
            }
        });
    }
    (with(gathered), well)
}

/// One more, if it can be read. Slow.
pub(crate) fn add(link: &str) -> Vec<Event> {
    let done = (|| {
        let clean = clean(link).ok_or("agenda.err.shape")?;
        // It came by the clipboard, where any program could still read it.
        crate::clipboard::clip_forget(link.trim());
        crate::win::take_off_clipboard(link.trim());
        if with(|book| book.all().iter().filter(|one| one.link != clean).count()) >= MOST {
            return Err("agenda.err.many");
        }
        let calendar = ask(&clean)?;
        let events = near(&calendar);
        let name = match calendar.name.trim() {
            "" => {
                let host = clean.split('/').nth(2).unwrap_or_default();
                host.trim_start_matches("www.").to_string()
            }
            name => name.chars().take(60).collect(),
        };
        with(|book| {
            let before = book.all().clone();
            book.all().retain(|one| one.link != clean);
            book.all().push(Kept {
                link: clean.clone(),
                name,
            });
            if let Err(why) = book.keep() {
                book.kept = Some(before);
                return Err(why);
            }
            book.had.insert(clean, events);
            Ok(())
        })
    })();
    with(|book| {
        (book.busy, book.trouble) = (false, done.err());
        gathered(book)
    })
}
/// It is about to be read: Settings says so.
pub(crate) fn begins() -> bool {
    with(|book| !std::mem::replace(&mut book.busy, true))
}
/// What was wrong is not said while another one is written.
pub(crate) fn hush() {
    with(|book| book.trouble = None);
}

pub(crate) fn remove(nth: usize) -> Vec<Event> {
    with(|book| {
        if nth < book.all().len() {
            let removed = book.all().remove(nth);
            book.trouble = book.keep().err();
            if book.trouble.is_some() {
                book.all().insert(nth, removed);
            }
        }
        gathered(book)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_link_that_is_private_on_its_way_is_taken() {
        let good = "https://calendar.example.com/private-abc/basic.ics";
        assert_eq!(clean(good).as_deref(), Some(good));
        let other = "  webcal://calendar.example.com/a.ics ";
        assert_eq!(
            clean(other).as_deref(),
            Some("https://calendar.example.com/a.ics")
        );
        for bad in [
            "",
            "http://calendar.example.com/a.ics",
            "file:///c:/a.ics",
            "https://",
            "https://localhost/a.ics",
            "https://who@example.com/a.ics",
            "https://example.com/a b.ics",
            "calendar",
        ] {
            assert_eq!(clean(bad), None, "{bad}");
        }
    }
}
