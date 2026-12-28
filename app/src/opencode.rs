//! OpenCode on this PC: what it is doing, what it has used and what is left of
//! its plan. It keeps its sessions in a database that says exactly when a turn
//! began and how it ended, and what each answer took. Booki asks it for those
//! times and amounts only (win/sqlite.rs lets nothing but numbers out): never a
//! message, a title, a folder, nor the table with the keys. What is left of a
//! plan is said by OpenCode Go itself, to who gave its key to the Assistant.
use crate::bar::{Agent, News};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// The turns begun since `?1`: began, ended, went well, went wrong, and the
/// last thing written in it. Times in milliseconds. Its two ways of keeping
/// them: by session, and by message, where one that called a tool goes on.
const TURNS: [&str; 2] = [
    "SELECT s.time_busy, s.time_idle, s.idle_outcome='succeeded', \
    s.idle_outcome='failed', (SELECT m.time_updated FROM session_message m \
    WHERE m.session_id=s.id ORDER BY m.seq DESC LIMIT 1) \
    FROM session_v2 s WHERE s.time_busy >= ?1",
    "SELECT m.time_created, CASE WHEN json_extract(m.data,'$.finish')='tool-calls' THEN NULL \
    ELSE json_extract(m.data,'$.time.completed') END, json_extract(m.data,'$.error') IS NULL, \
    json_extract(m.data,'$.error') IS NOT NULL \
    AND json_extract(m.data,'$.error.name')<>'MessageAbortedError', m.time_updated \
    FROM message m WHERE m.time_created >= ?1 AND json_extract(m.data,'$.role')='assistant' \
    AND NOT EXISTS (SELECT 1 FROM message n WHERE n.session_id=m.session_id \
    AND n.time_created > m.time_created AND json_extract(n.data,'$.role')='assistant')",
];
/// Every answer since `?1`: when, its tokens, and what it cost in hundredths
/// of a cent.
const ANSWERS: [&str; 2] = [
    "SELECT time_created/1000, \
    coalesce(json_extract(data,'$.tokens.input'),0)+coalesce(json_extract(data,'$.tokens.output'),0)\
    +coalesce(json_extract(data,'$.tokens.reasoning'),0)+coalesce(json_extract(data,'$.tokens.cache.read'),0)\
    +coalesce(json_extract(data,'$.tokens.cache.write'),0), \
    CAST(round(coalesce(json_extract(data,'$.cost'),0)*10000) AS INTEGER) \
    FROM session_message WHERE time_created >= ?1 AND type='assistant'",
    "SELECT time_created/1000, \
    coalesce(json_extract(data,'$.tokens.input'),0)+coalesce(json_extract(data,'$.tokens.output'),0)\
    +coalesce(json_extract(data,'$.tokens.reasoning'),0)+coalesce(json_extract(data,'$.tokens.cache.read'),0)\
    +coalesce(json_extract(data,'$.tokens.cache.write'),0), \
    CAST(round(coalesce(json_extract(data,'$.cost'),0)*10000) AS INTEGER) \
    FROM message WHERE time_created >= ?1 AND json_extract(data,'$.role')='assistant'",
];
const DAY: i64 = 86_400;
const DAY_MS: i64 = DAY * 1000;
/// A turn that has written nothing for this long was cut short with the app.
const CUT_MS: i64 = 10 * 60_000;
/// A turn that just ended is still news for this long.
const NEWS_MS: i64 = 10_000;
/// Whoever waited this long for it went to do something else meanwhile.
const LONG_MS: i64 = 30_000;
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub(crate) struct UsageWindow {
    /// "5h", "week", "month", or another length such as "2h".
    pub label: String,
    /// Share of it that is used, 0–100, as OpenCode Go says it.
    pub percent: f32,
    /// When it starts over, as Unix seconds (0 when it is not known).
    pub resets_at: i64,
}

/// What it did in one day.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub(crate) struct Day {
    pub answers: u32,
    pub tokens: u64,
    /// Hundredths of a cent of a dollar.
    pub cost: u64,
}

/// What OpenCode uses and what is left of its plan.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub(crate) struct Usage {
    /// Its sessions are on this PC.
    pub here: bool,
    /// There is a key for OpenCode Go.
    pub key: bool,
    pub windows: Vec<UsageWindow>,
    /// The last seven days, today the last. Empty without its sessions.
    pub days: Vec<Day>,
    /// Its last answer, Unix seconds; 0 when there is none in these days.
    pub last: i64,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) enum Turn {
    Idle,
    Working,
    Done,
    Failed,
}
impl Turn {
    fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working => "working",
            Self::Done => "done",
            Self::Failed => "error",
        }
    }
}

