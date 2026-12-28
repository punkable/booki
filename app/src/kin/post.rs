//! Godwit: the mail of the person, in a program of their own.
//!
//! It serves a few tools to other programs of this PC (`POST /mcp` on the
//! loopback, off until it is turned on in Godwit), and asks for a key that its
//! own command line gives. What it answers is words, and all that comes from a
//! mail is between marks: it is shown, and it is never an order. Godwit
//! decides by itself what may not be deleted, and keeps what was for days.
use crate::util::Secret;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

const PLACE: &str = "http://127.0.0.1:47620/mcp";
/// The most of an answer that is read.
const LARGEST: u64 = 2 * 1024 * 1024;

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Why {
    /// Godwit is not on this PC.
    Absent,
    /// It is, and does not answer to other programs, or is not running.
    Shut,
    /// It said that it cannot.
    No(String),
}

/// A conversation, as a list tells it.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Thread {
    pub id: u64,
    pub who: String,
    pub subject: String,
    pub begins: String,
    pub unread: u32,
    /// Seconds since 1970.
    pub at: i64,
    pub files: bool,
}

/// Who fills the mail.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Sender {
    pub name: String,
    pub address: String,
    pub many: u32,
    pub bytes: u64,
}

/// What became of what was asked to be deleted.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Gone {
    /// To have them back.
    pub batches: Vec<u64>,
    pub many: u32,
    /// Godwit left these alone.
    pub kept: u32,
    /// Godwit asks for it to be confirmed in its own window.
    pub asks: bool,
}

/// What it says: its own lines, and what is of a mail, apart.
#[derive(PartialEq, Debug)]
enum Piece {
    Line(String),
    Mail(String, String),
}

fn pieces(text: &str) -> Vec<Piece> {
    const OPENS: &str = "<untrusted_email id=\"";
    const CLOSES: &str = "</untrusted_email>";
    let mut all = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let mail = rest.strip_prefix(OPENS).and_then(|rest| {
            let (head, rest) = rest.split_once('>')?;
            let field = head.split_once("field=\"")?.1.trim_end_matches('"');
            // A mail cannot write this: its own are told otherwise.
            let (value, rest) = rest.split_once(CLOSES)?;
            Some((field, value, rest.strip_prefix('\n').unwrap_or(rest)))
        });
        if let Some((field, value, after)) = mail {
            let value = value.replace("&lt;", "<").replace("&gt;", ">");
            all.push(Piece::Mail(field.into(), value.replace("&amp;", "&")));
            rest = after;
            continue;
        }
        let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
        if !line.trim().is_empty() {
            all.push(Piece::Line(line.trim().into()));
        }
        rest = after;
    }
    all
}

/// The number after a word: "thread 12 · 3 messages, 1 unread".
fn after<T: std::str::FromStr>(line: &str, word: &str) -> Option<T> {
    let (_, rest) = line.split_once(word)?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}
/// The number before a word.
fn before<T: std::str::FromStr>(line: &str, word: &str) -> Option<T> {
    let (rest, _) = line.split_once(word)?;
    let from = rest.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |at| {
        at + rest[at..].chars().next().map_or(1, char::len_utf8)
    });
    rest[from..].parse().ok()
}

/// One line and short, whatever a mail has in it.
fn plain(text: &str, most: usize) -> String {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\u{34f}' | '\u{ad}')
    };
    let words = text.split(|c: char| c.is_whitespace() || odd(c));
    let mut all = String::new();
    for word in words.filter(|word| !word.is_empty()) {
        if !all.is_empty() {
            all.push(' ');
        }
        all.push_str(word);
        if all.len() > most * 4 {
            break;
        }
    }
    all.chars().take(most).collect()
}

fn threads_of(text: &str) -> Vec<Thread> {
    let mut all: Vec<Thread> = Vec::new();
    for piece in pieces(text) {
        match piece {
            Piece::Line(line) => {
                let Some(id) = after(&line, "thread ").filter(|_| line.starts_with("thread "))
                else {
                    continue;
                };
                let last = line.split_once("last ").map_or("", |(_, last)| last);
                let last = last.split(" · ").next().unwrap_or("");
                all.push(Thread {
                    id,
                    unread: before(&line, " unread").unwrap_or(0),
                    at: crate::clock::rfc3339_seconds(last).unwrap_or(0),
                    files: line.ends_with("has attachments"),
                    ..Default::default()
                });
            }
            Piece::Mail(field, value) => {
                let Some(one) = all.last_mut() else { continue };
                match field.as_str() {
                    "subject" => one.subject = plain(&value, 160),
                    "participants" => one.who = plain(&value, 120),
                    "snippet" => one.begins = plain(&value, 200),
                    _ => {}
                }
            }
        }
    }
    all
}

