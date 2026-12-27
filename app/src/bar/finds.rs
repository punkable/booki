//! The launcher on the screen: what it is given to look through, and what is
//! done with what it finds.
use super::desk::{Anchor, Known};
use super::hands::Held;
use super::hunt::{Deed, FileHit, Hit, Hunt, Things};
use super::notes::{Button, Note, Tone};
use super::panel::{Panel, Used};
use super::pins;
use super::screen::{tell, Stage, Tell};
use super::sheet::Act;
use super::tiles::name_of;
use super::wishes::{self, Does, Later, Wish};
use super::words::words;
use super::writes::{self, Write, Wrote};
use crate::assistant::help::{help, wanted, Part};
use crate::config::PinnedApp;
use crate::host::{block_on, spawn};
use crate::{brain, native_text, win};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The last thing that was typed to look for files.
static SOUGHT: AtomicU32 = AtomicU32::new(0);
const COPIED: Duration = Duration::from_millis(700);
/// This long before, in milliseconds, it is said that the PC will be locked.
const WARNS: i64 = 30_000;
/// Later than this it is not done any more.
const LATE: i64 = 150_000;

/// The timer of a focus block, started or stopped.
fn toggle_timer(style: &mut Value, now: i64) {
    let ends = style["endsAt"].as_f64().map_or(0, |ends| ends as i64);
    if ends > now {
        style["remaining"] = json!((ends - now + 999) / 1000);
        style["endsAt"] = Value::Null;
        return;
    }
    let left = style["remaining"].as_f64().filter(|left| *left > 0.0);
    let minutes = style["minutes"].as_f64().filter(|minutes| *minutes > 0.0);
    let seconds = left.unwrap_or(minutes.unwrap_or(25.0) * 60.0);
    style["remaining"] = Value::Null;
    style["endsAt"] = json!(now + (seconds * 1000.0) as i64);
}

fn focus_of(pins: &[PinnedApp]) -> Option<&PinnedApp> {
    pins.iter().find_map(|pin| {
        let own = pin.widget.as_deref() == Some("focus");
        own.then_some(pin).or_else(|| focus_of(&pin.children))
    })
}

impl Stage {
    pub(super) fn open_hunt(&mut self) {
        let open = self.desk.hunt.is_some();
        self.close_panels();
        if open {
            return;
        }
        let next = self.comings.summon(Instant::now());
        self.follow(next);
        self.look_for_partners();
        self.ask_ready();
        let learns = self.cfg.usage_recommendations_enabled;
        let picks = || brain::read(|all| all.picks.clone());
        self.desk.hunt = Some(Hunt {
            picks: learns.then(picks),
            ..Default::default()
        });
        self.look_for_hits();
        std::thread::spawn(move || {
            let installed = block_on(crate::app_catalog::list_installed_apps(None));
            let installed = installed
                .into_iter()
                .flat_map(|group| group.items)
                .filter(|item| !item.is_dir)
                .map(|item| (item.name, item.path))
                .collect();
            let frequent = if learns {
                block_on(crate::launch::frequent_apps(Some(12)))
            } else {
                Vec::new()
            };
            let windows = win::list_windows();
            tell(Tell::Known(Known::Things(Things {
                installed,
                frequent: frequent
                    .into_iter()
                    .map(|app| (app.name, app.path))
                    .collect(),
                windows: windows
                    .into_iter()
                    .map(|window| (window.hwnd, window.title, window.exe))
                    .collect(),
                deeds: Vec::new(),
                likely: if learns {
                    crate::foresight::likely()
                } else {
                    Vec::new()
                },
                loaded: true,
            })));
            tell(Tell::Known(Known::Profiles(crate::profiles::seen_small())));
        });
    }

    pub(super) fn close_hunt(&mut self) {
        if self.desk.hunt.take().is_none() {
            return;
        }
        if let Some(panel) = &mut self.desk.hunt_panel {
            panel.hide();
        }
        self.pictures.forget_thumbs();
        self.see_busy();
    }

