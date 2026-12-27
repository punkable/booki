//! What the notch opens into: what is going on, who is at work and the files
//! left on it. Small first, all of it for who stays.
use super::pill::{Glance, Lets, Sight};
use super::sheet::{Act, Cell, Kind, Look, Sheet};
use super::tiles::{stand, Picture};
use super::words::{Now, Words};
use crate::colour::Rgb;
use std::time::Instant;

pub(crate) const RADIUS: f32 = 24.0;
const WIDE: f32 = 336.0;
const FILES: usize = 6;
const GREEN: Rgb = [63, 169, 95];
const RED: Rgb = [229, 72, 77];

/// An agent at work.
#[derive(serde::Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Agent {
    pub provider: String,
    pub state: String,
    pub since: i64,
}

impl Agent {
    /// One that does nothing is none.
    pub(crate) fn of(now: &crate::opencode::Activity) -> Option<Self> {
        ["working", "error"].contains(&now.state).then(|| Self {
            provider: now.provider.into(),
            state: now.state.into(),
            since: now.since,
        })
    }
    fn says(&self, words: &Words, clock: i64) -> String {
        let time = super::minds::lasted(clock - self.since);
        match self.state.as_str() {
            "error" => format!("{} · {time}", words.get("opencode.stopped")),
            _ => words.with("opencode.working", "time", &time),
        }
    }
}

pub(crate) use crate::file_tray::TrayFile as Kept;

/// The first row of it.
#[derive(Clone, Default, PartialEq, Debug)]
struct Now1 {
    big: bool,
    title: String,
    sub: String,
    mark: Option<&'static str>,
    /// How far something is, and in which colour.
    bar: Option<(f32, Option<Rgb>)>,
    song: bool,
    cancels: Option<String>,
}