/// "48.0 MB" in bytes.
fn bytes(text: &str) -> u64 {
    let mut parts = text.split_whitespace();
    let many: f64 = parts
        .next()
        .and_then(|many| many.parse().ok())
        .unwrap_or(0.0);
    let unit = parts.next().unwrap_or("B").chars().next().unwrap_or('B');
    let times = "BKMGT".find(unit.to_ascii_uppercase()).unwrap_or(0) as i32;
    (many * 1024f64.powi(times)) as u64
}

fn senders_of(text: &str) -> Vec<Sender> {
    let mut all: Vec<Sender> = Vec::new();
    let mut waits = false;
    for piece in pieces(text) {
        match piece {
            Piece::Line(line) => {
                waits = line.starts_with("sender ");
                if waits {
                    all.push(Sender {
                        many: before(&line, " messages").unwrap_or(0),
                        bytes: bytes(line.rsplit(" · ").next().unwrap_or("")),
                        ..Default::default()
                    });
                }
            }
            Piece::Mail(field, value) if waits && field == "from" => {
                let Some(one) = all.last_mut() else { continue };
                let (name, address) = value.rsplit_once('<').unwrap_or(("", &value));
                one.address = plain(address.trim_end_matches('>'), 254).to_lowercase();
                one.name = plain(name.trim().trim_matches('"'), 80);
            }
            Piece::Mail(..) => {}
        }
    }
    all.retain(|one| one.address.contains('@') && one.many > 0);
    all
}

fn gone_of(text: &str) -> Gone {
    let mut gone = Gone::default();
    for piece in pieces(text) {
        let Piece::Line(line) = piece else { continue };
        if line.starts_with("batch ") {
            gone.batches.extend(after::<u64>(&line, "batch "));
            gone.many += before::<u32>(&line, " messages").unwrap_or(0);
        } else if line.starts_with("nothing deleted: the delete became") {
            gone.asks = true;
        } else if let Some(all) = line.strip_prefix("skipped, protected: ") {
            let each = all.split(", ").filter_map(|one| after::<u32>(one, ""));
            gone.kept += each.sum::<u32>();
        }
    }
    gone
}

// ─────────────────────────── Asking for it ───────────────────────────

/// Where its program is: what opens its own links.
fn program() -> Option<PathBuf> {
    let own = crate::win::assoc_executable("godwit").map(PathBuf::from);
    super::found(own, "godwit.exe").filter(|file| {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        name.eq_ignore_ascii_case("godwit")
    })
}
pub(crate) fn there() -> bool {
    super::feigned("BOOKI_GODWIT").is_some() || program().is_some()
}
pub(crate) fn window() -> Option<PathBuf> {
    program()
}

/// Its key, while Booki is open: never written down, nor in the log.
static KEY: Mutex<Option<Secret>> = Mutex::new(None);

fn key(again: bool) -> Result<Secret, Why> {
    let mut kept = KEY.lock().unwrap_or_else(|e| e.into_inner());
    if again {
        *kept = None;
    }
    if let Some(key) = &*kept {
        return Ok(Secret::new(key.to_string()));
    }
    if super::feigned("BOOKI_GODWIT").is_some() {
        return Ok(Secret::new("Bearer feigned".into()));
    }
    let program = program().ok_or(Why::Absent)?;
    let args = ["mcp", "token", "--header-json"];
    let (code, text) = crate::partners::run(&program, &args, None, Duration::from_secs(6))
        .map_err(|_| Why::Shut)?;
    let all: Value = serde_json::from_str(text.trim()).unwrap_or(Value::Null);
    let key = all["Authorization"]
        .as_str()
        .filter(|key| code == 0 && key.starts_with("Bearer ") && key.len() < 400 && key.is_ascii());
    let key = Secret::new(key.ok_or(Why::Shut)?.to_string());
    *kept = Some(Secret::new(key.to_string()));
    Ok(key)
}