    /// Everything that can be done by name. A name says what it will do now.
    fn deeds(&self) -> Vec<Deed> {
        let words = words(native_text::current());
        let deed = |id: &str, glyph, name: &str| Deed {
            id: id.into(),
            glyph,
            name: words.get(name).into(),
            also: words.get(&format!("launcher.k.{id}")).into(),
        };
        let seen = &self.around.readings;
        let mut all = vec![
            deed("lock", "lock", "launcher.lock"),
            deed("sleep", "moon", "launcher.sleep"),
            if seen.quiet {
                deed("dnd", "bell", "launcher.dndOff")
            } else {
                deed("dnd", "moon", "launcher.dndOn")
            },
        ];
        if let Some((_, muted)) = seen.volume {
            let name = if muted {
                "launcher.unmute"
            } else {
                "launcher.mute"
            };
            all.push(deed("mute", "volume", name));
        }
        if let Some(media) = &seen.media {
            let glyph = if media.playing {
                "media:pause"
            } else {
                "media:play"
            };
            all.push(deed("media", glyph, "w.playPause"));
        }
        if let Some(pin) = focus_of(&self.cfg.pinned) {
            let ends = pin
                .style
                .as_ref()
                .and_then(|style| style["endsAt"].as_f64());
            let going = ends.is_some_and(|ends| ends as i64 > crate::clock::now_ms());
            all.push(if going {
                deed("focus", "media:pause", "launcher.focusPause")
            } else {
                deed("focus", "timer", "launcher.focusStart")
            });
        }
        if self.desk.hex.is_some() {
            all.push(deed("dictate", "mic", "hex.dictate"));
        }
        all.push(deed("audio", "sliders", "refine.audio"));
        all.push(deed("widgets", "grid", "refine.hub"));
        all.push(deed("settings", "settings", "m.settings"));
        let other = |name: &&String| **name != self.cfg.last_profile;
        let names = self.desk.profiles.iter().flatten().map(|one| &one.name);
        let used = self.cfg.uses("profiles");
        for name in names.filter(|_| used).filter(other) {
            all.push(Deed {
                id: format!("profile:{name}"),
                glyph: "sparkles",
                name: format!("{}: {name}", words.get("launcher.profile")),
                also: String::new(),
            });
        }
        for pin in self.cfg.pinned.iter().filter(|pin| pin.kind == "group") {
            all.push(Deed {
                id: format!("group:{}", pin.id),
                glyph: "folder",
                name: format!("{}: {}", words.get("refine.openGroup"), name_of(pin, words)),
                also: String::new(),
            });
        }
        all
    }

    /// Look again, as what is typed or what there is changed.
    pub(super) fn look_for_hits(&mut self) {
        let deeds = self.deeds();
        let words = words(native_text::current());
        let tallest = self.tallest();
        let (now, laters) = (self.said_at, self.laters.clone());
        let settings = serde_json::to_value(&self.cfg).unwrap_or_default();
        let Some(hunt) = &mut self.desk.hunt else {
            return;
        };
        hunt.things.deeds = deeds;
        hunt.now = Some(now);
        hunt.settings = settings;
        hunt.laters = laters;
        let helps =
            self.cfg.uses("assistant") || crate::assistant::help::wanted(&self.cfg, Part::Search);
        hunt.asks = helps && self.desk.chat.talk.ready == Some(true);
        let ready = self.desk.chat.talk.ready == Some(true);
        hunt.writes = ready && wanted(&self.cfg, Part::Write);
        hunt.look(&self.cfg.pinned, words);
        let measure = |text: &str, size: f32, weight: i32| {
            self.paint.wide(text, super::paint::Type::new(size, weight))
        };
        let sheet = hunt.sheet(words, self.cfg.focus_if_running, tallest, &measure);
        let anchor = self.middle_of_bar();
        self.present(|desk| &mut desk.hunt_panel, sheet, anchor, (false, false));
    }

    pub(super) fn known_things(&mut self, things: Things) {
        if let Some(hunt) = &mut self.desk.hunt {
            hunt.things = things;
            self.look_for_hits();
        }
    }

    pub(super) fn found_files(&mut self, query: String, files: Vec<FileHit>) {
        let asked = |hunt: &&mut Hunt| hunt.query.trim() == query;
        if let Some(hunt) = self.desk.hunt.as_mut().filter(asked) {
            hunt.files = (query, files);
            self.look_for_hits();
        }
    }