fn folders() -> Vec<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let mut all: Vec<PathBuf> = Vec::new();
    for one in [
        set("XDG_DATA_HOME").map(PathBuf::from),
        dirs::home_dir().map(|home| home.join(".local").join("share")),
        dirs::data_local_dir(),
        dirs::config_dir(),
    ] {
        let one = one.map(|folder| folder.join("opencode"));
        if let Some(one) = one.filter(|one| !all.contains(one)) {
            all.push(one);
        }
    }
    all
}

/// Its programs with a window. A title or a terminal is never evidence of it.
pub(crate) fn is_its_program(exe: &str) -> bool {
    let file = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    ["opencode.exe", "opencode desktop.exe", "opencode-rust.exe"]
        .iter()
        .any(|name| file.eq_ignore_ascii_case(name))
}

fn stand(rows: &[Vec<Option<i64>>], now: i64) -> Turn {
    let mut latest: Option<(i64, Turn)> = None;
    for row in rows {
        let [Some(began), ended, well, failed, wrote] = row[..] else {
            continue;
        };
        match ended {
            Some(ended) if ended >= began => {
                let turn = if failed == Some(1) {
                    Turn::Failed
                } else if well == Some(1) {
                    Turn::Done
                } else {
                    Turn::Idle
                };
                if now - ended < NEWS_MS && latest.is_none_or(|(at, _)| ended > at) {
                    latest = Some((ended, turn));
                }
            }
            _ if now - wrote.unwrap_or(0).max(began) < CUT_MS => return Turn::Working,
            _ => {}
        }
    }
    latest.map_or(Turn::Idle, |(_, turn)| turn)
}

#[cfg(windows)]
fn ask(path: &std::path::Path, sql: &str, since: i64) -> Option<Vec<Vec<Option<i64>>>> {
    path.is_file()
        .then(|| crate::win::sqlite::numbers(path, sql, since))?
}
#[cfg(not(windows))]
fn ask(_: &std::path::Path, _: &str, _: i64) -> Option<Vec<Vec<Option<i64>>>> {
    None
}

/// The rows of all its databases, asked in the way that each understands.
fn rows(folders: &[PathBuf], ways: [&str; 2], since: i64) -> Option<Vec<Vec<Option<i64>>>> {
    let mut found: Option<Vec<Vec<Option<i64>>>> = None;
    for folder in folders {
        let path = folder.join("opencode.db");
        // One that keeps both has the same in them: the fuller one counts.
        let best = ways
            .iter()
            .filter_map(|way| ask(&path, way, since))
            .max_by_key(Vec::len);
        if let Some(best) = best {
            found.get_or_insert_default().extend(best);
        }
    }
    found
}

/// What OpenCode is doing; None when this version keeps it another way.
pub(crate) fn turn(folders: &[PathBuf], now: i64) -> Option<Turn> {
    rows(folders, TURNS, now - DAY_MS).map(|rows| stand(&rows, now))
}

/// Its answers since a second: when, tokens and cost. One that failed, or that has
/// not been said yet, took nothing.
fn answers(folders: &[PathBuf], since: i64) -> Option<Vec<(i64, u64, u64)>> {
    let read = |row: Vec<Option<i64>>| match row[..] {
        [Some(at), Some(tokens), Some(cost)] if tokens > 0 || cost > 0 => {
            Some((at, u64::try_from(tokens).ok()?, u64::try_from(cost).ok()?))
        }
        _ => None,
    };
    let rows = rows(folders, ANSWERS, since * 1000)?;
    Some(rows.into_iter().filter_map(read).collect())
}

/// By days, the last of them being the one that began at `midnight`.
fn by_day(all: &[(i64, u64, u64)], midnight: i64) -> Vec<Day> {
    let mut days = vec![Day::default(); 7];
    for (at, tokens, cost) in all {
        let ago = (midnight - at + DAY - 1).max(0) / DAY;
        let Some(day) = usize::try_from(ago)
            .ok()
            .and_then(|ago| days.iter_mut().rev().nth(ago))
        else {
            continue;
        };
        day.answers += 1;
        day.tokens += tokens;
        day.cost += cost;
    }
    days
}

