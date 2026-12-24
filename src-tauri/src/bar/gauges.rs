//! The panel of a widget on the screen: opened beside its card, kept up to
//! date while it is open, and used.
use super::cards::widget_of;
use super::clips::Clip;
use super::desk::{Anchor, Known};
use super::gauge::{self, Gauge, On, Sound, Trace, AUDIO};
use super::hands::Held;
use super::hears::Topic;
use super::panel::{Panel, Used};
use super::pins;
use super::screen::{cover_of, tell, Stage, Tell};
use super::sheet::{Act, Look, Sheet};
use super::tiles::{name_of, player};
use super::words::{days_of, words};
use crate::clipboard::ClipEntry;
use crate::config::PinnedApp;
use crate::native_text;
use serde_json::json;
use std::time::{Duration, Instant};
use tauri::async_runtime::{block_on, spawn};
use windows::core::PCWSTR;
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK};

/// Apps begin and end to sound while the panel is open.
const LISTEN: Duration = Duration::from_secs(2);

/// The day weeks begin with on this PC; 0 is Sunday.
fn week_start() -> u8 {
    let mut said = [0_u16; 4];
    let many = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut said)) };
    // Windows counts from Monday.
    let day = char::from_u32(said[0].into()).and_then(|digit| digit.to_digit(10));
    day.filter(|_| many > 0)
        .map_or(1, |day| ((day + 1) % 7) as u8)
}

/// What this PC cannot say, for the pictures: they are taken where there is no
/// sound, no battery and nothing playing. Never in a published Booki.
#[cfg(debug_assertions)]
fn sample() {
    let given = std::env::var("BOOKI_SAMPLE").unwrap_or_default();
    let Ok(all) = serde_json::from_str::<serde_json::Value>(&given) else {
        return;
    };
    for (key, topic) in [
        ("media", Topic::Media),
        ("volume", Topic::Volume),
        ("battery", Topic::Battery),
        ("devices", Topic::Devices),
    ] {
        if !all[key].is_null() {
            tell(Tell::Said(topic, all[key].clone()));
        }
    }
    let sounds = all["sounds"].as_array().into_iter().flatten().map(|one| {
        let text = |key: &str| one[key].as_str().unwrap_or("").to_string();
        Sound {
            id: text("name"),
            name: text("name"),
            path: text("path"),
            percent: one["percent"].as_f64().unwrap_or(0.0) as f32,
            muted: one["muted"] == true,
        }
    });
    let sounds: Vec<Sound> = sounds.collect();
    if !sounds.is_empty() {
        tell(Tell::Known(Known::Sounds(sounds)));
    }
}

impl Stage {
    /// Its panel, when it is one of these. False: the page has it.
    pub(super) fn open_gauge(&mut self, id: &str, anchor: Anchor, keys: bool) -> bool {
        let pin = self.gauge_pin(id);
        let Some(pin) = pin.filter(|pin| gauge::has(widget_of(pin))) else {
            return false;
        };
        self.close_panels();
        self.desk.gauge = Some(Gauge {
            id: pin.id,
            ..Default::default()
        });
        self.desk.gauge_anchor = anchor;
        self.follow_readings();
        #[cfg(debug_assertions)]
        sample();
        self.listen_to_apps();
        self.read_clips();
        self.show_gauge(keys);
        true
    }

    fn gauge_pin(&self, id: &str) -> Option<PinnedApp> {
        if id == AUDIO {
            return Some(PinnedApp {
                id: AUDIO.into(),
                kind: "widget".into(),
                widget: Some("volume".into()),
                ..Default::default()
            });
        }
        self.any_pin(id)
    }

