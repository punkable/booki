//! What the pages of the profiles and of the plugins do on Windows.
use super::prefs::profiles::{From, Profile, Review};
use super::prefs::{build, tools, Pref};
use super::prefs_stage::{know, Fact};
use super::screen::{tell, Stage, Tell};
use super::sheet::Act;
use crate::config::PinnedApp;
use crate::host::spawn;
use crate::{plugins, profiles, settings_file};
use serde_json::{json, Value};

/// How the automatic copy is made, for the page that has it.
pub(super) fn ask_copy() {
    std::thread::spawn(|| know(Fact::Copy(crate::keeper::how())));
}

pub(super) fn ask_profiles() {
    ask_copy();
    spawn(async {
        let names = profiles::profile_list().await;
        let bare = |name: &String| Profile {
            name: name.clone(),
            now: None,
            recovered: false,
        };
        let mut all: Vec<Profile> = names.iter().map(bare).collect();
        know(Fact::Profiles(all.clone()));
        for one in &mut all {
            if let Ok(found) = profiles::profile_preview(one.name.clone()).await {
                one.now = serde_json::to_value(found.config).ok();
                one.recovered = found.recovered;
            }
        }
        know(Fact::Profiles(all));
        let gone = profiles::profile_deleted().await.into_iter();
        know(Fact::Deleted(
            gone.map(|one| (one.token, one.name)).collect(),
        ));
    });
}

/// Say what went wrong, and look again at what there is.
fn ended(done: Result<(), String>) {
    if let Err(error) = done {
        log::warn!("Settings: profiles: {error}");
        know(Fact::Told(
            3,
            match error.as_str() {
                error if error.contains("BOOKI_PROFILE_EXISTS") => "integral.profileExists",
                error if error.contains("NAME_INVALID") => "integral.profileNameInvalid",
                _ => "overhaul.failed",
            },
        ));
    }
    tell(Tell::Settings);
    ask_profiles();
}

/// What there was the last time: a page that is opened again says it at once.
static TOOLS: std::sync::Mutex<Option<Vec<tools::Tool>>> = std::sync::Mutex::new(None);

/// It is asked as Settings open, and not when its page does: looking takes a
/// moment, and all that was not known yet was told as if it was not there.
pub(super) fn ask_tools() {
    let known = TOOLS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(known) = known {
        know(Fact::Tools(known));
    }
    look_at_tools();
}

pub(super) fn look_at_tools() {
    std::thread::spawn(|| {
        let of = |id: &str| {
            let Some(plugin) = plugins::find(id) else {
                let partner = crate::host::block_on(crate::partners::partner_status(id.into()));
                return tools::Tool {
                    id: id.into(),
                    installed: partner.installed,
                    path: partner.path(),
                    ..Default::default()
                };
            };
            let now = plugins::status(plugin);
            let with = plugin.companions.iter().filter_map(|id| plugins::find(id));
            tools::Tool {
                id: id.into(),
                installed: now.installed,
                version: now.version,
                source: now.source.map(str::to_string),
                outdated: now.outdated,
                latest: now.latest,
                path: None,
                license: plugin.license.clone(),
                repo: plugin.repo.clone(),
                page: plugin.source.clone(),
                external: plugin.external,
                with: with
                    .map(|one| format!("{} ({})", one.name, one.license))
                    .collect(),
            }
        };
        let all: Vec<_> = tools::ids().map(of).collect();
        *TOOLS.lock().unwrap_or_else(|e| e.into_inner()) = Some(all.clone());
        know(Fact::Tools(all));
    });
}

