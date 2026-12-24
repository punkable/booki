//! What the Collector saves: a queue that lasts while Booki is open, one thing
//! at a time, and its panel. Links and paths are never written anywhere.
use super::gauge::{button, label, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::Words;
use serde_json::Value;
use std::path::Path;

/// As many as there can be, done or not.
const MOST: usize = 50;
const LONGEST: usize = 8192;
/// Its panel when it is not on the dock.
pub(crate) const COLLECTOR: &str = "__collector";

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Fetch {
    Add,
    Mode(&'static str),
    Cancel(u32),
    Again(u32),
    Clear,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum State {
    Waits,
    Runs,
    /// It was told to stop, and has not yet.
    Stops,
    Done,
    Stopped,
    Failed,
}
impl State {
    fn ended(self) -> bool {
        matches!(self, Self::Done | Self::Stopped | Self::Failed)
    }
}

/// What is wanted, and where.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Wish {
    pub url: String,
    pub format: String,
    pub quality: String,
    pub folder: String,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Job {
    pub id: u32,
    pub wish: Wish,
    pub state: State,
    /// None while nobody knows how much there is.
    pub percent: Option<f32>,
    pub title: String,
    pub path: String,
    pub error: String,
}

#[derive(Default)]
pub(crate) struct Fetches {
    pub jobs: Vec<Job>,
    last: u32,
}

impl Fetches {
    /// They go to the end. False when there is no room.
    pub(crate) fn add(&mut self, wishes: Vec<Wish>) -> bool {
        let waiting = self.jobs.iter().filter(|job| !job.state.ended()).count();
        if waiting + wishes.len() > MOST {
            return false;
        }
        // The oldest that ended make room.
        while self.jobs.len() + wishes.len() > MOST {
            let Some(at) = self.jobs.iter().position(|job| job.state.ended()) else {
                return false;
            };
            self.jobs.remove(at);
        }
        for wish in wishes {
            self.last += 1;
            self.jobs.push(Job {
                id: self.last,
                wish,
                state: State::Waits,
                percent: None,
                title: String::new(),
                path: String::new(),
                error: String::new(),
            });
        }
        true
    }

    /// The next one, when nothing is being saved. It begins.
    pub(crate) fn next(&mut self) -> Option<Job> {
        if self
            .jobs
            .iter()
            .any(|job| matches!(job.state, State::Runs | State::Stops))
        {
            return None;
        }
        let job = self.jobs.iter_mut().find(|job| job.state == State::Waits)?;
        job.state = State::Runs;
        Some(job.clone())
    }

    fn job(&mut self, id: u32) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|job| job.id == id)
    }

    /// What is said while it is saved. What comes late changes nothing.
    pub(crate) fn progress(&mut self, said: &Value) {
        let id = said["id"].as_str().and_then(number);
        let Some(job) = id.and_then(|id| self.job(id)) else {
            return;
        };
        if job.state != State::Runs || !matches!(said["state"].as_str(), Some("start" | "progress"))
        {
            return;
        }
        let percent = said["percent"].as_f64().unwrap_or(0.0) as f32;
        job.percent = (percent >= 0.0).then(|| percent.min(99.0));
        if let Some(title) = said["title"].as_str().filter(|title| !title.is_empty()) {
            job.title = title.into();
        }
    }

    pub(crate) fn ended(&mut self, id: u32, done: Result<String, String>) {
        let Some(job) = self.job(id) else {
            return;
        };
        match done {
            Ok(path) => {
                job.path = path;
                job.percent = Some(100.0);
                job.state = State::Done;
            }
            // The notch can stop it too.
            Err(why) if job.state == State::Stops || why == "download cancelled" => {
                job.state = State::Stopped;
            }
            Err(why) => {
                job.error = why;
                job.state = State::Failed;
            }
        }
    }

    /// True when what is being saved has to be told to stop.
    pub(crate) fn cancel(&mut self, id: u32) -> bool {
        let Some(job) = self.job(id) else {
            return false;
        };
        match job.state {
            State::Waits => job.state = State::Stopped,
            State::Runs => {
                job.state = State::Stops;
                return true;
            }
            _ => {}
        }
        false
    }
    pub(crate) fn again(&mut self, id: u32) -> bool {
        let wish = self
            .job(id)
            .filter(|job| matches!(job.state, State::Failed | State::Stopped));
        let wish = wish.map(|job| job.wish.clone());
        wish.is_some_and(|wish| self.add(vec![wish]))
    }
    pub(crate) fn clear(&mut self) {
        self.jobs.retain(|job| !job.state.ended());
    }
}

/// How the engine calls one, and which one that is.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn called(id: u32) -> String {
    format!("booki-bar-{id}")
}
fn number(id: &str) -> Option<u32> {
    id.strip_prefix("booki-bar-")?.parse().ok()
}