    pub(super) fn hunt_hands(&mut self) {
        let Some(panel) = &mut self.desk.hunt_panel else {
            return;
        };
        for used in panel.hear(&self.paint) {
            match used {
                Used::Wrote(text) => self.typed(text),
                Used::Entered(_) if self.wrote_hunt() => self.write(Write::Copy),
                Used::Entered(held) => self.take_hit(0, held),
                Used::Act(_, Act::Write(what), _) => self.write(what),
                // Out of what was written first, and then of it all.
                Used::Close if self.wrote_hunt() => {
                    if let Some(hunt) = &mut self.desk.hunt {
                        (hunt.wrote, hunt.copied) = (None, false);
                    }
                    self.look_for_hits();
                }
                Used::Act(_, Act::Result(at), held) => self.take_hit(at, held),
                // It stays: the size of the icons is not chosen at once.
                Used::Act(_, Act::Tune(key, value), _) => self.tune(key, value),
                Used::Act(..) | Used::Close | Used::Away => self.close_hunt(),
                _ => {}
            }
        }
        let over = |hunt: &Hunt| hunt.copied;
        if self.desk.hunt.as_ref().is_some_and(over)
            && self.desk.copied_at.is_some_and(|at| at.elapsed() >= COPIED)
        {
            self.close_hunt();
        }
    }

    fn typed(&mut self, text: String) {
        let words = words(native_text::current());
        let Some(hunt) = &mut self.desk.hunt else {
            return;
        };
        hunt.query = text;
        hunt.copied = false;
        hunt.wrote = None;
        let query = hunt.query.trim().to_string();
        let files = hunt.wants_files(words);
        if let Some(panel) = &mut self.desk.hunt_panel {
            panel.scroll_to(0.0);
        }
        self.look_for_hits();
        let asked = SOUGHT.fetch_add(1, Ordering::AcqRel) + 1;
        if files {
            std::thread::spawn(move || {
                // More letters are on their way: only the last is looked for.
                std::thread::sleep(Duration::from_millis(140));
                if SOUGHT.load(Ordering::Acquire) != asked {
                    return;
                }
                let found = block_on(crate::file_search::search_files(query.clone()));
                let files = found
                    .into_iter()
                    .map(|file| FileHit {
                        name: file.name,
                        path: file.path,
                        place: file.place,
                        folder: file.is_dir,
                    })
                    .collect();
                tell(Tell::Known(Known::Found(query, files)));
            });
        }
    }

    fn take_hit(&mut self, at: usize, held: Held) {
        let Some(hunt) = &mut self.desk.hunt else {
            return;
        };
        let Some(hit) = hunt.hits.get(at).cloned() else {
            return;
        };
        if let Hit::Answer(answer) = &hit {
            hunt.copied = win::set_clipboard_text(&answer.copy);
            self.desk.copied_at = Some(Instant::now());
            return self.look_for_hits();
        }
        match hit {
            Hit::Ask(_) if hunt.thinks => return,
            Hit::Ask(text) => return self.ask_for(text),
            Hit::Write(text) => return self.write_for(text),
            Hit::Wish(wish) => {
                self.close_hunt();
                self.comings.done(Instant::now());
                return self.grant(wish);
            }
            Hit::Planned(later) => {
                self.not_later(later.id);
                return self.look_for_hits();
            }
            Hit::Tune(tune, value) if tune.kind == wishes::Kind::Flag => {
                return self.tune(tune.key, tune.step(&value, 1));
            }
            Hit::Tune(tune, _) => {
                self.close_hunt();
                return super::open_prefs(Some(tune.page.into()));
            }
            _ => {}
        }
        hunt.learn(&hit);
        if let Some(picks) = hunt.picks.clone() {
            brain::change(|all| {
                all.picks = picks;
                true
            });
            // One of the dock is at hand already.
            if let Hit::App {
                path,
                pinned: false,
                folder: false,
                ..
            } = &hit
            {
                let path = path.clone();
                std::thread::spawn(move || crate::habits::seek(path));
            }
        }
        self.close_hunt();
        self.comings.done(Instant::now());
        match hit {
            Hit::Answer(_)
            | Hit::Ask(_)
            | Hit::Write(_)
            | Hit::Wish(_)
            | Hit::Tune(..)
            | Hit::Planned(_) => {}
            Hit::Deed(deed) => self.do_deed(&deed.id),
            Hit::Window { path, .. } | Hit::App { path, .. } | Hit::File(FileHit { path, .. })
                if held.ctrl =>
            {
                spawn(crate::files::open_location(path));
            }
            Hit::Window { window, .. } => {
                win::focus_window(window);
            }
            Hit::App {
                open: Some(window), ..
            } if self.cfg.focus_if_running && !held.shift => {
                win::focus_window(window);
            }
            Hit::App { path, args, .. } => self.run(Act::Launch(path, args), held),
            Hit::File(file) => self.run(Act::Launch(file.path, Vec::new()), held),
        }
    }