impl Stage {
    /// Another name for the profile that is written, or another one like it.
    pub(super) fn name_profile(&mut self) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let state = &mut open.state;
        let (old, new) = (state.about.clone(), state.written.trim().to_string());
        let copy = state.writing == "profile.copy";
        state.writing = "search";
        state.written.clear();
        self.show_prefs(None);
        if new.is_empty() || new == old {
            return;
        }
        spawn(async move {
            ended(if copy {
                profiles::profile_duplicate(old, new).await
            } else {
                profiles::profile_rename(old, new).await
            });
        });
    }

    pub(super) fn do_profile(&mut self, what: &'static str, about: String) {
        // What waits goes with the dock it was done to.
        self.keep_prefs();
        let main = super::desk::text("prof.main");
        let last = self.cfg.last_profile.clone();
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let state = &mut open.state;
        match what {
            "profile-name" | "profile-copy" => {
                self.close_menu();
                let field = if what == "profile-copy" {
                    "profile.copy"
                } else {
                    "profile.name"
                };
                if let Some(open) = &mut self.desk.prefs {
                    open.state.about = about.clone();
                }
                self.use_pref(Pref::Write(field), None);
                if what == "profile-name" {
                    if let Some(open) = &mut self.desk.prefs {
                        open.state.written = about;
                    }
                    self.show_prefs(None);
                    if let Some(open) = &mut self.desk.prefs {
                        open.panel.write_in(true);
                    }
                }
                return;
            }
            "profile-gone" => {
                self.close_menu();
                spawn(async move { ended(profiles::profile_delete(about).await.map(|_| ())) });
            }
            "profile-back" => {
                spawn(async move { ended(profiles::profile_restore(about).await.map(|_| ())) });
            }
            "profile-new" => {
                let name = if about.is_empty() {
                    state.written.trim().to_string()
                } else {
                    about
                };
                if name.is_empty() {
                    return self.use_pref(Pref::Write("profile.new"), None);
                }
                state.writing = "search";
                state.written.clear();
                let names = state.facts.profiles.iter().flatten();
                let names: Vec<String> = names.map(|one| one.name.to_lowercase()).collect();
                // The new one is the one in use from now on: the dock there
                // was before is kept too, as a profile of its own.
                let first = !names.contains(&last.to_lowercase())
                    && !names.contains(&main.to_lowercase())
                    && name.to_lowercase() != main.to_lowercase();
                spawn(async move {
                    if first {
                        let kept = profiles::profile_save(main.into(), Some(false));
                        if let Err(error) = kept.await {
                            return ended(Err(error));
                        }
                    }
                    ended(profiles::profile_save(name, Some(false)).await);
                });
            }
            "profile-use" => {
                let all = state.facts.profiles.iter().flatten();
                let found = all.clone().find(|one| one.name == about);
                let used = all.clone().any(|one| one.name == last);
                let Some(next) = found.and_then(|one| one.now.clone()) else {
                    // It cannot be read, or not yet.
                    return know(Fact::Told(3, "overhaul.failed"));
                };
                if !used || found.is_some_and(|one| one.recovered) {
                    // This dock is in no profile: what would be lost is seen.
                    state.review = Some(Review {
                        from: From::Profile(about),
                        next,
                    });
                } else {
                    spawn(async move {
                        ended(profiles::profile_apply(about, None).await.map(|_| ()));
                    });
                }
            }
            "review-no" => state.review = None,
            "review-yes" => {
                let Some(review) = state.review.take() else {
                    return;
                };
                // Only what was seen: a file may change meanwhile.
                let seen = serde_json::from_value(review.next).ok();
                spawn(async move {
                    ended(
                        match review.from {
                            From::Profile(name) => profiles::profile_apply(name, seen).await,
                            From::File(path) => settings_file::import_config(path, seen).await,
                            From::Copy => match seen {
                                Some(seen) => settings_file::put_on(seen),
                                None => Err("it could not be read".into()),
                            },
                        }
                        .map(|_| ()),
                    );
                });
            }
            "rule-day" => {
                let day: u64 = about.parse().unwrap_or(0);
                let now = self.prefs_now();
                let days = build::at(&now, "profileRules.scheduleDays").as_array();
                let mut days: Vec<u64> = days
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_u64)
                    .collect();
                match days.iter().position(|one| *one == day) {
                    Some(at) => drop(days.remove(at)),
                    None => days.push(day),
                }
                days.sort_unstable();
                self.set_pref("profileRules.scheduleDays", json!(days));
                self.keep_prefs();
            }
            "backup-off" => {
                self.set_pref("backupFolder", "".into());
                self.keep_prefs();
            }
            "backup-folder" => self.browse(true, |folder| {
                if let Err(error) = crate::keeper::moved() {
                    log::warn!("the automatic copy waits: {error}");
                }
                know(Fact::Chosen("backupFolder", folder.into()));
                ask_copy();
            }),
            "backup-lock" if state.copy_word.chars().count() < 8 => {
                know(Fact::Told(2, "backup.short"));
            }
            "backup-lock" => {
                let word = std::mem::take(&mut state.copy_word);
                state.writing = "search";
                state.written.clear();
                std::thread::spawn(move || {
                    know(match crate::keeper::lock(&word) {
                        Ok(()) => Fact::Told(1, "backup.saved"),
                        Err(error) => {
                            log::warn!("the automatic copy: {error}");
                            Fact::Told(3, "overhaul.failed")
                        }
                    });
                    ask_copy();
                });
            }
            "backup-read" => {
                let folder = self.cfg.backup_folder.clone();
                spawn(async move {
                    match crate::keeper::backup_file(folder).await {
                        Some(path) => arrives(path, String::new()).await,
                        None => know(Fact::Told(2, "backup.none")),
                    }
                });
            }
            "carry-part" => state.carry.turn(&about),
            "carry-out" => {
                let parts = state.carry.parts;
                let word = std::mem::take(&mut state.carry.word);
                state.writing = "search";
                state.written.clear();
                std::thread::spawn(move || {
                    let kinds = Some(("Booki", &["booki"][..]));
                    let chosen = tested().or_else(|| crate::host::save("Booki.booki", kinds));
                    let Some(path) = chosen else {
                        return;
                    };
                    know(match settings_file::carry_out(&path, parts, &word) {
                        Ok(()) => Fact::Told(1, "carry.saved"),
                        Err(error) => {
                            log::warn!("Booki was not carried: {error}");
                            Fact::Told(3, "overhaul.failed")
                        }
                    });
                });
            }
            "carry-in" => {
                std::thread::spawn(move || {
                    let kinds = Some(("Booki", &["booki", "json"][..]));
                    let chosen = tested().or_else(|| crate::host::pick(false, "", kinds));
                    if let Some(path) = chosen {
                        spawn(arrives(path.to_string_lossy().into_owned(), String::new()));
                    }
                });
            }
            "carry-read" => {
                let word = std::mem::take(&mut state.carry.word);
                if let Some((file, _)) = state.carry.asks.clone().filter(|_| !word.is_empty()) {
                    spawn(arrives(file, word));
                }
            }
            "carry-yes" => {
                let carry = std::mem::take(&mut state.carry);
                let Some(came) = carry.came else { return };
                let before = self.cfg.pinned.clone();
                self.step_kept(before.clone());
                crate::assistant::care::keep(before);
                std::thread::spawn(move || {
                    know(match settings_file::carry_in(&came, carry.parts) {
                        Ok(_) => Fact::Told(1, "carry.done"),
                        Err(error) => {
                            log::warn!("what came was not put on: {error}");
                            Fact::Told(3, "overhaul.failed")
                        }
                    });
                });
            }
            _ => {}
        }
        self.show_prefs(None);
    }

    pub(super) fn do_tool(&mut self, what: &'static str, about: String) {
        let accepted = self.cfg.plugin_terms >= plugins::TERMS_VERSION;
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let state = &mut open.state;
        let tool = state
            .facts
            .tools
            .iter()
            .flatten()
            .find(|tool| tool.id == about)
            .cloned();
        match what {
            // Nothing is brought before its terms are accepted.
            "tool-get" if !accepted => {
                state.asks = Some(about);
                open.panel.scroll_to(0.0);
            }
            "terms-no" => state.asks = None,
            "terms-yes" | "tool-get" => {
                state.asks = None;
                state.facts.busy.push(about.clone());
                spawn(async move {
                    // Kept first: what installs reads it from the disk.
                    let kept = crate::config::update(|cfg| {
                        cfg.plugin_terms = plugins::TERMS_VERSION;
                        Ok(())
                    });
                    tell(Tell::Settings);
                    let done = match kept {
                        Ok(_) => crate::plugin_install(about.clone()).await.map(|_| ()),
                        Err(error) => Err(error),
                    };
                    know(Fact::ToolDone(about, done.err()));
                });
            }
            "tool-gone" => {
                state.facts.busy.push(about.clone());
                spawn(async move {
                    let done = crate::plugin_uninstall(about.clone()).await;
                    know(Fact::ToolDone(about, done.err()));
                });
            }
            "tool-pin" => {
                let pin = match (about.as_str(), tools::widget(&about)) {
                    (_, Some(widget)) => super::prefs_stage::new_widget(widget),
                    ("hex", _) => PinnedApp {
                        id: super::pins::new_id(),
                        kind: "action".into(),
                        action: Some("dictate".into()),
                        ..Default::default()
                    },
                    _ => {
                        let Some(path) = tool.and_then(|tool| tool.path) else {
                            return;
                        };
                        PinnedApp {
                            id: super::pins::new_id(),
                            kind: "app".into(),
                            name: super::pins::name_of_file(&path),
                            path,
                            ..Default::default()
                        }
                    }
                };
                self.add_pin(pin);
            }
            "tool-see" => {
                self.go_to("widgets");
                return self.see_pin(Some(about), None);
            }
            "tool-site" | "tool-page" => {
                let page = tool.map(|tool| tool.page).filter(|page| !page.is_empty());
                let page = page.filter(|_| what == "tool-page");
                let page = page.or(tools::site(&about).map(str::to_string));
                if let Some(page) = page {
                    let open = Act::Launch(page, Vec::new());
                    return self.run(open, Default::default());
                }
            }
            "lamps-profile" => {
                std::thread::spawn(move || {
                    let kinds = Some(("OpenRGB", &["orp"][..]));
                    if let Some(path) = crate::host::pick(false, "", kinds) {
                        let path = Some(path.to_string_lossy().into_owned());
                        spawn(async move {
                            let done = crate::plugin_tools::plugin_open("openrgb".into(), path);
                            know(Fact::ToolDone("openrgb".into(), done.await.err()));
                        });
                    }
                });
            }
            _ => {}
        }
        self.show_prefs(None);
    }
}