/// The part of an address that says whose it is, without who enters.
fn host(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or(url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    let bare = host.split(':').next()?;
    (!bare.is_empty() && !host.contains('@')).then_some(bare)
}

/// A link that can be saved: nothing else is ever asked for.
pub(crate) fn link(text: &str) -> Option<String> {
    let text = text.trim();
    let at = text.find("://")?;
    let url = format!("{}{}", text[..at].to_ascii_lowercase(), &text[at..]);
    let plain =
        url.len() <= LONGEST && !url.contains(|c: char| c.is_whitespace() || c.is_control());
    (plain && host(&url).is_some()).then_some(url)
}

const FILES: [&str; 38] = [
    "pdf", "zip", "7z", "rar", "tar", "gz", "exe", "msi", "iso", "dmg", "apk", "png", "jpg",
    "jpeg", "gif", "webp", "avif", "svg", "bmp", "mp3", "wav", "flac", "ogg", "m4a", "mp4", "mkv",
    "mov", "webm", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "txt", "csv", "epub",
];
const GALLERIES: [&str; 12] = [
    "pin.it",
    "imgur.com",
    "deviantart.com",
    "artstation.com",
    "flickr.com",
    "danbooru.donmai.us",
    "e621.net",
    "pixiv.net",
    "behance.net",
    "tumblr.com",
    "bsky.app",
    "pinterest.",
];

/// What a link most likely is: a file, images, or anything else.
pub(crate) fn kind_of(url: &str) -> &'static str {
    let Some(host) = host(url).map(str::to_lowercase) else {
        return "media";
    };
    let path = url.split("://").nth(1).unwrap_or("");
    let path = path.split(['?', '#']).next().unwrap_or("");
    let path = path.find('/').map_or("", |at| &path[at..]);
    let end = path
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'));
    if end.is_some_and(|(_, end)| end == "torrent" || FILES.contains(&end.to_lowercase().as_str()))
    {
        return "file";
    }
    let of = |site: &str| host == site || host.ends_with(&format!(".{site}"));
    let gallery = GALLERIES.iter().any(|site| match site.strip_suffix('.') {
        Some(name) => host.split('.').any(|part| part == name),
        None => of(site),
    });
    let gallery = gallery
        || (of("instagram.com") && path.starts_with("/p/"))
        || (of("reddit.com") && path.starts_with("/gallery/"))
        || ((of("x.com") || of("twitter.com")) && path.contains("/photo/"));
    if gallery {
        "gallery"
    } else {
        "media"
    }
}

/// How the person likes them saved.
#[derive(Clone, Default)]
pub(crate) struct Taste {
    pub format: String,
    pub quality: String,
    pub folder: String,
}

/// The links that were written, one in each line; or what is wrong.
pub(crate) fn wishes(text: &str, mode: &str, taste: &Taste) -> Result<Vec<Wish>, &'static str> {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let all: Option<Vec<String>> = lines.map(link).collect();
    let all = all.filter(|all| !all.is_empty()).ok_or("perr.link")?;
    if all.len() > MOST {
        return Err("refine.queueFull");
    }
    let quality = match taste.quality.as_str() {
        known @ ("1080" | "720") => known,
        _ => "best",
    };
    let wish = |url: String| {
        let format = match (mode, kind_of(&url)) {
            ("auto" | "", "media") if taste.format == "audio" => "audio",
            ("auto" | "", "media") => "video",
            ("auto" | "", kind) => kind,
            (mode, _) => mode,
        };
        Wish {
            format: format.into(),
            quality: quality.into(),
            folder: taste.folder.clone(),
            url,
        }
    };
    Ok(all.into_iter().map(wish).collect())
}

/// The panel while it is open.
#[derive(Default)]
pub(crate) struct Form {
    /// Empty: by what each link is.
    pub mode: &'static str,
    pub error: Option<&'static str>,
    /// The program that saves is not here yet.
    pub lacks: bool,
    pub tall: f32,
}