    // ─────────────────────────── Written for them ───────────────────────────

    fn wrote_hunt(&self) -> bool {
        let hunt = self.desk.hunt.as_ref();
        hunt.is_some_and(|hunt| hunt.wrote.is_some())
    }

    /// Something is to be written, and nothing was yet.
    fn write_for(&mut self, asked: String) {
        if let Some(hunt) = &mut self.desk.hunt {
            hunt.wrote = Some(Wrote {
                asked,
                ..Default::default()
            });
            self.ask_to_write(None);
        }
    }

    fn write(&mut self, what: Write) {
        let Some(hunt) = &mut self.desk.hunt else {
            return;
        };
        let Some(wrote) = hunt.wrote.as_ref().filter(|one| !one.thinks) else {
            return;
        };
        match what {
            // Nothing yet, for it failed: once more.
            Write::Copy if wrote.text.is_empty() => self.ask_to_write(None),
            Write::Copy => {
                hunt.copied = win::set_clipboard_text(&wrote.text);
                self.desk.copied_at = Some(Instant::now());
                self.look_for_hits();
            }
            what => self.ask_to_write(Some(what)),
        }
    }

    fn ask_to_write(&mut self, change: Option<Write>) {
        let wrote = self.desk.hunt.as_mut().and_then(|hunt| hunt.wrote.as_mut());
        let Some(wrote) = wrote else {
            return;
        };
        let about = writes::asks(wrote, change, native_text::current());
        wrote.thinks = true;
        wrote.number = SOUGHT.fetch_add(1, Ordering::AcqRel) + 1;
        let number = wrote.number;
        self.look_for_hits();
        spawn(async move {
            let answer = help(Part::Write, writes::RULES, about).await;
            tell(Tell::Known(Known::Wrote(number, answer)));
        });
    }

    pub(super) fn wrote_for(&mut self, number: u32, answer: Result<Value, String>) {
        let wrote = self.desk.hunt.as_mut().and_then(|hunt| hunt.wrote.as_mut());
        if let Some(wrote) = wrote.filter(|one| one.number == number) {
            wrote.answered(answer);
            self.look_for_hits();
        }
    }

    // ─────────────────────────── What is asked for ───────────────────────────

    /// First whether it is something Booki can do; the rest is for the talk.
    fn ask_for(&mut self, text: String) {
        let (now, settings) = (self.said_at, serde_json::to_value(&self.cfg));
        let helps = crate::assistant::help::wanted(&self.cfg, Part::Search);
        let Some(hunt) = &mut self.desk.hunt else {
            return;
        };
        let asked = hunt
            .minded
            .as_ref()
            .is_some_and(|(asked, _)| *asked == text);
        if asked || !helps {
            return self.hand_over(text);
        }
        hunt.thinks = true;
        self.look_for_hits();
        spawn(async move {
            let about = wishes::asks(&text, &now, &settings.unwrap_or_default());
            let answer = help(Part::Search, wishes::RULES, about).await;
            tell(Tell::Known(Known::Minded(text, answer)));
        });
    }

    /// It is something to talk about; for who does without the Assistant there
    /// is nobody to talk with, and it is said.
    fn hand_over(&mut self, text: String) {
        self.close_hunt();
        if self.cfg.uses("assistant") {
            return self.talk_here(text);
        }
        let words = words(native_text::current());
        self.say(Note::failed(words.get("wish.none")));
    }