/// All that is known of it. It reads a disk and asks a network: slow.
pub(crate) fn usage() -> Usage {
    let now = crate::clock::now_ms() / 1000;
    let midnight = now - i64::from(crate::clock::local_now().minute) * 60 - now % 60;
    let all = answers(&folders(), midnight - 6 * DAY);
    let windows = crate::assistant::windows();
    Usage {
        here: all.is_some(),
        key: !windows.is_empty() || crate::assistant::has_key(),
        windows,
        last: all.iter().flatten().map(|one| one.0).max().unwrap_or(0),
        days: all.map(|all| by_day(&all, midnight)).unwrap_or_default(),
    }
}

/// `since` in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Activity {
    pub provider: &'static str,
    pub state: &'static str,
    pub since: i64,
}

static CURRENT: Mutex<Option<Activity>> = Mutex::new(None);

/// What it is doing right now, if it does something.
pub(crate) fn current() -> Option<Activity> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// It worked for a while and it is not what the person has in front.
fn tells(ended: Turn, long: i64, cfg: &crate::config::Config) {
    let watched = is_its_program(&crate::win::foreground_exe());
    if long < LONG_MS || watched || !cfg.notch_agents {
        return;
    }
    let key = match ended {
        Turn::Done => "opencode.done",
        Turn::Failed => "opencode.failed",
        _ => return,
    };
    let word = |key: &str| crate::bar::word(crate::native_text::current(), key);
    let minutes = (long + 30_000) / 60_000;
    let time = match minutes {
        0 => "< 1 min".to_string(),
        _ => format!("{minutes} min"),
    };
    let note = crate::bar::Note::news("ai-opencode", word(key), Vec::new());
    crate::bar::say(note.says(time).of("ai"));
}