fn clock_of(seconds: i64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl Sight {
    fn now_shown(&self, words: &Words, now: Instant, clock: i64, date: &Now) -> Option<Now1> {
        let big = |title: String, key: &str, bar| Now1 {
            big: true,
            title,
            sub: words.get(key).into(),
            bar,
            ..Default::default()
        };
        let level = |level: f32| format!("{}%", level.round());
        let song = || {
            self.recent_song(now).map(|media| {
                let named = !media.title.is_empty();
                Now1 {
                    title: if named { &media.title } else { &media.artist }.clone(),
                    sub: if let Some(left) = self.song_left(now).filter(|_| media.film()) {
                        words.with("notch.left", "time", &super::minds::lasted(left))
                    } else if named {
                        media.artist.clone()
                    } else {
                        String::new()
                    },
                    bar: self.song_part(now).map(|part| (part, None)),
                    song: true,
                    ..Default::default()
                }
            })
        };
        let using = |names: String| {
            let (camera, microphone) = self.used();
            Now1 {
                title: names,
                sub: words
                    .get(match (camera, microphone) {
                        (true, true) => "notch.captureBoth",
                        (true, false) => "notch.captureCamera",
                        _ => "notch.captureMic",
                    })
                    .into(),
                mark: Some(if camera { "camera" } else { "mic" }),
                ..Default::default()
            }
        };
        let shown = match self.going_on(now, clock) {
            Some(Glance::Volume { level: at, muted }) => {
                let part = if muted { 0.0 } else { at / 100.0 };
                let title = if muted {
                    words.get("notch.muted").into()
                } else {
                    level(at)
                };
                Some(big(title, "w.volume", Some((part, None))))
            }
            Some(Glance::Charging(at)) => Some(big(
                level(at),
                "notch.charging",
                Some((at / 100.0, Some(GREEN))),
            )),
            Some(Glance::Battery(at)) => Some(big(
                level(at),
                "notch.batteryLow",
                Some((at / 100.0, Some(RED))),
            )),
            Some(Glance::Timer { left, part }) => {
                Some(big(clock_of(left), "w.focus", Some((part, None))))
            }
            Some(Glance::Done) => Some(Now1 {
                big: true,
                title: words.get("focus.finished").into(),
                sub: match &self.next_task {
                    Some(task) => words.with("notch.nextTask", "task", task),
                    None => words.get("notch.takeBreak").into(),
                },
                ..Default::default()
            }),
            Some(Glance::Download { percent, failed }) => {
                let (id, title) = self.loading.clone().unwrap_or_default();
                let named = Some(title).filter(|title| !title.is_empty());
                Some(Now1 {
                    title: named.unwrap_or_else(|| words.get("w.collector").into()),
                    sub: match percent {
                        _ if failed => words.get("dl.failed").into(),
                        Some(percent) => level(percent),
                        None => words.get("overhaul.loading").into(),
                    },
                    mark: Some("download"),
                    bar: Some(if failed {
                        (1.0, Some(RED))
                    } else {
                        (percent.unwrap_or(0.0) / 100.0, None)
                    }),
                    cancels: Some(id).filter(|id| !failed && !id.is_empty()),
                    ..Default::default()
                })
            }
            Some(Glance::Capture { names, .. }) => Some(using(names)),
            Some(Glance::Song { .. }) => song(),
            Some(Glance::Tray(_) | Glance::Rest(_)) | None => None,
        };
        if shown.is_some() {
            return shown;
        }
        if let Some(song) = song() {
            return Some(song);
        }
        if self.capturing().is_some() {
            return Some(using(self.users()));
        }
        if self.keeps_files() || self.has_agents() {
            return None;
        }
        if let Some(rest) = &self.rest {
            return Some(Now1 {
                title: rest.name.clone(),
                sub: rest.more.clone(),
                mark: Some(rest.glyph),
                ..Default::default()
            });
        }
        Some(Now1 {
            big: true,
            title: words.time(date, "auto", false),
            sub: words.date(date),
            ..Default::default()
        })
    }

    /// The card, laid out.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn card(
        &self,
        words: &Words,
        now: Instant,
        clock: i64,
        date: &Now,
        cover: Option<Picture>,
        small: bool,
        blip: bool,
    ) -> Sheet {
        let shown = self.now_shown(words, now, clock, date);
        let agents = self.has_agents();
        let files = self.keeps_files();
        let mut cells = Vec::new();
        let words_at = |at, size, bold, quiet, middle, text: &str| {
            let look = Look::Words {
                size,
                bold,
                quiet,
                middle,
            };
            Cell::new(at, look, text)
        };
        let (wide, mut y) = if small { (232.0, 0.0) } else { (WIDE, 0.0) };
        if let Some(shown) = &shown {
            let tall = if small { 42.0 } else { 62.0 };
            let mut left = if small { 8.0 } else { 10.0 };
            let mut right = wide - 12.0;
            let face = if small { 28.0 } else { 42.0 };
            if shown.song {
                let at = [left, (tall - face) / 2.0, face, face];
                cells.push(Cell::new(at, Look::Cover(cover), ""));
                left += face + if small { 10.0 } else { 12.0 };
            } else if let Some(mark) = shown.mark {
                let side = if small { 26.0 } else { 34.0 };
                let at = [left + 2.0, (tall - side) / 2.0, side, side];
                cells.push(Cell::new(at, Look::Chip(mark), ""));
                left += side + 14.0;
            }
            let (film, lets) = self.plays();
            if shown.song && lets >= Lets::Keys {
                let playing = self.playing();
                let play = if playing { "media:pause" } else { "media:play" };
                let side = if small { 28.0 } else { 34.0 };
                let mut key = |glyph, says: &str, what, side: f32, quiet| {
                    right -= side;
                    let at = [right, (tall - side) / 2.0, side, side];
                    let look = Look::Round(glyph, quiet);
                    cells.push(Cell::new(at, look, words.get(says)).does(Act::Song(what)));
                    right -= 2.0;
                };
                if !small && !film {
                    key("media:next", "w.next", "next", 28.0, true);
                }
                key(play, "w.playPause", "toggle", side, false);
                if !small && !film {
                    key("media:prev", "w.prev", "prev", 28.0, true);
                }
                right -= 6.0;
            } else if let Some(id) = shown.cancels.as_ref().filter(|_| !small) {
                let asks = self.stops.is_some_and(|until| now < until);
                let side = if asks { 96.0 } else { 34.0 };
                right -= side;
                let at = [right, 14.0, side, 34.0];
                let sure = Look::Button {
                    glyph: "",
                    kind: Kind::Danger,
                };
                let stop = match asks {
                    true => Cell::new(at, sure, words.get("notch.cancelSure")),
                    false => Cell::new(
                        at,
                        Look::Round("x", false),
                        words.get("notch.cancelDownload"),
                    ),
                };
                cells.push(stop.does(Act::CancelDownload(id.clone())));
                right -= 8.0;
            }
            let room = right - left;
            let bar = shown.bar.filter(|_| !small);
            if shown.big && !small {
                left += 6.0;
                let room = room - 10.0;
                if bar.is_some() {
                    let title = [left, 12.0, 90.0, 24.0];
                    cells.push(words_at(title, 18.0, true, false, false, &shown.title));
                    let sub = [left + 90.0, 16.0, room - 90.0, 18.0];
                    let sub = Cell::new(sub, Look::Side, shown.sub.as_str());
                    cells.push(sub);
                } else {
                    let title = [left, 10.0, room, 24.0];
                    cells.push(words_at(title, 18.0, true, false, true, &shown.title));
                    let sub = [left, 34.0, room, 17.0];
                    cells.push(words_at(sub, 12.0, false, true, true, &shown.sub));
                }
                if let Some((part, colour)) = bar {
                    let at = [left, 39.0, room, 10.0];
                    cells.push(Cell::new(at, Look::Bar(part, colour), ""));
                }
            } else if small {
                let at = [left, 0.0, room, tall];
                let middle = shown.big;
                cells.push(words_at(at, 13.0, true, false, middle, &shown.title));
            } else {
                let lines = 1 + usize::from(!shown.sub.is_empty());
                let long = lines as f32 * 17.0 + if bar.is_some() { 9.0 } else { 0.0 };
                let mut top = (tall - long) / 2.0;
                let title = [left, top, room, 17.0];
                cells.push(words_at(title, 13.0, true, false, false, &shown.title));
                top += 17.0;
                if !shown.sub.is_empty() {
                    let sub = [left, top, room, 16.0];
                    cells.push(words_at(sub, 11.5, false, true, false, &shown.sub));
                    top += 16.0;
                }
                if let Some((part, colour)) = bar {
                    let at = [left, top + 1.0, room, 12.0];
                    let mut bar = Cell::new(at, Look::Bar(part, colour), words.get("media.seek"));
                    if shown.song && lets == Lets::All {
                        bar = bar.does(Act::Seek);
                    }
                    cells.push(bar);
                }
            }
            y = tall;
        }
        let alone = shown.is_none();
        let line = |cells: &mut Vec<Cell>, y: f32| {
            if y > 0.0 {
                cells.push(Cell::new([0.0, y, wide, 1.0], Look::Line, ""));
            }
        };
        if agents && (alone || !small) {
            let tall = if alone { 42.0 } else { 36.0 };
            line(&mut cells, y);
            for agent in self.agents.iter().take(1) {
                let place = [12.0, y, wide - 32.0, tall];
                let look = Look::Agent {
                    glyph: "ai-opencode",
                    colour: None,
                    state: if agent.state == "error" { 2 } else { 0 },
                };
                cells.push(Cell::new(place, look, agent.says(words, clock)));
            }
            y += tall;
        }
        if files && (!small || (alone && !agents)) {
            line(&mut cells, y);
            let tall = if small { 42.0 } else { 48.0 };
            let top = y + (tall - 34.0) / 2.0;
            let paths = || {
                self.tray
                    .iter()
                    .map(|file| file.path.clone())
                    .collect::<Vec<_>>()
            };
            let mut x = 10.0;
            let count = self.tray.len().to_string();
            let all = Cell::new(
                [x, top, 40.0, 34.0],
                Look::Grip(count),
                words.get("notch.trayAll"),
            );
            // "*" is all of them.
            cells.push(all.does(Act::Close).of("*"));
            x += 44.0;
            let mut end = wide - 38.0;
            let clear = Cell::new(
                [end, top, 28.0, 34.0],
                Look::Icon("x"),
                words.get("notch.trayClear"),
            );
            cells.push(clear.does(Act::Untray(None)));
            if blip {
                end -= 34.0;
                let at = [end, top, 32.0, 34.0];
                let send = Cell::new(at, Look::Icon("send"), words.get("blip.send"));
                cells.push(send.does(Act::Blip(paths(), None)));
            }
            for file in self.tray.iter().take(FILES) {
                if x + 34.0 > end - 2.0 {
                    break;
                }
                let picture = if file.folder {
                    Picture::Of(file.path.clone())
                } else {
                    Picture::Thumb(file.path.clone(), false)
                };
                let kind = if file.folder { "folder" } else { "file" };
                let look = Look::Small(picture, stand(&file.name, &file.path, kind));
                let one = Cell::new([x, top, 34.0, 34.0], look, file.name.as_str());
                let opens = Act::Launch(file.path.clone(), Vec::new());
                cells.push(one.does(opens).of(file.path.as_str()));
                x += 36.0;
            }
            y += tall;
        }
        Sheet {
            title: "card".into(),
            size: [wide, y.max(42.0)],
            cells,
            ..Default::default()
        }
    }

    /// Files are over it: keep them here, or take them to the dock.
    pub(crate) fn places(words: &Words, over: Option<bool>) -> Sheet {
        let half = WIDE / 2.0 - 12.0;
        let one = |x: f32, glyph, key: &str, on| {
            let at = [x, 8.0, half, 46.0];
            Cell::new(at, Look::Place(glyph), words.get(key)).chosen(on)
        };
        Sheet {
            title: "places".into(),
            size: [WIDE, 62.0],
            cells: vec![
                one(8.0, "tray", "notch.trayKeep", over == Some(false)),
                one(
                    WIDE / 2.0 + 4.0,
                    "dock",
                    "notch.trayDock",
                    over == Some(true),
                ),
            ],
            ..Default::default()
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::super::words::{tests::NOW, words};
    use super::*;
    use serde_json::json;

    fn shown(sight: &Sight, small: bool) -> Sheet {
        let words = words("en");
        sight.card(words, Instant::now(), 10_000_000, &NOW, None, small, true)
    }
    fn says(sheet: &Sheet) -> Vec<&str> {
        let names = sheet.cells.iter().map(|cell| cell.name.as_str());
        names.filter(|name| !name.is_empty()).collect()
    }
    fn sight() -> Sight {
        let mut sight = Sight::default();
        sight.wide = true;
        sight
    }
    fn song() -> Sight {
        let mut sight = self::sight();
        let media = json!({ "title": "Song", "artist": "Band", "playing": true, "position_ms": 30_000, "duration_ms": 120_000, "can_seek": true });
        sight.media(serde_json::from_value(media).ok(), Instant::now());
        sight
    }

    #[test]
    fn a_song_has_its_buttons_and_can_be_moved_along() {
        let sight = song();
        let card = shown(&sight, false);
        assert_eq!(says(&card)[..3], ["Next", "Play / pause", "Previous"]);
        let bar = |card: &Sheet| {
            let mut all = card.cells.iter();
            let bar = all.find(|cell| matches!(cell.look, Look::Bar(..)));
            let bar = bar.expect("it says how far it is");
            assert!(matches!(bar.look, Look::Bar(part, None) if (0.24..0.27).contains(&part)));
            bar.act.clone()
        };
        // Nobody takes a film elsewhere without wanting to.
        assert_eq!(bar(&card), None);
        let small = shown(&sight, true);
        assert_eq!(small.size, [232.0, 42.0]);
        assert_eq!(says(&small), ["Play / pause", "Song"]);
        let mut sight = sight;
        sight.live.insert("song".into(), json!("all"));
        assert_eq!(bar(&shown(&sight, false)), Some(Act::Seek));
        sight.live.insert("song".into(), json!("see"));
        let card = shown(&sight, false);
        assert_eq!(bar(&card), None);
        assert!(card.cells.iter().all(|cell| cell.act.is_none()));
        assert!(shown(&sight, true)
            .cells
            .iter()
            .all(|cell| cell.act.is_none()));
    }

    #[test]
    fn a_film_says_how_long_is_left_and_no_button_takes_it_elsewhere() {
        let mut sight = self::sight();
        let media = json!({ "title": "A film", "artist": "A player", "playing": true, "position_ms": 2_850_000, "duration_ms": 7_200_000, "can_seek": true });
        sight.media(serde_json::from_value(media).ok(), Instant::now());
        let card = shown(&sight, false);
        assert_eq!(
            says(&card),
            [
                "Play / pause",
                "A film",
                "1 h 12 min left",
                "Position in the song"
            ]
        );
        // What is let of songs is not let of films, nor the other way round.
        sight.live.insert("song".into(), json!("all"));
        assert!(shown(&sight, false)
            .cells
            .iter()
            .all(|cell| cell.act != Some(Act::Seek)));
        sight.live.insert("film".into(), json!("all"));
        assert!(shown(&sight, false)
            .cells
            .iter()
            .any(|cell| cell.act == Some(Act::Seek)));
        sight.live.insert("film".into(), json!("off"));
        assert!(!says(&shown(&sight, false)).contains(&"A film"));
        // The switch of before was for both.
        sight.live.clear();
        sight.live.insert("media".into(), json!(false));
        assert!(!says(&shown(&sight, false)).contains(&"A film"));
        sight.live.insert("film".into(), json!("see"));
        assert!(says(&shown(&sight, false)).contains(&"A film"));
    }

    #[test]
    fn a_download_is_not_stopped_by_one_click() {
        let (mut sight, now) = (self::sight(), Instant::now());
        let goes = crate::plugin_tools::DownloadEvent {
            id: "d".into(),
            title: "A game".into(),
            state: crate::plugin_tools::Goes::On,
            percent: 40.0,
            ..Default::default()
        };
        sight.download(&goes, now);
        let stop = |sight: &Sight| {
            let card = shown(sight, false);
            let stop = card.cells.into_iter();
            let mut stop = stop.filter(|cell| matches!(cell.act, Some(Act::CancelDownload(_))));
            stop.next().expect("it can be stopped")
        };
        assert_eq!(stop(&sight).name, "Cancel the download");
        sight.stops = Some(now + std::time::Duration::from_secs(4));
        assert_eq!(stop(&sight).name, "Cancel it?");
        sight.stops = Some(now);
        assert_eq!(stop(&sight).name, "Cancel the download");
    }

    #[test]
    fn agents_and_files_go_below_and_alone_they_are_all_there_is() {
        let mut sight = song();
        let agent = |state: &'static str| {
            let since = 10_000_000 - 65 * 60_000;
            let provider = "opencode";
            Agent::of(&crate::opencode::Activity {
                provider,
                state,
                since,
            })
        };
        sight.agents_shown = true;
        assert_eq!(agent("idle"), None);
        sight.agents = agent("working").into_iter().collect();
        assert_eq!(shown(&sight, false).size[1], 98.0);
        assert_eq!(
            says(&shown(&sight, false)).last(),
            Some(&"Working · 1 h 5 min")
        );
        let kept = |n: usize| Kept {
            path: format!("C:\\{n}.txt"),
            name: format!("{n}.txt"),
            folder: false,
        };
        let mut sight = self::sight();
        sight.tray = (0..9).map(kept).collect();
        let files = shown(&sight, false);
        assert_eq!(files.size, [WIDE, 48.0]);
        for (n, cell) in files.cells.iter().enumerate() {
            for other in &files.cells[n + 1..] {
                let ([x, _, w, _], [ox, _, ow, _]) = (cell.at, other.at);
                assert!(x + w <= ox || ox + ow <= x, "{cell:?} {other:?}");
            }
        }
    }

    #[test]
    fn with_nothing_going_on_it_is_a_clock() {
        let card = shown(&sight(), false);
        assert_eq!(says(&card).len(), 2);
    }
}