impl Form {
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        jobs: &[Job],
        measure: &dyn Fn(&str) -> f32,
        words: &Words,
    ) -> f32 {
        let does = |what: Fetch| Act::Fetch(what);
        if self.lacks {
            cells.push(Cell::new([PAD, y, INNER, 92.0], Look::Told(1), ""));
            let place = [PAD + 40.0, y + 8.0, INNER - 52.0, 36.0];
            let look = said(12.0, false, false, false);
            cells.push(Cell::new(place, look, words.get("dl.needs")));
            let says = words.get("dev.enable");
            let place = [PAD + 40.0, y + 52.0, measure(says) + 34.0, 30.0];
            let act = Act::Settings(Some("plugins".into()));
            cells.push(button(place, "", Kind::Primary, says).does(act));
            y += 102.0;
        }
        let tall = (self.tall + 24.0).clamp(74.0, 200.0);
        cells.push(Cell::new(
            [PAD, y, INNER, tall],
            Look::Paper,
            words.get("dl.paste"),
        ));
        y += tall + 8.0;
        if let Some(why) = self.error {
            cells.push(Cell::new([PAD, y, INNER, 20.0], Look::Bad, words.get(why)));
            y += 26.0;
        }
        let mode = if self.mode.is_empty() {
            "auto"
        } else {
            self.mode
        };
        let mut x = PAD;
        for (id, key) in [
            ("auto", "refine.auto"),
            ("video", "dl.video"),
            ("audio", "dl.audio"),
            ("file", "refine.file"),
            ("gallery", "refine.gallery"),
        ] {
            let says = words.get(key);
            let wide = (measure(says) + 24.0).min(INNER);
            if x + wide > PAD + INNER {
                (x, y) = (PAD, y + 34.0);
            }
            let on = id == mode;
            let look = Look::Button {
                glyph: "",
                kind: if on { Kind::Primary } else { Kind::Plain },
            };
            let cell = Cell::new([x, y, wide, 28.0], look, says).chosen(on);
            cells.push(cell.does(does(Fetch::Mode(id))));
            x += wide + 6.0;
        }
        y += 40.0;
        let add = [PAD, y, INNER, 34.0];
        let says = words.get("refine.addQueue");
        cells.push(button(add, "download", Kind::Primary, says).does(does(Fetch::Add)));
        y += 44.0;
        let ended = jobs.iter().any(|job| job.state.ended());
        if ended {
            let says = words.get("refine.clear");
            let wide = measure(says) + 24.0;
            let place = [PAD + INNER - wide, y - 2.0, wide, 26.0];
            cells.push(button(place, "", Kind::Quiet, says).does(does(Fetch::Clear)));
        }
        y = label(cells, y, words.get("refine.queue"));
        if jobs.is_empty() {
            return nothing(cells, y, words.get("refine.session"));
        }
        // The latest over the others.
        for job in jobs.iter().rev() {
            y = row(cells, y, job, words);
        }
        y
    }
}