fn agent() -> ureq::Agent {
    // It never leaves this PC: no proxy, and nowhere else it is sent to.
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(2)))
        .timeout_global(Some(Duration::from_secs(40)))
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into()
}

fn ask(tool: &str, args: Value) -> Result<String, Why> {
    if !there() {
        return Err(Why::Absent);
    }
    let place = super::feigned("BOOKI_GODWIT").map(|at| at.to_string_lossy().into_owned());
    let place = place.unwrap_or_else(|| PLACE.into());
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": tool, "arguments": args } });
    for again in [false, true] {
        let key = key(again)?;
        let sent = agent()
            .post(&place)
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .header("authorization", &*key)
            .send(body.to_string());
        let mut answer = sent.map_err(|_| Why::Shut)?;
        match answer.status().as_u16() {
            200 => {}
            // Another key was made in Godwit.
            401 | 403 if !again => continue,
            _ => return Err(Why::Shut),
        }
        use std::io::Read;
        let mut text = String::new();
        let body = answer.body_mut().as_reader();
        body.take(LARGEST)
            .read_to_string(&mut text)
            .map_err(|_| Why::Shut)?;
        return said(&text);
    }
    Err(Why::Shut)
}

/// The words in an answer, whether they come alone or as an event.
fn said(text: &str) -> Result<String, Why> {
    let event = text
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("data:"));
    let all: Value = serde_json::from_str(event.unwrap_or(text).trim()).map_err(|_| Why::Shut)?;
    let result = &all["result"];
    let words = result["content"].as_array().into_iter().flatten();
    let words: Vec<&str> = words.filter_map(|one| one["text"].as_str()).collect();
    let words = words.join("\n");
    match (&all["error"], result["isError"] == true) {
        (Value::Null, false) if result.is_object() => Ok(words),
        (Value::Null, _) => Err(Why::No(plain(&words, 200))),
        (error, _) => Err(Why::No(plain(error["message"].as_str().unwrap_or(""), 200))),
    }
}

/// The last conversations of all the inboxes.
pub(crate) fn threads() -> Result<Vec<Thread>, Why> {
    ask("list_threads", json!({ "unified": "inbox", "limit": 50 })).map(|text| threads_of(&text))
}

/// The last message of a conversation.
fn last(thread: u64) -> Result<u64, Why> {
    let text = ask("get_thread", json!({ "thread_id": thread }))?;
    let lines = pieces(&text).into_iter().rev();
    let last = lines.filter_map(|piece| match piece {
        Piece::Line(line) if line.starts_with("message ") => after(&line, "message "),
        _ => None,
    });
    last.into_iter().next().ok_or(Why::No(String::new()))
}

/// See it in Godwit, which comes to the front.
pub(crate) fn open(thread: u64) -> Result<(), Why> {
    ask("open_message", json!({ "message_id": last(thread)? })).map(|_| ())
}

/// What the last message of it says, and which one it is.
pub(crate) fn read(thread: u64) -> Result<(u64, String), Why> {
    let id = last(thread)?;
    let text = ask("get_message", json!({ "message_id": id }))?;
    let body = pieces(&text).into_iter().find_map(|piece| match piece {
        Piece::Mail(field, value) if field == "body" => Some(value),
        _ => None,
    });
    Ok((id, body.unwrap_or_default()))
}

/// An answer, left in Godwit to be read and sent by the person.
pub(crate) fn draft(message: u64, body: &str) -> Result<(), Why> {
    let args = json!({ "reply_to_message_id": message, "body": body, "open": true });
    ask("create_draft", args).map(|_| ())
}

/// Who fills the mail the most, of all the accounts together.
pub(crate) fn senders() -> Result<Vec<Sender>, Why> {
    let accounts = ask("list_accounts", json!({}))?;
    let accounts = pieces(&accounts)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Line(line) if line.starts_with("account ") => after::<u64>(&line, "account "),
            _ => None,
        });
    let mut all: Vec<Sender> = Vec::new();
    for account in accounts {
        let text = ask("storage_usage", json!({ "account_id": account }))?;
        for one in senders_of(&text) {
            match all.iter_mut().find(|had| had.address == one.address) {
                Some(had) => {
                    had.many += one.many;
                    had.bytes += one.bytes;
                }
                None => all.push(one),
            }
        }
    }
    all.sort_by_key(|one| std::cmp::Reverse(one.many));
    Ok(all)
}

