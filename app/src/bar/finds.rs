//! The launcher on the screen: what it is given to look through, and what is
//! done with what it finds.
use super::desk::{Anchor, Known};
use super::hands::Held;
use super::hunt::{Deed, FileHit, Hit, Hunt, Picks, Things};
use super::panel::{Panel, Used};
use super::pins;
use super::screen::{tell, Stage, Tell};
use super::sheet::Act;
use super::tiles::name_of;
use super::words::words;
use crate::config::PinnedApp;
use crate::host::{block_on, spawn};
use crate::{config, native_text, win};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const COPIED: Duration = Duration::from_millis(700);

fn file() -> PathBuf {
    config::config_dir().join("launcher-picks.json")
}

/// What was learnt goes with the rest of the history of use.
pub(crate) fn forget() {
    let _ = std::fs::remove_file(file());
}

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
        let picks = || {
            let kept = std::fs::read(file()).ok();
            kept.and_then(|bytes| serde_json::from_slice::<Picks>(&bytes).ok())
                .unwrap_or_default()
        };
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
                loaded: true,
            })));
            tell(Tell::Known(Known::Profiles(crate::profiles::names())));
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
        for name in self.desk.profiles.iter().flatten().filter(other) {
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
        let Some(hunt) = &mut self.desk.hunt else {
            return;
        };
        hunt.things.deeds = deeds;
        hunt.asks = self.desk.chat.talk.ready == Some(true);
        hunt.look(&self.cfg.pinned, words);
        let sheet = hunt.sheet(words, self.cfg.focus_if_running, tallest);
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
                Used::Entered(held) => self.take_hit(0, held),
                Used::Act(_, Act::Result(at), held) => self.take_hit(at, held),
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
        let query = hunt.query.trim().to_string();
        let files = hunt.wants_files(words);
        if let Some(panel) = &mut self.desk.hunt_panel {
            panel.scroll_to(0.0);
        }
        self.look_for_hits();
        if files {
            std::thread::spawn(move || {
                // More letters are on their way; only the last is answered.
                std::thread::sleep(Duration::from_millis(140));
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
            win::set_clipboard_text(&answer.copy);
            hunt.copied = true;
            self.desk.copied_at = Some(Instant::now());
            return self.look_for_hits();
        }
        if let Hit::Ask(text) = hit {
            self.close_hunt();
            return self.talk_here(text);
        }
        hunt.learn(&hit);
        if let Some(bytes) = hunt
            .picks
            .as_ref()
            .and_then(|all| serde_json::to_vec(all).ok())
        {
            std::thread::spawn(move || {
                let _ = crate::snapshot::write_bytes(&file(), &bytes);
            });
        }
        self.close_hunt();
        self.comings.done(Instant::now());
        match hit {
            Hit::Answer(_) | Hit::Ask(_) => {}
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

    fn do_deed(&mut self, id: &str) {
        let app = self.app;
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
            "audio" => self.run(Act::Ask("audio", json!({})), Held::default()),
            "widgets" => self.run(Act::Ask("hub", json!({})), Held::default()),
            "settings" => {
                spawn(crate::settings_window::open_settings(app));
            }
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