    fn gauge_sheet(&self) -> Option<Sheet> {
        let open = self.desk.gauge.as_ref()?;
        let pin = self.gauge_pin(&open.id)?;
        let words = words(native_text::current());
        let seen = &self.around.readings;
        let now = self.said_at;
        let media = seen.media.as_ref();
        let source = media.map_or("", |media| media.source.as_str());
        let playing = player(&self.cfg.pinned, source);
        let today = days_of(now.year.into(), now.month.into(), now.day.into());
        let minute = u32::from(now.hour) * 60 + u32::from(now.minute);
        let coming = crate::reminders::coming(&self.cfg.pinned, today, minute, days_of);
        let on = On {
            words,
            now,
            seen,
            cover: cover_of(media),
            part: self.notch.sight.song_part(Instant::now()),
            player: playing
                .map(|pin| name_of(pin, words))
                .or_else(|| source.contains('!').then(String::new)),
            trace: &self.desk.trace,
            coming: &coming,
            week_start: week_start(),
            accent: self.skin.as_ref()?.mark,
            tallest: self.tallest(),
        };
        Some(open.sheet(&pin, &on))
    }

    fn show_gauge(&mut self, keys: bool) {
        let Some(sheet) = self.gauge_sheet() else {
            return self.close_gauge();
        };
        let anchor = self.desk.gauge_anchor;
        self.present(|desk| &mut desk.gauge_panel, sheet, anchor, (false, keys));
    }

    /// A reading it shows may be another one.
    pub(super) fn renew_gauge(&mut self) {
        let Some(panel) = self.desk.gauge_panel.as_ref().filter(|panel| panel.shown) else {
            return;
        };
        // Under a hand that slides nothing moves by itself.
        if self.desk.gauge.is_none() || panel.pressed() {
            return;
        }
        let sheet = self.gauge_sheet();
        let same = sheet
            .as_ref()
            .is_some_and(|new| panel.sheet.cells == new.cells && panel.sheet.size == new.size);
        if !same {
            self.show_gauge(false);
        }
    }

    pub(super) fn close_gauge(&mut self) {
        if self.desk.gauge.take().is_none() {
            return;
        }
        if let Some(panel) = &mut self.desk.gauge_panel {
            panel.hide();
        }
        self.follow_readings();
        self.see_guest();
    }

    /// What was copied, when that is what is open.
    pub(super) fn read_clips(&mut self) {
        let pin = self.desk.gauge.as_ref();
        let pin = pin.and_then(|gauge| self.gauge_pin(&gauge.id));
        if !pin.is_some_and(|pin| widget_of(&pin) == "clipboard") {
            return;
        }
        std::thread::spawn(|| {
            let clips = block_on(crate::clipboard::clipboard_history(Some(200)));
            tell(Tell::Known(Known::Clips(clips)));
        });
    }

    pub(super) fn known_clips(&mut self, clips: Vec<ClipEntry>) {
        let compact = self.cfg.clipboard_compact;
        if let Some(gauge) = &mut self.desk.gauge {
            gauge.clips.compact = compact;
            gauge.clips.all = Some(clips);
            self.show_gauge(false);
        }
    }

    pub(super) fn use_clip(&mut self, clip: Clip) {
        use crate::clipboard as clips;
        let Some(gauge) = &mut self.desk.gauge else {
            return;
        };
        let clearing = std::mem::take(&mut gauge.clips.clearing);
        match clip {
            Clip::Copy(id) => {
                let Some(entry) = gauge.clips.get(id) else {
                    return;
                };
                match entry.image.as_ref().map(|image| image.id.clone()) {
                    Some(image) => drop(spawn(clips::clipboard_copy_image(image))),
                    None => drop(spawn(clips::clipboard_copy(entry.text.clone()))),
                }
                gauge.clips.copied = Some(id);
                self.desk.clip_at = Some(Instant::now());
            }
            Clip::Keep(id, on) => drop(spawn(clips::clipboard_favorite(id, on))),
            Clip::Private(id, on) => drop(spawn(clips::clipboard_private(id, on))),
            Clip::Forget(id) => drop(spawn(clips::clipboard_delete(id))),
            Clip::Edit(id) => {
                let pin = gauge.id.clone();
                self.close_gauge();
                return self.ask("clip", json!({ "id": pin, "clip": id }));
            }
            Clip::Clear if clearing => drop(spawn(clips::clipboard_clear())),
            Clip::Clear => {
                gauge.clips.clearing = true;
                self.desk.clip_at = Some(Instant::now());
            }
        }
        self.show_gauge(false);
        self.wake();
    }