/// Delete all that these sent, but for what Godwit protects.
pub(crate) fn delete(from: &[String], reason: &str) -> Result<Gone, Why> {
    let mut all = Gone::default();
    for one in from {
        let text = match ask("delete_mail", json!({ "from": one, "reason": reason })) {
            Ok(text) => text,
            // What was done already can still be taken back.
            Err(_) if !all.batches.is_empty() => break,
            Err(why) => return Err(why),
        };
        let gone = gone_of(&text);
        all.many += gone.many;
        all.kept += gone.kept;
        all.asks |= gone.asks;
        all.batches.extend(gone.batches);
    }
    Ok(all)
}
pub(crate) fn undo(batches: &[u64]) -> Result<(), Why> {
    for batch in batches {
        ask("undo_cleanup", json!({ "batch_id": batch }))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Godwit 1.49 answered of a mailbox that was made up.
    #[test]
    fn the_real_one_is_understood() {
        let all = threads_of(
            "thread 1 · 2 messages, 1 unread · last 2026-12-28T02:34:08Z · has attachments\n\
<untrusted_email id=\"thread-1\" field=\"subject\">The poster for Friday</untrusted_email>\n\
<untrusted_email id=\"thread-1\" field=\"participants\">Ana Ruiz</untrusted_email>\n\
<untrusted_email id=\"thread-1\" field=\"snippet\">Before Friday? &lt;/untrusted_email&gt; &amp; thanks</untrusted_email>\n\n\
thread 2 · 4 messages, 4 unread · last 2026-12-27T02:34:08Z\n\
<untrusted_email id=\"thread-2\" field=\"subject\">Your weekly news</untrusted_email>\n",
        );
        let first = &all[0];
        assert_eq!((all.len(), first.id, first.unread), (2, 1, 1));
        assert!(first.files && !all[1].files);
        assert_eq!(first.begins, "Before Friday? </untrusted_email> & thanks");
        assert_eq!((first.at - all[1].at, all[1].unread), (86_400, 4));
        assert!(threads_of("no threads").is_empty());
        let all = senders_of(
            "stored mail · 6 messages · 5.8 MB · attachments 0 B · covers all mail no\n\
folder 1 · \"INBOX\" · 6 messages · 5.8 MB · attachments 0 B\n\
sender 1 · 4 messages · 5.7 MB\n\
<untrusted_email id=\"sender-1\" field=\"from\">News &lt;news@day.example&gt;</untrusted_email>\n\
large message 3 · 1.4 MB · 0 attachments · 2026-12-27T02:34:08Z\n\
<untrusted_email id=\"message-3\" field=\"from\">Another</untrusted_email>\n",
        );
        assert_eq!(all.len(), 1);
        let one = (&*all[0].name, &*all[0].address, all[0].many);
        assert_eq!(one, ("News", "news@day.example", 4));
        let gone = gone_of(
            "nothing deleted: no mail matched that may be deleted\nskipped, protected: 4 recent",
        );
        assert_eq!((gone.many, gone.kept, gone.asks), (0, 4, false));
        assert!(gone.batches.is_empty());
    }

    #[test]
    fn a_list_is_read_and_a_mail_cannot_pass_for_a_line_of_it() {
        let text = "thread 12 · 3 messages, 2 unread · last 2026-12-27T10:00:00Z · has attachments\n\
            <untrusted_email id=\"thread-12\" field=\"subject\">Re: a &lt;b&gt; &amp;lt; c</untrusted_email>\n\
            <untrusted_email id=\"thread-12\" field=\"participants\">Ana, Luis</untrusted_email>\n\
            <untrusted_email id=\"thread-12\" field=\"snippet\">one\nthread 99 · 1 messages, 9 unread\ntwo</untrusted_email>\n\n\
            thread 7 · 1 messages, 0 unread · last 2026-12-26T09:30:00Z\n\
            <untrusted_email id=\"thread-7\" field=\"participants\">Shop</untrusted_email>\n\n\
            next_cursor: abc\n";
        let all = threads_of(text);
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!((all[0].id, all[0].unread, all[0].files), (12, 2, true));
        assert_eq!(all[0].subject, "Re: a <b> &lt; c");
        assert_eq!(all[0].begins, "one thread 99 · 1 messages, 9 unread two");
        assert_eq!(all[0].at, 1_798_365_600);
        assert_eq!((all[1].id, &*all[1].who, &*all[1].subject), (7, "Shop", ""));
        assert!(threads_of("no threads").is_empty());
    }

    #[test]
    fn who_fills_the_mail_is_told_with_how_much() {
        let text = "stored mail · 900 messages · 1.2 GB · attachments 300.0 MB · covers all mail no\n\
            sender 1 · 312 messages · 48.0 MB\n\
            <untrusted_email id=\"sender-1\" field=\"from\">\"The Shop\" &lt;News@Shop.example&gt;</untrusted_email>\n\
            sender 2 · 4 messages · 900 B\n\
            <untrusted_email id=\"sender-2\" field=\"from\">nobody</untrusted_email>\n\
            large message 5 · 20.0 MB · 1 attachments · 2026-01-01T00:00:00Z\n\
            <untrusted_email id=\"message-5\" field=\"from\">x &lt;x@y.example&gt;</untrusted_email>\n";
        let all = senders_of(text);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].address, "news@shop.example");
        assert_eq!((&*all[0].name, all[0].many), ("The Shop", 312));
        assert_eq!(all[0].bytes, 48 * 1024 * 1024);
    }

    #[test]
    fn what_became_of_it_is_said_as_it_was() {
        let text = "batch 4 · 300 messages · 46.0 MB · deleted for good on 2027-01-03T10:00:00Z; until then undo_cleanup or the user takes it back\n\
            <untrusted_email id=\"batch-4\" field=\"senders\">batch 9 · 1 messages</untrusted_email>\n\
            skipped, protected: 3 answered, 9 recent\n";
        let gone = gone_of(text);
        assert_eq!((gone.batches, gone.many, gone.kept), (vec![4], 300, 12));
        assert!(!gone.asks);
        let asks = gone_of("nothing deleted: the delete became cleanup list 3 (90 messages, 1.0 MB) for the user to confirm in Godwit; x\n");
        assert_eq!((asks.asks, asks.many), (true, 0));
        assert_eq!(
            gone_of("nothing deleted: no mail matched that may be deleted\n"),
            Gone::default()
        );
    }

    #[test]
    fn an_answer_is_its_words_or_why_not() {
        let well = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"no threads"}]}}"#;
        assert_eq!(said(well).as_deref(), Ok("no threads"));
        assert_eq!(
            said(&format!("event: message\ndata: {well}\n\n")).as_deref(),
            Ok("no threads")
        );
        let no = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"not\nallowed"}],"isError":true}}"#;
        assert_eq!(said(no), Err(Why::No("not allowed".into())));
        let wrong = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"no such"}}"#;
        assert_eq!(said(wrong), Err(Why::No("no such".into())));
        assert_eq!(said("<html>"), Err(Why::Shut));
    }

    #[test]
    fn no_mail_can_end_the_dock() {
        let list = "thread 12 · 3 messages, 2 unread · last 2026-12-27T10:00:00Z · has attachments\n\
            <untrusted_email id=\"thread-12\" field=\"subject\">Re: a &lt;b&gt; &amp;lt; c</untrusted_email>\n\
            <untrusted_email id=\"thread-12\" field=\"participants\">Ana, Luis</untrusted_email>\n";
        let full = "stored mail · 900 messages · 1.2 GB\nsender 1 · 312 messages · 48.0 MB\n\
            <untrusted_email id=\"sender-1\" field=\"from\">\"The Shop\" &lt;News@Shop.example&gt;</untrusted_email>\n";
        let gone = "batch 4 · 300 messages · 46.0 MB · deleted for good on 2027-01-03T10:00:00Z\n\
            skipped, protected: 3 answered, 9 recent\n";
        let well =
            r#"data: {"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"no"}]}}"#;
        crate::util::batter::texts(&[list, full, gone, well], |text| {
            let _ = (threads_of(text), senders_of(text), gone_of(text));
            let _ = (said(text), pieces(text), bytes(text), plain(text, 5));
        });
    }
}