fn row(cells: &mut Vec<Cell>, y: f32, job: &Job, words: &Words) -> f32 {
    let does = |what: Fetch| Act::Fetch(what);
    let file = Path::new(&job.path)
        .file_name()
        .and_then(|name| name.to_str());
    let name = match (job.title.as_str(), file) {
        ("", Some(file)) => file,
        ("", None) => host(&job.wish.url).unwrap_or(""),
        (title, _) => title,
    };
    let state = match job.state {
        State::Waits => words.get("refine.queued").to_string(),
        State::Stops => words.get("refine.cancelling").into(),
        State::Stopped => words.get("refine.cancelled").into(),
        State::Done => words.get("dl.done").into(),
        State::Failed => job.error.clone(),
        State::Runs => job
            .percent
            .map_or("…".into(), |percent| format!("{percent:.0}%")),
    };
    let runs = job.state == State::Runs;
    let bad = job.state == State::Failed;
    let tall = 50.0 + if runs { 10.0 } else { 0.0 } + if bad { 16.0 } else { 0.0 };
    cells.push(Cell::new([PAD, y, INNER, tall], Look::Plate, ""));
    let mut tools: Vec<(&'static str, &str, Act)> = Vec::new();
    match job.state {
        State::Waits | State::Runs => {
            tools.push(("x", words.get("refine.cancel"), does(Fetch::Cancel(job.id))));
        }
        State::Failed | State::Stopped => {
            tools.push((
                "refresh",
                words.get("focus.retry"),
                does(Fetch::Again(job.id)),
            ));
        }
        State::Done if !job.path.is_empty() => {
            let path = || job.path.clone();
            tools.push(("copy", words.get("stack.copyPath"), Act::Copy(path())));
            tools.push(("folder", words.get("dl.open"), Act::Location(path())));
            let open = Act::Launch(path(), Vec::new());
            tools.push(("external", words.get("refine.openFile"), open));
        }
        _ => {}
    }
    let mut end = PAD + INNER - 8.0;
    for (glyph, says, act) in tools {
        end -= 30.0;
        let place = [end, y + 10.0, 30.0, 30.0];
        cells.push(Cell::new(place, Look::Icon(glyph), says).does(act));
    }
    let room = end - PAD - 20.0;
    let place = [PAD + 12.0, y + 7.0, room, 18.0];
    cells.push(Cell::new(place, said(13.0, true, false, false), name));
    let place = [PAD + 12.0, y + 26.0, room, if bad { 34.0 } else { 17.0 }];
    cells.push(Cell::new(place, said(12.0, false, true, false), state));
    if runs {
        let place = [PAD + 12.0, y + 48.0, INNER - 24.0, 5.0];
        let part = job.percent.unwrap_or(0.0) / 100.0;
        cells.push(Cell::new(place, Look::Bar(part, None), ""));
    }
    y + tall + 8.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn wish(url: &str) -> Wish {
        wishes(url, "auto", &Taste::default()).unwrap().remove(0)
    }

    #[test]
    fn a_link_is_told_from_what_is_not_one() {
        for good in ["https://a.b/c", " HTTP://a.b ", "https://a.b:8080/x?y=1"] {
            assert!(link(good).is_some(), "{good}");
        }
        for bad in [
            "",
            "a.b/c",
            "file:///c:/x",
            "https://",
            "https://me:secret@a.b/",
            "https://a.b/c d",
            "javascript://a",
        ] {
            assert!(link(bad).is_none(), "{bad}");
        }
        assert_eq!(
            wishes("https://a.b\nnot one", "auto", &Taste::default()),
            Err("perr.link")
        );
        assert_eq!(wishes(" \n", "auto", &Taste::default()), Err("perr.link"));
        let many = "https://a.b\n".repeat(51);
        assert_eq!(
            wishes(&many, "auto", &Taste::default()),
            Err("refine.queueFull")
        );
    }

    #[test]
    fn each_link_is_saved_as_what_it_is() {
        for (url, kind) in [
            ("https://a.b/file.PDF?x=1", "file"),
            ("https://a.b/x.torrent", "file"),
            ("https://es.pinterest.com/pin/1", "gallery"),
            ("https://www.instagram.com/p/abc", "gallery"),
            ("https://www.instagram.com/reel/abc", "video"),
            ("https://notimgur.com/a", "video"),
            ("https://a.b.com", "video"),
        ] {
            assert_eq!(wish(url).format, kind, "{url}");
        }
        let taste = Taste {
            format: "audio".into(),
            quality: "720".into(),
            ..Default::default()
        };
        let all = wishes("https://a.b/c\nhttps://a.b/c.zip", "", &taste).unwrap();
        assert_eq!(
            (all[0].format.as_str(), all[1].format.as_str()),
            ("audio", "file")
        );
        assert_eq!(all[0].quality, "720");
        assert_eq!(
            wishes("https://a.b/c.zip", "gallery", &taste).unwrap()[0].format,
            "gallery"
        );
    }

    #[test]
    fn one_at_a_time_and_what_comes_late_changes_nothing() {
        let mut all = Fetches::default();
        assert!(all.add(vec![wish("https://a.b/1"), wish("https://a.b/2")]));
        let first = all.next().unwrap();
        assert!(all.next().is_none(), "one is being saved");
        let said = |id: u32, percent: f32| json!({ "id": called(id), "state": "progress", "percent": percent, "title": "T" });
        all.progress(&said(first.id, 40.0));
        assert_eq!(
            (all.jobs[0].percent, all.jobs[0].title.as_str()),
            (Some(40.0), "T")
        );
        all.progress(&said(first.id, -1.0));
        assert_eq!(all.jobs[0].percent, None);
        all.progress(&said(2, 80.0));
        assert_eq!(all.jobs[1].percent, None, "it has not begun");
        assert!(all.cancel(first.id));
        all.progress(&said(first.id, 90.0));
        assert_eq!(all.jobs[0].percent, None);
        assert!(all.next().is_none(), "it has not stopped yet");
        all.ended(first.id, Err("killed".into()));
        assert_eq!(all.jobs[0].state, State::Stopped);
        let second = all.next().unwrap();
        all.ended(second.id, Err("no way".into()));
        assert_eq!(all.jobs[1].state, State::Failed);
        assert!(all.again(second.id));
        all.clear();
        assert_eq!(all.jobs.len(), 1);
        assert!(
            !all.cancel(3) && all.jobs[0].state == State::Stopped,
            "one that waits just goes"
        );
    }

    #[test]
    fn there_is_room_for_fifty_and_the_old_ones_give_it() {
        let mut all = Fetches::default();
        let fifty = || {
            (0..50)
                .map(|n| wish(&format!("https://a.b/{n}")))
                .collect::<Vec<_>>()
        };
        assert!(all.add(fifty()));
        assert!(!all.add(vec![wish("https://a.b/x")]));
        let one = all.next().unwrap();
        all.ended(one.id, Ok("C:/x.mp4".into()));
        assert!(all.add(vec![wish("https://a.b/x")]));
        assert_eq!(all.jobs.len(), 50);
        assert!(all.jobs.iter().all(|job| job.id != one.id));
    }
}
