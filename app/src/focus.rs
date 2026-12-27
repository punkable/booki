//! Focus blocks: Windows' Do not disturb while one runs and the notification
//! when it ends. The widget only writes when a block ends (`style.endsAt`);
//! this keeps the promise, whatever happens to the dock meanwhile.
use crate::clock::now_ms;
use crate::config::{self, PinnedApp};
use crate::readings::{refresh, Reading};
use crate::{dnd, native_text, notifications};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

/// A block that ended while Booki was closed is still worth saying for this long.
const LATE_MS: i64 = 10 * 60 * 1000;
/// The clock is looked at this often while a block runs: sleep and clock
/// changes make one long wait end at the wrong time.
const LOOK: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
struct Block {
    id: String,
    ends_at: i64,
    dnd: bool,
    next_task: Option<String>,
}

fn blocks(pinned: &[PinnedApp]) -> Vec<Block> {
    let mut out = Vec::new();
    for item in pinned {
        out.extend(blocks(&item.children));
        if item.kind != "widget" || item.widget.as_deref() != Some("focus") {
            continue;
        }
        let Some(style) = &item.style else { continue };
        let ends_at = style.get("endsAt").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
        if ends_at <= 0 {
            continue;
        }
        let next_task = style
            .get("tasks")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .find(|task| task.get("done").and_then(|d| d.as_bool()) != Some(true))
            .and_then(|task| task.get("text")?.as_str())
            .map(str::to_owned);
        out.push(Block {
            id: item.id.clone(),
            ends_at,
            dnd: style.get("dnd").and_then(|v| v.as_bool()) == Some(true),
            next_task,
        });
    }
    out
}

/// What the blocks ask for at one moment.
struct Now {
    ended: Vec<Block>,
    dnd: bool,
    next_end: Option<i64>,
}

/// `told` holds the end already announced for each block.
fn look(blocks: &[Block], told: &BTreeMap<String, i64>, now: i64) -> Now {
    let running = || blocks.iter().filter(|b| b.ends_at > now);
    Now {
        ended: blocks
            .iter()
            .filter(|b| b.ends_at <= now && now - b.ends_at < LATE_MS)
            .filter(|b| told.get(&b.id) != Some(&b.ends_at))
            .cloned()
            .collect(),
        dnd: running().any(|b| b.dnd),
        next_end: running().map(|b| b.ends_at).min(),
    }
}

fn told_path() -> PathBuf {
    config::config_dir().join("focus-told.json")
}

pub(crate) fn start() {
    let changes = config::changes();
    std::thread::spawn(move || {
        let mut told: BTreeMap<String, i64> = std::fs::read(told_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        // None until the first look, which also undoes a Do not disturb that a
        // crash or a restart left behind.
        let mut quiet: Option<bool> = None;
        loop {
            let blocks = blocks(&config::snapshot().pinned);
            let now = look(&blocks, &told, now_ms());
            if quiet != Some(now.dnd) {
                // Before the notification, or Windows would hold it back.
                let result = if now.dnd || quiet.is_some() {
                    dnd::set(now.dnd).map(|_| ())
                } else {
                    dnd::restore();
                    Ok(())
                };
                if let Err(error) = result {
                    log::warn!("Do not disturb: {error}");
                }
                quiet = Some(now.dnd);
                refresh(Reading::Dnd);
            }
            if !now.ended.is_empty() {
                for block in &now.ended {
                    told.insert(block.id.clone(), block.ends_at);
                    announce(block);
                }
                told.retain(|id, _| blocks.iter().any(|b| b.id == *id));
                if let Ok(bytes) = serde_json::to_vec(&told) {
                    let _ = std::fs::write(told_path(), bytes);
                }
            }
            let waited = match now.next_end {
                None => changes.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(end) => {
                    let left = Duration::from_millis((end - now_ms()).max(0) as u64 + 5);
                    changes.recv_timeout(left.min(LOOK))
                }
            };
            if waited == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            while changes.try_recv().is_ok() {}
        }
    });
}

fn announce(block: &Block) {
    let text = native_text::focus(native_text::current());
    let body = match &block.next_task {
        Some(task) => text.next_task.replace("{task}", task),
        None => text.take_break.to_string(),
    };
    // Beside the dock or in the notch, as a reminder; Windows says it when
    // there is nothing of Booki to see.
    let seen = crate::reminders::wait_for_bar();
    let note = crate::bar::Note::news("timer", text.finished, Vec::new()).says(&*body);
    crate::bar::say(crate::bar::Note {
        urgent: true,
        stays: Some(Duration::from_secs(10)),
        ..note.toned(crate::bar::Tone::Yours)
    });
    let covered = !seen || crate::FULLSCREEN_BLACKOUT.load(std::sync::atomic::Ordering::Relaxed);
    if let Err(error) = notifications::keep(text.finished, &body, covered) {
        log::warn!("Focus notification not shown: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(value: serde_json::Value) -> PinnedApp {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn finds_blocks_inside_groups_and_the_next_task() {
        let pinned = vec![
            pin(
                serde_json::json!({ "id": "c", "kind": "widget", "widget": "clock", "style": { "endsAt": 5 } }),
            ),
            pin(
                serde_json::json!({ "id": "g", "kind": "group", "children": [
                { "id": "f", "kind": "widget", "widget": "focus", "style": {
                    "endsAt": 1000.0, "dnd": true,
                    "tasks": [{ "text": "Done", "done": true }, { "text": "Next", "done": false }] } },
                { "id": "idle", "kind": "widget", "widget": "focus", "style": { "minutes": 25 } }
            ] }),
            ),
        ];
        assert_eq!(
            blocks(&pinned),
            [Block {
                id: "f".into(),
                ends_at: 1000,
                dnd: true,
                next_task: Some("Next".into())
            }]
        );
    }

    #[test]
    fn each_end_is_announced_once_and_never_long_after() {
        let block = |id: &str, ends_at: i64, dnd: bool| Block {
            id: id.into(),
            ends_at,
            dnd,
            next_task: None,
        };
        let all = [block("a", 1_000_000, true), block("b", 2_000_000, false)];
        let mut told = BTreeMap::new();
        let before = look(&all, &told, 500_000);
        assert!(before.ended.is_empty() && before.dnd);
        assert_eq!(before.next_end, Some(1_000_000));
        let after = look(&all, &told, 1_000_000);
        assert_eq!(after.ended.len(), 1);
        assert!(
            !after.dnd,
            "quiet time ends with the block that asked for it"
        );
        told.insert("a".into(), 1_000_000);
        assert!(look(&all, &told, 1_000_100).ended.is_empty());
        // The same widget started again is another block.
        let again = [block("a", 1_500_000, false)];
        assert_eq!(look(&again, &told, 1_500_000).ended.len(), 1);
        assert!(look(&again, &told, 1_500_000 + LATE_MS).ended.is_empty());
    }
}