/// Follow what it does. It costs nothing while it writes nothing: Windows tells
/// when its folder changes.
pub(crate) fn start() {
    const BUSY: Duration = Duration::from_millis(1500);
    const IDLE: Duration = Duration::from_secs(15);
    crate::util::quietly(move || {
        use notify::Watcher;
        let folders = folders();
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let heard = move |event: notify::Result<notify::Event>| {
            if event.is_ok() {
                let _ = tx.send(());
            }
        };
        let mut watcher = notify::recommended_watcher(heard).ok();
        let mut watched: Vec<PathBuf> = Vec::new();
        let (mut before, mut since) = (Turn::Idle, 0);
        loop {
            let cfg = crate::config::snapshot();
            let wanted =
                cfg.notch_agents || crate::config::has_widget(&cfg.pinned, "ai", &|_| true);
            let now = crate::clock::now_ms();
            let is = match wanted {
                true => turn(&folders, now).unwrap_or(Turn::Idle),
                false => Turn::Idle,
            };
            if is != before {
                if before == Turn::Working {
                    tells(is, now - since, &cfg);
                }
                since = now;
                before = is;
                let one = Activity {
                    provider: "opencode",
                    state: is.name(),
                    since,
                };
                crate::bar::hear(News::Agent(Agent::of(&one)));
                *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) =
                    (is != Turn::Idle).then_some(one);
            }
            if let Some(watcher) = &mut watcher {
                for folder in &folders {
                    let there = !watched.contains(folder) && folder.is_dir();
                    if there
                        && watcher
                            .watch(folder, notify::RecursiveMode::NonRecursive)
                            .is_ok()
                    {
                        watched.push(folder.clone());
                    }
                }
            }
            if is == Turn::Idle {
                let woke = rx.recv_timeout(IDLE).is_ok();
                if woke && wanted {
                    std::thread::sleep(BUSY / 3);
                }
            } else {
                std::thread::sleep(BUSY);
            }
            while rx.try_recv().is_ok() {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_is_told_by_its_own_times() {
        let row = |began: i64, ended: Option<i64>, well: bool, wrote: i64| {
            vec![
                Some(began),
                ended,
                Some(i64::from(well)),
                Some(i64::from(!well)),
                Some(wrote),
            ]
        };
        let now = 10_000_000;
        let past = row(1_000, Some(2_000), true, 2_000);
        assert_eq!(stand(std::slice::from_ref(&past), now), Turn::Idle);
        // The end it carries is from the turn before.
        let busy = row(now - 60_000, Some(now - 90_000), true, now - 2_000);
        assert_eq!(stand(&[past.clone(), busy], now), Turn::Working);
        assert_eq!(
            stand(&[row(now - 9_000, Some(now - 1_000), true, 0)], now),
            Turn::Done
        );
        assert_eq!(
            stand(&[row(now - 9_000, Some(now - 1_000), false, 0)], now),
            Turn::Failed
        );
        // Closed in the middle of an answer.
        assert_eq!(
            stand(&[row(now - CUT_MS * 2, None, true, now - CUT_MS)], now),
            Turn::Idle
        );
        assert_eq!(stand(&[vec![None; 5]], now), Turn::Idle);
    }

    #[test]
    fn a_day_is_from_midnight_to_midnight() {
        let midnight = 10 * DAY + 3_600;
        let all = [
            (midnight + 5, 10, 1),
            (midnight, 1, 1),
            (midnight - 1, 100, 1),
            (midnight - 6 * DAY, 1_000, 1),
            (midnight - 6 * DAY - 1, 9_999, 1),
        ];
        let tokens: Vec<u64> = by_day(&all, midnight)
            .iter()
            .map(|day| day.tokens)
            .collect();
        assert_eq!(tokens, [1_000, 0, 0, 0, 0, 100, 11]);
    }

    #[test]
    fn only_its_own_programs_are_its() {
        assert!(is_its_program(r"C:\apps\OpenCode.exe"));
        assert!(
            !is_its_program("opencode-helper.exe") && !is_its_program("C:/OpenCode.exe/chrome.exe")
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_real_queries_read_a_database_shaped_like_theirs() {
        let folder = std::env::temp_dir().join(format!("booki-opencode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        crate::win::sqlite::create(
            &folder.join("opencode.db"),
            r#"CREATE TABLE session_v2 (id TEXT, time_busy INTEGER, time_idle INTEGER, idle_outcome TEXT);
            CREATE TABLE session_message (id TEXT, session_id TEXT, type TEXT, seq INTEGER, time_created INTEGER, time_updated INTEGER, data TEXT);
            INSERT INTO session_v2 VALUES ('a', 500000000, NULL, NULL), ('b', 1000, 2000, 'succeeded');
            INSERT INTO session_message VALUES
             ('1','a','user',1,500000000,500000000,'{}'),
             ('2','a','assistant',2,500001000,500009000,'{"tokens":{"input":100,"output":20,"reasoning":3,"cache":{"read":4000,"write":0}},"cost":0.125}'),
             ('3','a','assistant',3,500010000,500010000,'{}');"#,
        );
        let folders = [folder.join("missing"), folder.clone()];
        assert_eq!(turn(&folders, 500_015_000), Some(Turn::Working));
        assert_eq!(turn(&folders[..1], 500_015_000), None);
        // The second has not been said yet.
        let all = [(500_001, 4_123, 1_250)];
        assert_eq!(answers(&folders, 1).as_deref(), Some(&all[..]));
        assert_eq!(answers(&folders, 500_005), Some(Vec::new()));
        assert_eq!(answers(&folders[..1], 1), None);
        // As it keeps them by message: one that called a tool goes on.
        let older = folder.join("older");
        std::fs::create_dir_all(&older).unwrap();
        crate::win::sqlite::create(
            &older.join("opencode.db"),
            r#"CREATE TABLE message (id TEXT, session_id TEXT, time_created INTEGER, time_updated INTEGER, data TEXT);
            INSERT INTO message VALUES
             ('1','a',500000000,500000000,'{"role":"user"}'),
             ('2','a',500001000,500009000,'{"role":"assistant","cost":0.0125,"finish":"tool-calls","time":{"completed":500009000},"tokens":{"input":7,"output":3}}'),
             ('3','b',500002000,500003000,'{"role":"assistant","finish":"stop","time":{"completed":500003000}}');"#,
        );
        let older = [older];
        assert_eq!(turn(&older, 500_010_000), Some(Turn::Working));
        assert_eq!(turn(&older, 500_010_000 + CUT_MS), Some(Turn::Idle));
        assert_eq!(answers(&older, 1).unwrap()[0], (500_001, 10, 125));
        std::fs::write(
            folder.join("opencode.db"),
            b"not a database at all, just text",
        )
        .unwrap();
        assert_eq!(turn(&folders, 500_015_000), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