    /// It was understood: it is shown, and Return does it. Or it is something
    /// to talk about, and she has it already.
    pub(super) fn minded(&mut self, text: String, answer: Result<Value, String>) {
        let now = self.said_at;
        let Some(hunt) = &mut self.desk.hunt else {
            return;
        };
        hunt.thinks = false;
        if hunt.query.trim() != text {
            return self.look_for_hits();
        }
        if answer.as_ref().is_ok_and(|answer| answer["act"] == "write") && hunt.writes {
            return self.write_for(text);
        }
        let apps = hunt.openable(&self.cfg.pinned);
        let wish = answer
            .ok()
            .and_then(|answer| wishes::answered(&answer, &now, &apps));
        if wish.is_none() {
            return self.hand_over(text);
        }
        hunt.minded = Some((text, wish));
        self.look_for_hits();
    }

    pub(super) fn tune(&mut self, key: &'static str, value: Value) {
        self.keep_all([(key.to_string(), value)].into_iter().collect());
    }

    pub(super) fn grant(&mut self, wish: Wish) {
        let words = words(native_text::current());
        let now = self.said_at;
        let (glyph, name, detail) = wish.told(words, &now);
        match wish {
            Wish::At(does, at) => {
                let id = crate::clock::now_ms() as u64;
                self.laters.push(Later {
                    id,
                    at,
                    does,
                    warned: false,
                });
                self.laters.sort_by_key(|later| later.at);
                self.keep_laters();
                let cancel = Button::new("", words.get("trash.cancel"), Act::NotLater(id));
                let note = Note::done(glyph, name).says(detail).toned(Tone::Yours);
                self.say(note.with(cancel));
            }
            Wish::Volume(level) => {
                self.around.readings.volume = Some((level as f32, level == 0));
                self.refresh();
                spawn(crate::media::volume_set_state(level, level == 0));
            }
            Wish::Timer(minutes) => {
                self.with_focus(|style| {
                    super::chores::begin(style, minutes, &now);
                    true
                });
                self.say(Note::done(glyph, name));
            }
            Wish::Task(text, when) => {
                let id = format!("t{:x}", crate::clock::now_ms());
                let bell = when.map(|when| when.bell());
                let added = self.with_focus(|style| super::chores::put(style, &text, bell, id));
                if added {
                    self.say(Note::done(glyph, name).says(detail));
                }
            }
            Wish::Set(key, value) => self.tune(key, value),
        }
        self.wake();
    }

    /// What the widget of the tasks keeps, and the widget too if there is none.
    pub(super) fn with_focus(&mut self, edit: impl FnOnce(&mut Value) -> bool) -> bool {
        let id = focus_of(&self.cfg.pinned).map(|pin| pin.id.clone());
        let mut done = false;
        self.change(|all| {
            let id = id.unwrap_or_else(|| {
                let id = pins::add(all, None, "", "", "widget");
                if let Some(pin) = pins::find_mut(all, &id) {
                    pin.widget = Some("focus".into());
                }
                id
            });
            if let Some(pin) = pins::find_mut(all, &id) {
                done = edit(pin.style.get_or_insert_with(|| json!({})));
            }
        });
        done
    }

    // ─────────────────────────── At its hour ───────────────────────────

    fn keep_laters(&self) {
        let laters = self.laters.clone();
        brain::change(|all| {
            all.laters = laters;
            true
        });
    }

    pub(super) fn not_later(&mut self, id: u64) {
        self.laters.retain(|later| later.id != id);
        self.keep_laters();
    }

    pub(super) fn next_later(&self, now: Instant) -> Option<Instant> {
        let clock = crate::clock::now_ms();
        let next = |later: &Later| {
            let warns = later.does.warns() && !later.warned;
            later.at - if warns { WARNS } else { 0 }
        };
        let next = self.laters.iter().map(next).min()?;
        // The clock of the PC may be changed, and it sleeps: it is looked at
        // again from time to time.
        let wait = (next - clock).clamp(0, 30_000) as u64;
        Some(now + Duration::from_millis(wait))
    }

