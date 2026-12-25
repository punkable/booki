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

pub(super) fn ask_profiles() {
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

pub(super) fn ask_tools() {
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
        know(Fact::Tools(tools::ids().map(of).collect()));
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
        let app = self.app;
        spawn(async move {
            ended(if copy {
                profiles::profile_duplicate(old, new).await
            } else {
                profiles::profile_rename(app, old, new).await
            });
        });
    }

    pub(super) fn do_profile(&mut self, what: &'static str, about: String) {
        let app = self.app;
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
                        let kept = profiles::profile_save(app, main.into(), Some(false));
                        if let Err(error) = kept.await {
                            return ended(Err(error));
                        }
                    }
                    ended(profiles::profile_save(app, name, Some(false)).await);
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
                        ended(profiles::profile_apply(app, about, None).await.map(|_| ()));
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
                            From::Profile(name) => profiles::profile_apply(app, name, seen).await,
                            From::File(path) => settings_file::import_config(app, path, seen).await,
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
            "backup-folder" => self.browse(true, |_, folder| {
                know(Fact::Chosen("backupFolder", folder.into()));
                know(Fact::Told(1, "backup.saved"));
            }),
            "backup-read" => {
                let folder = self.cfg.backup_folder.clone();
                spawn(async move {
                    match crate::keeper::backup_file(folder).await {
                        Some(path) => review(path).await,
                        None => know(Fact::Told(2, "backup.none")),
                    }
                });
            }
            "settings-in" => {
                std::thread::spawn(move || {
                    let kinds = Some(("JSON", &["json"][..]));
                    if let Some(path) = crate::host::pick(false, "", kinds) {
                        spawn(review(path.to_string_lossy().into_owned()));
                    }
                });
            }
            "settings-out" => {
                std::thread::spawn(move || {
                    let kinds = Some(("JSON", &["json"][..]));
                    let Some(path) = crate::host::save("booki-config.json", kinds) else {
                        return;
                    };
                    spawn(async move {
                        let done =
                            settings_file::export_config(path.to_string_lossy().into_owned()).await;
                        know(match done {
                            Ok(()) => Fact::Told(1, "ap.backupExported"),
                            Err(_) => Fact::Told(3, "ap.backupError"),
                        });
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
                let _app = self.app;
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
