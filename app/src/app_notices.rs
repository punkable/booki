//! Notifications of other apps on the notch. Off until the person turns it on,
//! and then only for the apps they choose. Windows refuses the "something new"
//! event to apps installed like Booki, so its list is read every few seconds
//! while this is on. Nothing read here is written to disk, logged or sent.
use crate::bar::chats::{Book, Chats};
use crate::bar::{self, News};
use crate::bar::{Act, Button, Kind, Note, Tone};
use crate::config::{self, AppNoticeRules, PinnedApp};
use crate::{native_text, notifications, recent_files, util, win};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Mutex;
use std::time::Duration;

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
    /// When it came, in seconds since 1970.
    pub at: i64,
}

/// What is said of them beside the bar.
#[derive(Clone, Debug, PartialEq)]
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

impl Announcement {
    fn told(self) -> Note {
        let word = |key: &str| crate::bar::word(native_text::current(), key);
        let more = match self.more {
            0 => String::new(),
            more => word("appNotice.more").replace("{n}", &more.to_string()),
        };
        let parts = [self.body, more];
        let detail: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        let detail = match detail.join(" · ") {
            said if said.is_empty() && self.title.is_empty() => word("appNotice.new").into(),
            said => said,
        };
        let title = match self.title.as_str() {
            "" => self.app,
            title => format!("{}: {title}", self.app),
        };
        let opens = Act::OpenNotice(self.app_id, self.id);
        let open = Button::new("", word("appNotice.open"), opens);
        Note::news("bell", title, vec![open]).says(detail)
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct NoticeSource {
    pub id: String,
    pub name: String,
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

/// The codes that arrived since the last look, with who sent them. It keeps the
/// numbers of the notifications and nothing of what they say.
#[derive(Default)]
struct Codes(Option<HashSet<u32>>);
impl Codes {
    fn news(&mut self, list: &[Notice]) -> Vec<(String, String)> {
        let now: HashSet<u32> = list.iter().map(|one| one.id).collect();
        let Some(before) = self.0.replace(now) else {
            return Vec::new();
        };
        let new = list.iter().filter(|one| !before.contains(&one.id));
        let new = new.filter(|one| !is_own(&one.app_id));
        new.filter_map(|one| {
            let code = crate::codes::find(&format!("{}\n{}", one.title, one.body))?;
            Some((code, short(&one.app, MAX_TITLE)))
        })
        .collect()
    }
}
/// For the tests: what would be said of a notification that arrives.
#[cfg(debug_assertions)]
pub(crate) fn rehearse(app: &str, body: &str) -> Option<Note> {
    Some(code_note(crate::codes::find(body)?, app))
}
/// It waits as long as somebody takes to look for where it goes.
fn code_note(code: String, app: &str) -> Note {
    const STAYS: Duration = Duration::from_secs(45);
    let word = |key: &str| crate::bar::word(native_text::current(), key);
    let copy = Button::new("", word("codes.copy"), Act::CopySecret(code.clone()));
    let mut note = Note::news(
        "lock",
        crate::codes::read(&code),
        vec![copy.kind(Kind::Primary)],
    )
    .says(word("codes.of").replace("{app}", app))
    .toned(Tone::Yours);
    note.stays = Some(STAYS);
    note
}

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
            let newest = previous.is_none_or(|at| out[at].id < notice.id);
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

/// How many notifications wait for each pinned app, by pin id. A pin is
/// matched by the ids Windows may know it by, then by its name: many programs
/// only take an id while they run.
fn count_by_pin(
    list: &[Notice],
    pinned: &[PinnedApp],
    ids_of: &mut impl FnMut(&str) -> Vec<String>,
) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for pin in pinned {
        out.extend(count_by_pin(list, &pin.children, ids_of));
        if pin.kind != "app" {
            continue;
        }
        let ids = ids_of(&pin.path);
        let mine = |notice: &&Notice| {
            ids.iter().any(|id| id.eq_ignore_ascii_case(&notice.app_id))
                || (!pin.name.is_empty() && pin.name.to_lowercase() == notice.app.to_lowercase())
        };
        let count = list.iter().filter(mine).count();
        if count > 0 {
            out.insert(pin.id.clone(), count);
        }
    }
    out
}

/// Last counts sent, for a dock that starts later.
static COUNTS: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());

fn publish_counts(now: BTreeMap<String, usize>) {
    let mut last = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    if *last != now {
        bar::hear(News::Unread(now.clone()));
        *last = now;
    }
}
pub(crate) fn app_unread() -> BTreeMap<String, usize> {
    COUNTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The last that was told of the chats: the bar may come after it.
static CHATS: Mutex<Option<Chats>> = Mutex::new(None);
fn publish_chats(now: Chats) {
    let mut last = CHATS.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref() != Some(&now) {
        bar::hear(News::Chats(now.clone()));
        *last = Some(now);
    }
}
pub(crate) fn app_chats() -> Option<Chats> {
    CHATS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What waits in Windows. Only in what Booki is tested with, what a file says:
/// "id|app|who|text" in each line.
fn listed() -> Option<Vec<Notice>> {
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("BOOKI_NOTICES") {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let one = |line: &str| {
            let mut parts = line.split('|').map(str::trim);
            let id = parts.next()?.parse().ok()?;
            let mut next = || parts.next().unwrap_or("").to_string();
            let (app, title, body) = (next(), next(), next());
            let at = crate::clock::now_ms() / 1000 - 60 * (100 - i64::from(id));
            Some(Notice {
                id,
                app_id: format!("{app}!App"),
                app,
                title,
                body,
                at,
            })
        };
        return Some(text.lines().filter_map(one).collect());
    }
    win::notice_list()
}

pub(crate) fn start() {
    let changes = config::changes();
    crate::util::quietly(move || {
        let mut feed = Feed::default();
        let mut codes = Codes::default();
        let mut chats = Book::default();
        // Reading a shortcut is a disk visit; its id does not change.
        let mut known: HashMap<String, Vec<String>> = HashMap::new();
        loop {
            let live = config::snapshot();
            let rules = &live.app_notices;
            let talks = config::has_widget(&live.pinned, "messages", &|_| true);
            if !talks {
                chats.forget();
            }
            let waited = if rules.enabled || rules.badges || rules.codes || talks {
                let list = listed();
                let wait = if list.is_some() { LOOK } else { LOOK_DENIED };
                match list {
                    Some(list) => {
                        remember_sources(&list);
                        if talks {
                            chats.take(&list);
                            publish_chats(Ok(chats.all()));
                        }
                        // Whoever signs in waits for it: also when nothing
                        // else is to be said.
                        let arrived = codes.news(&list).into_iter();
                        for (code, app) in arrived.filter(|_| rules.codes) {
                            crate::bar::say(code_note(code, &app));
                        }
                        let news = feed.news(&list, rules);
                        for news in news.into_iter().filter(|_| rules.enabled) {
                            // They never wait: Windows keeps them already.
                            if crate::dnd::state() != Some(true) {
                                crate::bar::say(news.told());
                            }
                        }
                        let counts = if rules.badges {
                            count_by_pin(&list, &live.pinned, &mut |path| {
                                known
                                    .entry(path.to_string())
                                    .or_insert_with(|| recent_files::app_ids(path))
                                    .clone()
                            })
                        } else {
                            BTreeMap::new()
                        };
                        publish_counts(counts);
                    }
                    // Unreadable is not empty: old ones must not return as new.
                    None => {
                        feed = Feed::default();
                        codes = Codes::default();
                        if talks {
                            publish_chats(Err(()));
                        }
                    }
                }
                changes.recv_timeout(wait)
            } else {
                feed = Feed::default();
                codes = Codes::default();
                publish_counts(BTreeMap::new());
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
pub(crate) async fn app_notices_access(ask: bool) -> Result<&'static str, String> {
    util::blocking(move || win::notice_access(ask)).await
}

/// The apps to choose from: those with notifications now or since Booki
/// started. Empty while the feature is off.
pub(crate) async fn app_notice_sources() -> Result<Vec<NoticeSource>, String> {
    util::blocking(|| {
        let rules = &config::snapshot().app_notices;
        if !rules.enabled && !rules.badges && !rules.codes {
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
            at: 0,
        }
    }
    fn rules(show_text: bool) -> AppNoticeRules {
        AppNoticeRules {
            enabled: true,
            show_text,
            badges: false,
            codes: false,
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
    fn a_code_is_told_once_and_not_the_ones_that_were_there() {
        let mut codes = Codes::default();
        let sms = |id: u32, body: &str| Notice {
            body: body.into(),
            ..notice(id, "Messages")
        };
        let old = sms(1, "Your code is 111222");
        assert!(codes.news(std::slice::from_ref(&old)).is_empty());
        let list = [old, sms(2, "Your code is 482913"), sms(3, "See you at 5")];
        assert_eq!(codes.news(&list), [("482913".into(), "Messages".into())]);
        assert!(codes.news(&list).is_empty());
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
    fn waiting_notifications_are_counted_by_pin_also_inside_groups() {
        let pin = |id: &str, name: &str, path: &str, children| PinnedApp {
            kind: if path.is_empty() { "group" } else { "app" }.into(),
            children,
            ..serde_json::from_value(
                serde_json::json!({ "id": id, "name": name, "path": path, "args": [] }),
            )
            .unwrap()
        };
        let pinned = [
            pin(
                "g",
                "Work",
                "",
                vec![pin("c", "My chat", "chat.lnk", vec![])],
            ),
            pin("m", "mail", "mail.exe", vec![]),
            pin("x", "Other", "other.exe", vec![]),
        ];
        let list = [notice(1, "Chat"), notice(2, "Chat"), notice(3, "Mail")];
        let counts = count_by_pin(&list, &pinned, &mut |path| match path {
            "chat.lnk" => vec!["chat!app".into()],
            _ => vec![path.to_string()],
        });
        assert_eq!(counts, BTreeMap::from([("c".into(), 2), ("m".into(), 1)]));
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis() {
        assert_eq!(short("abcdef", 4), "abc…");
        assert_eq!(short("ñandú", 5), "ñandú");
    }
}