    pub(super) fn due_laters(&mut self) {
        let clock = crate::clock::now_ms();
        if self.laters.iter().all(|later| later.at - WARNS > clock) {
            return;
        }
        let words = words(native_text::current());
        let mut warned = Vec::new();
        for later in &mut self.laters {
            if later.does.warns() && !later.warned && later.at > clock && later.at - WARNS <= clock
            {
                later.warned = true;
                warned.push(later.clone());
            }
        }
        for later in &warned {
            let (glyph, name) = later.does.told(words);
            let cancel = Button::new("", words.get("trash.cancel"), Act::NotLater(later.id));
            let note = Note::news(glyph, name, vec![cancel]).says(words.get("wish.soon"));
            self.say(Note {
                urgent: true,
                stays: Some(Duration::from_millis(WARNS as u64)),
                ..note.toned(Tone::Yours)
            });
        }
        let (due, rest): (Vec<Later>, Vec<Later>) =
            self.laters.drain(..).partition(|later| later.at <= clock);
        self.laters = rest;
        if warned.is_empty() && due.is_empty() {
            return;
        }
        self.keep_laters();
        for later in due {
            // Booki was closed then, or the PC slept: nobody wants it now.
            if clock - later.at > LATE {
                let (glyph, name) = later.does.told(words);
                self.say(Note::news(glyph, name, Vec::new()).says(words.get("wish.ago")));
                continue;
            }
            self.do_later(later.does);
        }
    }

    fn do_later(&mut self, does: Does) {
        let seen = &self.around.readings;
        let id = match does {
            Does::Lock => "lock",
            Does::Sleep => "sleep",
            Does::Quiet if !seen.quiet => "dnd",
            Does::Loud if seen.quiet => "dnd",
            Does::Mute if seen.volume.is_some_and(|(_, muted)| !muted) => "mute",
            Does::Unmute if seen.volume.is_some_and(|(_, muted)| muted) => "mute",
            Does::Music => "media",
            Does::Open(name, path) => {
                let pin = PinnedApp {
                    name,
                    path,
                    kind: "app".into(),
                    ..Default::default()
                };
                return self.launch(pin, None);
            }
            // It is so already.
            _ => return,
        };
        self.do_deed(id);
    }

    fn do_deed(&mut self, id: &str) {
        let quick = |what: &str| {
            let what = what.to_string();
            spawn(async move {
                if let Err(error) = crate::quick_actions::quick_action(what).await {
                    log::warn!("launcher: {error}");
                }
            });
        };
        match id {
            "lock" | "sleep" => quick(id),
            "dnd" if self.around.readings.quiet => quick("dnd-off"),
            "dnd" => quick("dnd-on"),
            "mute" => {
                if let Some((level, muted)) = self.around.readings.volume {
                    spawn(crate::media::volume_set_state(level as u32, !muted));
                }
            }
            "media" => self.press_button("", "toggle"),
            "focus" => {
                let id = focus_of(&self.cfg.pinned).map(|pin| pin.id.clone());
                let now = crate::clock::now_ms();
                self.change(|all| {
                    if let Some(pin) = id.and_then(|id| pins::find_mut(all, &id)) {
                        toggle_timer(pin.style.get_or_insert_with(|| json!({})), now);
                    }
                });
            }
            "dictate" => self.dictate(),
            "audio" => self.run(Act::Panel(None), Held::default()),
            "widgets" => self.run(Act::Widgets, Held::default()),
            "settings" => super::open_prefs(None),
            id => {
                if let Some(name) = id.strip_prefix("profile:") {
                    self.run(Act::Profile(name.into()), Held::default());
                } else if let Some(group) = id.strip_prefix("group:") {
                    let at = self.shown.iter().position(|shown| shown.tile.id == group);
                    let anchor: Anchor = self.beside_tile(at);
                    self.open_flyout(group, anchor, false);
                }
            }
        }
    }

    pub(super) fn hunt_open(&self) -> bool {
        self.desk
            .hunt_panel
            .as_ref()
            .is_some_and(|panel: &Panel| panel.shown)
    }
}
