//! Anarlog: what was said in the meetings of the person, on this PC. Its
//! command line reads its own notes, open or shut, and answers in JSON. It is
//! never told to record: that is only done in its window.
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Why {
    /// It is not on this PC, or its command line was not turned on.
    Absent,
    /// It did not answer, or not as it is known here.
    Shut,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Meeting {
    pub id: String,
    pub title: String,
    /// Seconds since 1970; 0: it did not say.
    pub at: i64,
}

/// What came out of one.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Told {
    pub summary: String,
    /// What there is to do, and is not done.
    pub tasks: Vec<String>,
    pub people: Vec<String>,
}

fn program() -> Option<PathBuf> {
    if let Some(feigned) = super::feigned("BOOKI_ANARLOG") {
        return Some(feigned);
    }
    let usual = dirs::data_local_dir();
    let usual = usual.map(|local| local.join("Anarlog").join("bin").join("anarlog.exe"));
    super::found(usual, "anarlog.exe")
}
pub(crate) fn there() -> bool {
    program().is_some()
}

fn ask(args: &[&str]) -> Result<Value, Why> {
    let program = program().ok_or(Why::Absent)?;
    let all: Vec<&str> = std::iter::once("--json")
        .chain(args.iter().copied())
        .collect();
    let (code, text) = crate::partners::run(&program, &all, None, WAIT).map_err(|_| Why::Shut)?;
    if code != 0 {
        return Err(Why::Shut);
    }
    answered(&text)
}
fn answered(text: &str) -> Result<Value, Why> {
    let all: Value = serde_json::from_str(text.trim()).map_err(|_| Why::Shut)?;
    let known = all["schema_version"] == 1 || all["schema_version"] == "1";
    known.then(|| all["data"].clone()).ok_or(Why::Shut)
}

fn line(text: &str, most: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(most).collect()
}

fn listed(data: &Value) -> Vec<Meeting> {
    let all = data.as_array().or(data["meetings"].as_array());
    let all = all.into_iter().flatten().filter_map(|one| {
        let when = ["started_at", "created_at"].iter();
        let mut when = when.filter_map(|key| crate::clock::rfc3339_seconds(one[*key].as_str()?));
        Some(Meeting {
            id: one["id"].as_str().filter(|id| !id.is_empty())?.into(),
            title: line(one["title"].as_str().unwrap_or(""), 120),
            at: when.next().unwrap_or(0),
        })
    });
    all.collect()
}

fn told(data: &Value) -> Told {
    let all = |key: &str| data[key].as_array().cloned().unwrap_or_default();
    let written = all("summaries").into_iter().chain([data["note"].clone()]);
    let mut written = written.filter_map(|one| {
        let text = one["markdown"].as_str()?.trim().to_string();
        (!text.is_empty()).then_some(text)
    });
    let tasks = all("action_items").into_iter().filter(|one| {
        let status = one["status"].as_str().unwrap_or("");
        one["completed_at"].as_str().is_none_or(str::is_empty)
            && !matches!(status, "done" | "completed" | "cancelled" | "canceled")
    });
    let tasks = tasks.filter_map(|one| Some(line(one["text"].as_str()?, 300)));
    let people = all("participants").into_iter();
    let people = people.filter_map(|one| Some(line(one["display_name"].as_str()?, 40)));
    Told {
        summary: plainly(&written.next().unwrap_or_default()),
        tasks: tasks.filter(|text| !text.is_empty()).take(30).collect(),
        people: people.filter(|name| !name.is_empty()).take(6).collect(),
    }
}

/// Its marks of Markdown would be read as they are.
fn plainly(text: &str) -> String {
    let mut all: Vec<String> = Vec::new();
    for one in text.lines() {
        let bare = one.trim().trim_start_matches('#').trim_start();
        let item = ["- [ ] ", "- [x] ", "- ", "* "].iter();
        let bare = match item.filter_map(|mark| bare.strip_prefix(mark)).next() {
            Some(item) => format!("• {item}"),
            None => bare.to_string(),
        };
        let bare = bare.replace("**", "").replace("__", "").replace('`', "");
        if !(bare.is_empty() && all.last().is_none_or(String::is_empty)) {
            all.push(bare);
        }
    }
    all.join("\n").trim().chars().take(4_000).collect()
}

/// The last ones, the newest first.
pub(crate) fn last() -> Result<Vec<Meeting>, Why> {
    let data = ask(&["meetings", "list", "--limit", "20"])?;
    let mut all = listed(&data);
    all.sort_by_key(|one| std::cmp::Reverse(one.at));
    Ok(all)
}
pub(crate) fn read(id: &str) -> Result<Told, Why> {
    // It is one of those it gave, and not an order of its own.
    if id.starts_with('-') {
        return Err(Why::Shut);
    }
    ask(&["meetings", "get", id]).map(|data| told(&data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_meeting_is_read_with_only_what_is_left_to_do() {
        let list = r#"{ "schema_version": "1", "command": "meetings.list", "data": [
            { "id": "m1", "title": " Weekly  plan ", "started_at": "2026-12-27T10:00:00Z" },
            { "id": "", "title": "none" }, { "id": "m2", "title": "", "started_at": "" } ] }"#;
        let all = listed(&answered(list).unwrap());
        assert_eq!(all.len(), 2);
        assert_eq!((&*all[0].title, all[0].at), ("Weekly plan", 1_798_365_600));
        assert_eq!(all[1].at, 0);
        assert_eq!(
            answered(r#"{"schema_version":2,"data":[]}"#),
            Err(Why::Shut)
        );
        assert_eq!(answered("error"), Err(Why::Shut));
        let one = told(&json!({
            "note": { "markdown": "mine" },
            "summaries": [{ "markdown": "## Decided\n\n\n- **Ship** it\n- [ ] Tell Ana" }],
            "participants": [{ "display_name": "Ana" }, { "display_name": "" }],
            "action_items": [
                { "text": "Send the\nbudget", "status": "open", "completed_at": null },
                { "text": "Old", "status": "done", "completed_at": "2026-12-27T10:00:00Z" },
                { "text": "Book a room", "status": "open", "completed_at": "" }
            ]
        }));
        assert_eq!(one.summary, "Decided\n\n• Ship it\n• Tell Ana");
        assert_eq!(one.tasks, ["Send the budget", "Book a room"]);
        assert_eq!(one.people, ["Ana"]);
        assert_eq!(
            told(&json!({ "note": { "markdown": "mine" } })).summary,
            "mine"
        );
    }

    #[test]
    fn no_meeting_can_end_the_dock() {
        use crate::util::batter;
        let list = json!([{ "id": "m1", "title": " Weekly  plan ", "started_at": "2026-12-27T10:00:00Z" }]);
        batter::values(&list, |data| drop(listed(data)));
        let one = json!({ "note": { "markdown": "mine" }, "summaries": [{ "markdown": "## A\n- [ ] **b**" }],
            "participants": [{ "display_name": "Ana" }],
            "action_items": [{ "text": "Send", "status": "open", "completed_at": null }] });
        batter::values(&one, |data| drop(told(data)));
        let texts = [
            r#"{"schema_version":"1","data":[]}"#,
            "## A\n\n- [ ] **b** [c](d) `e`\n1. f",
        ];
        batter::texts(&texts, |text| {
            drop((answered(text), plainly(text), line(text, 7)))
        });
    }
}
