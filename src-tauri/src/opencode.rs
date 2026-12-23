//! OpenCode keeps its sessions in a database that says exactly when a turn
//! began and how it ended, and how many tokens each answer took. Booki asks
//! it for those times and counts only (win/sqlite.rs lets nothing but numbers
//! out): never a message, a title, a folder, nor the table with the keys.
use std::path::{Path, PathBuf};

/// The turns begun since `?1`: began, ended, went well, stopped by the person,
/// and the last thing written in it. Times in milliseconds.
const TURNS: &str = "SELECT s.time_busy, s.time_idle, s.idle_outcome='succeeded', \
    s.idle_outcome='failed', (SELECT m.time_updated FROM session_message m \
    WHERE m.session_id=s.id ORDER BY m.seq DESC LIMIT 1) \
    FROM session_v2 s WHERE s.time_busy >= ?1";
/// Every answer since `?1`: when, and its tokens, counted like Claude's.
const ANSWERS: &str = "SELECT time_created/1000, \
    coalesce(json_extract(data,'$.tokens.input'),0)+coalesce(json_extract(data,'$.tokens.output'),0)\
    +coalesce(json_extract(data,'$.tokens.reasoning'),0)+coalesce(json_extract(data,'$.tokens.cache.read'),0)\
    +coalesce(json_extract(data,'$.tokens.cache.write'),0) \
    FROM session_message WHERE time_created >= ?1 AND type='assistant'";
const DAY_MS: i64 = 86_400_000;
/// A turn that has written nothing for this long was cut short with the app.
const CUT_MS: i64 = 10 * 60_000;
/// A turn that just ended is still news for this long.
const NEWS_MS: i64 = 10_000;

#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) enum Turn {
    Idle,
    Working,
    Done,
    Failed,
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
                if now - ended < NEWS_MS && latest.map_or(true, |(at, _)| ended > at) {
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
fn ask(path: &Path, sql: &str, since: i64) -> Option<Vec<Vec<Option<i64>>>> {
    path.is_file()
        .then(|| crate::win::sqlite::numbers(path, sql, since))?
}
#[cfg(not(windows))]
fn ask(_: &Path, _: &str, _: i64) -> Option<Vec<Vec<Option<i64>>>> {
    None
}

/// What OpenCode is doing; None when this version keeps it another way.
pub(crate) fn turn(folders: &[PathBuf], now: i64) -> Option<Turn> {
    let found: Vec<Turn> = folders
        .iter()
        .filter_map(|folder| ask(&folder.join("opencode.db"), TURNS, now - DAY_MS))
        .map(|rows| stand(&rows, now))
        .collect();
    [Turn::Working, Turn::Failed, Turn::Done, Turn::Idle]
        .into_iter()
        .find(|turn| found.contains(turn))
}

/// `(when in seconds, tokens)` of each answer since then.
pub(crate) fn answers(folders: &[PathBuf], since: i64) -> Vec<(i64, u64)> {
    folders
        .iter()
        .filter_map(|folder| ask(&folder.join("opencode.db"), ANSWERS, since * 1000))
        .flatten()
        .filter_map(|row: Vec<Option<i64>>| match row[..] {
            [Some(at), Some(tokens)] => Some((at, u64::try_from(tokens).ok()?)),
            _ => None,
        })
        .collect()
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
             ('2','a','assistant',2,500001000,500009000,'{"tokens":{"input":100,"output":20,"reasoning":3,"cache":{"read":4000,"write":0}}}'),
             ('3','a','assistant',3,500010000,500010000,'{}');"#,
        );
        let folders = [folder.join("missing"), folder.clone()];
        assert_eq!(turn(&folders, 500_015_000), Some(Turn::Working));
        assert_eq!(turn(&folders[..1], 500_015_000), None);
        assert_eq!(answers(&folders, 1), [(500_001, 4_123), (500_010, 0)]);
        assert_eq!(answers(&folders, 500_005), [(500_010, 0)]);
        std::fs::write(
            folder.join("opencode.db"),
            b"not a database at all, just text",
        )
        .unwrap();
        assert_eq!(turn(&folders, 500_015_000), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
