//! Notifications of other apps on the notch. Off until the person turns it on,
//! and then only for the apps they choose. Windows refuses the "something new"
//! event to apps installed like Booki, so its list is read every few seconds
//! while this is on. Nothing read here is written to disk, logged or sent.
use crate::config::{self, AppNoticeRules};
use crate::{notifications, util, win};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const LOOK: Duration = Duration::from_secs(2);
/// Without permission there is nothing to read; look again now and then.
const LOOK_DENIED: Duration = Duration::from_secs(30);
const MAX_TITLE: usize = 100;
const MAX_BODY: usize = 220;

/// One notification in Windows' notification centre.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Notice {
    pub id: u32,
    pub app_id: String,
    pub app: String,
    pub title: String,
    pub body: String,
}

/// What the dock's page is told.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Announcement {
    id: u32,
    app_id: String,
    app: String,
    /// Empty when the person asked for the app's name only.
    title: String,
    body: String,
    /// Others of the same app that arrived at the same time.
    more: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct NoticeSource {
    id: String,
    name: String,
}

/// Apps seen sending notifications since Booki started, to choose from.
static SOURCES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn remember_sources(list: &[Notice]) {
    let mut sources = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
    for notice in list.iter().filter(|n| !is_own(&n.app_id)) {
        sources.insert(notice.app_id.clone(), notice.app.clone());
    }
}

fn is_own(app_id: &str) -> bool {
    app_id.eq_ignore_ascii_case(notifications::APP_USER_MODEL_ID)
}

fn short(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Which notifications were there at the last look. None before the first one:
/// what was already waiting is not news.
#[derive(Default)]
struct Feed(Option<HashSet<u32>>);

impl Feed {
    fn news(&mut self, list: &[Notice], rules: &AppNoticeRules) -> Vec<Announcement> {
        let now: HashSet<u32> = list.iter().map(|n| n.id).collect();
        let Some(before) = self.0.replace(now) else {
            return Vec::new();
        };
        let mut out: Vec<Announcement> = Vec::new();
        for notice in list {
            let chosen = rules.apps.iter().any(|app| app.id == notice.app_id);
            if !chosen || before.contains(&notice.id) || is_own(&notice.app_id) {
                continue;
            }
            let previous = out.iter().position(|a| a.app_id == notice.app_id);
            // Ids grow: the newest of each app speaks for the others.
            let more = previous.map_or(0, |at| out[at].more + 1);
            let newest = previous.map_or(true, |at| out[at].id < notice.id);
            if let (Some(at), false) = (previous, newest) {
                out[at].more = more;
                continue;
            }
            if let Some(at) = previous {
                out.remove(at);
            }
            let text = |value: &str, max| {
                if rules.show_text {
                    short(value, max)
                } else {
                    String::new()
                }
            };
            out.push(Announcement {
                id: notice.id,
                app_id: notice.app_id.clone(),
                app: short(&notice.app, MAX_TITLE),
                title: text(&notice.title, MAX_TITLE),
                body: text(&notice.body, MAX_BODY),
                more,
            });
        }
        out
    }
}

pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    let changes = config::changes();
    std::thread::spawn(move || {
        let mut feed = Feed::default();
        loop {
            let live = config::snapshot();
            let rules = &live.app_notices;
            let waited = if rules.enabled {
                let list = win::notice_list();
                let wait = if list.is_some() { LOOK } else { LOOK_DENIED };
                match list {
                    Some(list) => {
                        remember_sources(&list);
                        for news in feed.news(&list, rules) {
                            let _ = app.emit("booki://app-notice", news);
                        }
                    }
                    // Unreadable is not empty: old ones must not return as new.
                    None => feed = Feed::default(),
                }
                changes.recv_timeout(wait)
            } else {
                feed = Feed::default();
                changes.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            if waited == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            while changes.try_recv().is_ok() {}
        }
    });
}

/// Whether Windows lets Booki read notifications: "allowed", "denied" or
/// "unavailable". `ask` requests it; only the switch in Settings does.
#[tauri::command]
pub(crate) async fn app_notices_access(ask: bool) -> Result<&'static str, String> {
    util::blocking(move || win::notice_access(ask)).await
}

/// The apps to choose from: those with notifications now or since Booki
/// started. Empty while the feature is off.
#[tauri::command]
pub(crate) async fn app_notice_sources() -> Result<Vec<NoticeSource>, String> {
    util::blocking(|| {
        if !config::snapshot().app_notices.enabled {
            return Vec::new();
        }
        remember_sources(&win::notice_list().unwrap_or_default());
        let sources = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
        sources
            .iter()
            .map(|(id, name)| NoticeSource {
                id: id.clone(),
                name: name.clone(),
            })
            .collect()
    })
    .await
}

/// Opened from Booki: it leaves Windows' notification centre, as if opened there.
#[tauri::command]
pub(crate) async fn app_notice_done(id: u32) -> Result<(), String> {
    util::blocking(move || win::notice_remove(id)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NoticeApp;

    fn notice(id: u32, app: &str) -> Notice {
        Notice {
            id,
            app_id: format!("{app}!App"),
            app: app.into(),
            title: format!("From {id}"),
            body: "line one\n  line two".into(),
        }
    }
    fn rules(show_text: bool) -> AppNoticeRules {
        AppNoticeRules {
            enabled: true,
            show_text,
            apps: vec![NoticeApp {
                id: "Chat!App".into(),
                name: "Chat".into(),
            }],
        }
    }

    #[test]
    fn only_new_notifications_of_chosen_apps_are_announced() {
        let mut feed = Feed::default();
        assert!(feed.news(&[notice(1, "Chat")], &rules(true)).is_empty());
        let list = [notice(1, "Chat"), notice(2, "Mail"), notice(3, "Chat")];
        let news = feed.news(&list, &rules(true));
        assert_eq!(news.len(), 1);
        assert_eq!((news[0].id, news[0].more), (3, 0));
        assert_eq!(news[0].body, "line one line two");
        assert!(feed.news(&list, &rules(true)).is_empty());
    }

    #[test]
    fn several_at_once_are_one_announcement_with_the_newest() {
        for ids in [[4, 5, 6], [6, 5, 4], [5, 6, 4]] {
            let mut feed = Feed(Some(HashSet::new()));
            let news = feed.news(&ids.map(|id| notice(id, "Chat")), &rules(true));
            assert_eq!(news.len(), 1);
            assert_eq!((news[0].id, news[0].more), (6, 2), "{ids:?}");
        }
    }

    #[test]
    fn the_message_stays_out_when_only_the_name_is_wanted() {
        let mut feed = Feed(Some(HashSet::new()));
        let news = feed.news(&[notice(1, "Chat")], &rules(false));
        assert_eq!((news[0].title.as_str(), news[0].body.as_str()), ("", ""));
        assert_eq!(news[0].app, "Chat");
    }

    #[test]
    fn booki_never_repeats_its_own_notifications() {
        let own = notifications::APP_USER_MODEL_ID;
        let mut rules = rules(true);
        rules.apps[0].id = own.into();
        let mut mine = notice(1, "Booki");
        mine.app_id = own.into();
        assert!(Feed(Some(HashSet::new())).news(&[mine], &rules).is_empty());
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis() {
        assert_eq!(short("abcdef", 4), "abc…");
        assert_eq!(short("ñandú", 5), "ñandú");
    }
}