    fn listen_to_apps(&mut self) {
        let volume = |id: &str| {
            let pin = self.gauge_pin(id);
            pin.is_some_and(|pin| widget_of(&pin) == "volume")
        };
        if !self
            .desk
            .gauge
            .as_ref()
            .is_some_and(|gauge| volume(&gauge.id))
        {
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::var_os("BOOKI_SAMPLE").is_some() {
            return;
        }
        self.desk.listened = Some(Instant::now());
        std::thread::spawn(|| {
            let found = block_on(crate::media::app_volumes()).unwrap_or_default();
            let sounds = found.into_iter().map(|app| Sound {
                id: app.id,
                name: app.name,
                path: app.path,
                percent: app.percent as f32,
                muted: app.muted,
            });
            tell(Tell::Known(Known::Sounds(sounds.collect())));
        });
    }

    pub(super) fn heard_sounds(&mut self, sounds: Vec<Sound>) {
        let sliding = self.desk.gauge_panel.as_ref().is_some_and(Panel::pressed);
        if let Some(gauge) = self.desk.gauge.as_mut().filter(|_| !sliding) {
            gauge.sounds = Some(sounds);
            self.renew_gauge();
        }
    }

    /// When it has to be looked at again: a song goes on, apps come and go.
    pub(super) fn gauge_due(&self) -> Option<Instant> {
        self.desk.gauge.as_ref()?;
        let listens = self.desk.listened.map(|at| at + LISTEN);
        let song = self.notch.sight.playing().then(|| {
            let shown = self.desk.gauge_shown;
            shown + Duration::from_secs(1)
        });
        let clip = self.desk.clip_at.map(|at| at + self.clip_lasts());
        listens.into_iter().chain(song).chain(clip).min()
    }

    /// How long a copy is told, and how long the second press is waited for.
    fn clip_lasts(&self) -> Duration {
        let gauge = self.desk.gauge.as_ref();
        let clearing = gauge.is_some_and(|gauge| gauge.clips.clearing);
        Duration::from_millis(if clearing { 3000 } else { 700 })
    }

    pub(super) fn due_gauge(&mut self, now: Instant) {
        if self.desk.gauge.is_none() {
            self.desk.listened = None;
            self.desk.clip_at = None;
            return;
        }
        let lasts = self.clip_lasts();
        if self.desk.clip_at.is_some_and(|at| now >= at + lasts) {
            self.desk.clip_at = None;
            if let Some(gauge) = &mut self.desk.gauge {
                gauge.clips.copied = None;
                gauge.clips.clearing = false;
            }
            self.show_gauge(false);
        }
        if self.desk.listened.is_some_and(|at| now >= at + LISTEN) {
            self.listen_to_apps();
        }
        if now >= self.desk.gauge_shown + Duration::from_secs(1) {
            self.desk.gauge_shown = now;
            self.renew_gauge();
        }
    }

    pub(super) fn gauge_hands(&mut self) {
        let Some(panel) = &mut self.desk.gauge_panel else {
            return;
        };
        for used in panel.hear(&self.paint) {
            match used {
                Used::Act(at, act, held) => {
                    let part = self
                        .desk
                        .gauge_panel
                        .as_ref()
                        .and_then(|panel| panel.part(at));
                    self.use_gauge(part, act, held);
                }
                Used::Nudge(at, act, by) => {
                    let cell = self
                        .desk
                        .gauge_panel
                        .as_ref()
                        .and_then(|panel| panel.sheet.cells.get(at));
                    let part = cell.and_then(|cell| match cell.look {
                        Look::Slide(part, _) | Look::Bar(part, _) => Some(part),
                        _ => None,
                    });
                    let part = part.map(|part| (part + by).clamp(0.0, 1.0));
                    self.use_gauge(part, act, Held::default());
                }
                Used::Wrote(text) => {
                    if let Some(gauge) = &mut self.desk.gauge {
                        gauge.clips.query = text;
                    }
                    self.show_gauge(false);
                }
                Used::Entered(_) => {
                    let words = words(native_text::current());
                    let gauge = self.desk.gauge.as_ref();
                    if let Some(id) = gauge.and_then(|gauge| gauge.clips.first(words)) {
                        self.use_clip(Clip::Copy(id));
                    }
                }
                Used::Menu(Some(menu)) => {
                    let panel = self.desk.gauge_panel.as_ref();
                    let keys = panel.is_some_and(Panel::by_keyboard);
                    let anchor = match panel.and_then(Panel::focus_place) {
                        Some(place) if keys => Anchor::Point(place),
                        _ => self.at_pointer(),
                    };
                    self.open_menu(menu, anchor, keys);
                }
                Used::Close => self.close_gauge(),
                // Its own menu is not somewhere else.
                Used::Away if !self.desk.menu.as_ref().is_some_and(|menu| menu.shown) => {
                    self.close_gauge();
                }
                _ => {}
            }
        }
    }

    fn use_gauge(&mut self, part: Option<f32>, act: Act, held: Held) {
        let still = self.desk.gauge_panel.as_ref().is_some_and(Panel::pressed);
        match act {
            Act::Seek => {
                let to = part.and_then(|part| self.notch.sight.seek(part, Instant::now()));
                if let Some(to) = to.filter(|_| !still) {
                    spawn(crate::media::media_seek(to));
                }
            }
            Act::Volume(which) => {
                let Some(percent) = part.map(|part| (part * 100.0).round()) else {
                    return;
                };
                match which {
                    None => {
                        self.around.readings.volume = Some((percent, percent <= 0.0));
                        spawn(crate::media::volume_set(percent as u32));
                    }
                    Some(which) => {
                        if let Some(sound) = self.sound(which) {
                            sound.percent = percent;
                            let (id, muted) = (sound.id.clone(), sound.muted);
                            // Asked for once, where it is let go.
                            if !still {
                                spawn(crate::media::app_volume_set(id, percent as u32, muted));
                            }
                        }
                    }
                }
            }
            Act::Mute(None) => {
                if let Some((percent, muted)) = self.around.readings.volume {
                    self.around.readings.volume = Some((percent, !muted));
                    spawn(crate::media::volume_set_state(percent as u32, !muted));
                }
            }
            Act::Mute(Some(which)) => {
                if let Some(sound) = self.sound(which) {
                    sound.muted = !sound.muted;
                    let (id, percent) = (sound.id.clone(), sound.percent as u32);
                    spawn(crate::media::app_volume_set(id, percent, sound.muted));
                }
            }
            Act::Month(by) => {
                if let Some(gauge) = &mut self.desk.gauge {
                    gauge.month = if by == 0 { 0 } else { gauge.month + by };
                }
            }
            Act::Song(what) => self.press_button("", what),
            Act::Clip(clip) => return self.use_clip(clip),
            Act::Menu(menu) => return self.run(Act::Menu(menu), held),
            Act::OwnCard(beside, name, kind) => {
                self.change(|all| {
                    let label = "";
                    let id = pins::add(all, None, label, "", "widget");
                    if let Some(pin) = pins::find_mut(all, &id) {
                        pin.widget = Some("devices".into());
                        pin.style = Some(json!({ "device": name, "deviceKind": kind }));
                    }
                    pins::after(all, &id, &beside);
                });
                return self.close_gauge();
            }
            Act::Player => {
                let media = self.around.readings.media.as_ref();
                let source = media.map(|media| media.source.clone()).unwrap_or_default();
                let pin = player(&self.cfg.pinned, &source).cloned();
                self.close_gauge();
                match pin {
                    Some(pin) => self.open_pin(&pin.id),
                    None => {
                        let path = format!("shell:AppsFolder\\{source}");
                        self.run(Act::Launch(path, Vec::new()), held);
                    }
                }
                return;
            }
            act => {
                self.close_gauge();
                return self.run(act, held);
            }
        }
        self.refresh();
        self.show_gauge(false);
    }

    fn sound(&mut self, which: usize) -> Option<&mut Sound> {
        self.desk.gauge.as_mut()?.sounds.as_mut()?.get_mut(which)
    }
}

/// So the desk can begin with one.
pub(super) fn trace() -> Trace {
    Trace::default()
}