/// Only in what Booki is tested with, never in an installer: the file that a
/// person would choose in Windows' own window.
#[cfg(any(booki_dev, debug_assertions))]
fn tested() -> Option<std::path::PathBuf> {
    std::env::var_os("BOOKI_FILE").map(Into::into)
}
#[cfg(not(any(booki_dev, debug_assertions)))]
fn tested() -> Option<std::path::PathBuf> {
    None
}

/// A file of Booki, from here or from another PC; or settings of before.
async fn arrives(path: String, word: String) {
    use crate::carry::Why;
    use settings_file::Arrived;
    let file = path.clone();
    match settings_file::carry_read(file, word.clone()).await {
        Ok(Arrived::Some(came)) => know(Fact::Came(came)),
        Ok(Arrived::Whole(cfg)) => {
            let Ok(next) = serde_json::to_value(cfg) else {
                return;
            };
            know(Fact::Review(Review {
                from: From::Copy,
                next,
            }));
        }
        Err(Why::Password) => know(Fact::Asks(path, false)),
        Err(Why::Wrong) => know(Fact::Asks(path, true)),
        Err(Why::Newer) => know(Fact::Told(3, "carry.newer")),
        Err(Why::NotOurs) => review(path).await,
    }
}

/// Settings of a file, to be seen before they take the place of these.
async fn review(path: String) {
    let found = settings_file::preview_config_import(path.clone()).await;
    if found
        .as_ref()
        .is_err_and(|why| why == "BOOKI_IMPORT_SEALED")
    {
        return know(Fact::Told(3, "ap.backupSealed"));
    }
    match found.ok().and_then(|cfg| serde_json::to_value(cfg).ok()) {
        Some(next) => know(Fact::Review(Review {
            from: From::File(path),
            next,
        })),
        None => know(Fact::Told(3, "ap.backupError")),
    }
}
