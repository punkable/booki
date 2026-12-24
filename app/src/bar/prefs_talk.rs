//! What the page of the assistant does: it asks, and nothing changes until
//! the person says so. The key goes straight to where Windows keeps secrets
//! and is forgotten here.
use super::prefs::ask;
use super::prefs_stage::{know, Fact, Said};
use super::screen::Stage;
use super::words::words;
use crate::ai_usage::UsageWindow;
use crate::host::spawn;
use crate::util::Secret;
use crate::{assistant, native_text, win};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};

/// Which question is being answered: an answer to an older one is not heard.
static TURN: AtomicU32 = AtomicU32::new(0);
const TROUBLE: [&str; 9] = [
    "shape", "key", "plan", "region", "limit", "offline", "answer", "text", "secret",
];

fn trouble(error: &str) -> String {
    let known = TROUBLE.into_iter().find(|one| *one == error);
    known.unwrap_or("offline").into()
}

fn quota(all: Vec<UsageWindow>) -> Vec<(String, f32, String)> {
    let words = words(native_text::current());
    let now = crate::clock::now_ms() / 1000;
    let when = |at: i64| {
        let hours = (at - now).max(0) / 3600;
        match hours {
            _ if at <= 0 => String::new(),
            0 => words.with("w.aiResets", "time", "< 1 h"),
            1..48 => words.with("w.aiResets", "time", &format!("{hours} h")),
            _ => words.with("w.aiResets", "time", &format!("{} d", hours / 24)),
        }
    };
    let all = all.into_iter();
    all.map(|one| (one.label, one.percent as f32, when(one.resets_at)))
        .collect()
}

fn ask_plan() {
    spawn(async {
        if let Ok(all) = assistant::assistant_quota().await {
            know(Fact::Talk(Said::Quota(quota(all))));
        }
    });
    spawn(async {
        let all = assistant::assistant_models().await.unwrap_or_default();
        let all = all.into_iter().map(|one| ask::Model {
            id: one.id,
            name: one.name,
            far: one.global,
        });
        know(Fact::Talk(Said::Models(all.collect())));
    });
}

/// What a kind of app is called, for the group it goes to.
fn kind_name(kind: &str) -> String {
    let words = words(native_text::current());
    words.get(&format!("assist.kind.{kind}")).into()
}

impl Stage {
    /// Have the dock put right, on this PC and at once.
    pub(super) fn put_right(&mut self, what: &'static str) {
        self.close_menu();
        self.keep_prefs();
        if let Some(open) = &mut self.desk.prefs {
            let talk = &mut open.state.talk;
            (talk.trouble, talk.well, talk.undo, talk.draft) = (None, None, None, None);
            talk.nothing = false;
        }
        spawn(async move {
            let done = assistant::assistant_deed(what, kind_name).await;
            know(Fact::Talk(Said::Did(what, done)));
        });
    }

    pub(super) fn did(&mut self, what: &'static str, done: Result<assistant::Done, String>) {
        let words = words(native_text::current());
        let there = self
            .desk
            .prefs
            .as_ref()
            .is_some_and(|open| open.state.page == "assistant");
        let (done, says) = match done {
            Ok(done) if done.after.is_some() => (Some(done), ""),
            Ok(_) => (None, "assist.well"),
            // What is used is only known with Learning on.
            Err(why) if why == "learn" => (None, "assist.learnOff"),
            Err(_) => (None, "assist.failed"),
        };
        let Some((done, after)) = done.and_then(|mut done| {
            let after = done.after.take()?;
            Some((done, after))
        }) else {
            if let Some(open) = self.desk.prefs.as_mut().filter(|_| there) {
                open.state.talk.well = Some(says);
                return self.show_prefs(None);
            }
            self.say(super::notes::Note::done("info", words.get(says)));
            return;
        };
        if done.asks {
            // Something would leave the dock: seen first, wherever it began.
            if !there {
                self.open_prefs(Some("assistant"));
            }
            if let Some(open) = &mut self.desk.prefs {
                open.state.talk.draft = serde_json::to_value(after)
                    .ok()
                    .map(|pins| (Some(pins), serde_json::Map::new()));
            }
            return self.show_prefs(None);
        }
        let mut same = false;
        let saved = self.change(|pins| {
            // Somebody moved something meanwhile: theirs stays.
            let now = serde_json::to_value(&*pins).ok();
            same = now == serde_json::to_value(&done.before).ok();
            if same {
                *pins = after;
            }
        });
        if !saved || !same {
            self.say(super::notes::Note::failed(words.get("assist.failed")));
            return;
        }
        if there {
            if let Some(open) = &mut self.desk.prefs {
                open.state.talk.undo = Some(json!({ "pinned": done.before }));
            }
            return self.show_prefs(None);
        }
        let said = words.get(match what {
            "fix" => "assist.fixed",
            _ => "assist.done",
        });
        self.offer_back("sparkles", said.into(), done.before);
    }

    pub(super) fn heard_talk(&mut self, said: Said) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let state = &mut open.state;
        let talk = &mut state.talk;
        match said {
            Said::Ready(ready) => {
                talk.ready = Some(ready);
                if ready {
                    ask_plan();
                }
            }
            Said::Did(..) => return,
            Said::Quota(all) => talk.quota = all,
            Said::Models(all) => talk.models = all,
            Said::Sends(all) => talk.sends = Some(all),
            Said::Key(Ok(all)) => {
                (talk.ready, talk.gone, talk.busy) = (Some(true), false, false);
                talk.quota = all;
                talk.trouble = None;
                ask_plan();
            }
            Said::Key(Err(why)) => {
                talk.busy = false;
                talk.trouble = Some(why);
            }
            Said::Answer(turn, _) if turn != TURN.load(Ordering::Relaxed) => return,
            Said::Answer(_, Ok(answer)) => {
                talk.busy = false;
                let asked = talk.said.last().map(|(_, text)| text.clone());
                if talk.said.is_empty() {
                    return; // it was stopped
                }
                if !answer.say.is_empty() {
                    talk.said.push((true, answer.say));
                }
                talk.nothing = answer.nothing;
                talk.wider = answer
                    .need_apps
                    .map(|many| (asked.unwrap_or_default(), many));
                let (pins, mut settings) = talk.draft.take().unwrap_or_default();
                let new = answer
                    .pinned
                    .and_then(|pins| serde_json::to_value(pins).ok());
                settings.extend(answer.settings);
                let pins = new.or(pins);
                let some = pins.is_some() || !settings.is_empty();
                talk.draft = some.then_some((pins, settings));
                ask_plan();
            }
            Said::Answer(_, Err(why)) => {
                talk.busy = false;
                talk.trouble = Some(trouble(&why));
                // The question goes back to where it can be sent again.
                if let Some((_, text)) = talk.said.pop() {
                    state.writing = "ask";
                    state.written = text;
                }
            }
        }
        self.show_prefs(None);
    }

    fn put_question(&mut self, text: String, wide: bool) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let state = &mut open.state;
        let talk = &mut state.talk;
        if text.trim().is_empty() || talk.busy {
            return;
        }
        if assistant::tells_a_secret(&text) {
            // It is not even kept in the talk.
            zeroize::Zeroize::zeroize(&mut { text });
            zeroize::Zeroize::zeroize(&mut state.written);
            talk.trouble = Some("secret".into());
            return self.show_prefs(None);
        }
        // The same request again, now with the names it lacked.
        if wide {
            let asked = talk.said.iter().rposition(|(its, _)| !its);
            talk.said.truncate(asked.unwrap_or(0));
        }
        let before: Vec<Value> = talk
            .said
            .iter()
            .map(|(its, text)| json!({ "mine": its, "text": text }))
            .collect();
        let draft = talk.draft.as_ref().and_then(|(pins, _)| pins.clone());
        let question = json!({
            "session": open.session,
            "text": text,
            "before": before,
            "draft": draft,
            "language": native_text::current(),
            "wide": wide,
        });
        talk.said.push((false, text));
        (talk.busy, talk.trouble, talk.undo, talk.wider) = (true, None, None, None);
        (talk.nothing, talk.well) = (false, None);
        state.writing = "ask";
        state.written.clear();
        let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
        spawn(async move {
            let answer = match serde_json::from_value(question) {
                Ok(question) => assistant::assistant_ask(question, kind_name).await,
                Err(_) => Err("text".into()),
            };
            know(Fact::Talk(Said::Answer(turn, answer)));
        });
    }

    pub(super) fn do_talk(&mut self, what: &'static str, about: &str) {
        self.keep_prefs();
        let now = self.prefs_now();
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let state = &mut open.state;
        let talk = &mut state.talk;
        match what {
            "ask" => {
                let text = if about.is_empty() {
                    state.written.clone()
                } else {
                    about.into()
                };
                if text.trim().is_empty() {
                    return self.use_pref(super::prefs::Pref::Write("ask"), None);
                }
                self.put_question(text, false);
            }
            "deed" => {
                let deeds = ask::DEEDS.iter().map(|(deed, ..)| *deed);
                if let Some(deed) = deeds.into_iter().find(|deed| *deed == about) {
                    return self.put_right(deed);
                }
            }
            "ask-wide" => {
                if let Some((text, _)) = talk.wider.take() {
                    self.put_question(text, true);
                }
            }
            "ask-narrow" => talk.wider = None,
            "ask-stop" => {
                TURN.fetch_add(1, Ordering::Relaxed);
                talk.busy = false;
                if let Some((_, text)) = talk.said.pop() {
                    state.writing = "ask";
                    state.written = text;
                }
            }
            "ask-no" => talk.draft = None,
            "ask-yes" => {
                let Some((pins, mut settings)) = talk.draft.take() else {
                    return;
                };
                if let Some(pins) = pins {
                    settings.insert("pinned".into(), pins);
                }
                let before = settings.keys().map(|key| (key.clone(), now[key].clone()));
                talk.undo = Some(Value::Object(before.collect()));
                for (key, value) in settings {
                    self.set_pref(&key, value);
                }
                self.keep_prefs();
            }
            "ask-undo" => {
                let Some(Value::Object(before)) = talk.undo.take() else {
                    return;
                };
                for (key, value) in before {
                    self.set_pref(&key, value);
                }
                self.keep_prefs();
            }
            "key-give" => {
                if talk.busy {
                    return;
                }
                let key = Secret::new(std::mem::take(&mut state.written));
                state.writing = "search";
                if !ask::is_key(key.trim()) {
                    talk.trouble = Some("shape".into());
                    return self.show_prefs(None);
                }
                (talk.busy, talk.trouble) = (true, None);
                spawn(async move {
                    let done = assistant::assistant_key(key).await;
                    let done = done.map(quota).map_err(|why| trouble(&why));
                    know(Fact::Talk(Said::Key(done)));
                });
            }
            "key-gone" => {
                TURN.fetch_add(1, Ordering::Relaxed);
                *talk = ask::Talk {
                    ready: Some(false),
                    gone: true,
                    sends: talk.sends.take(),
                    ..Default::default()
                };
                open.session = super::pins::new_id();
                spawn(assistant::assistant_key(Secret::new(String::new())));
            }
            "far" if now["assistantGlobal"] == true => {
                let far = talk
                    .models
                    .iter()
                    .find(|one| now["assistantModel"] == one.id.as_str());
                let lost = far.is_some_and(|one| one.far);
                self.set_pref("assistantGlobal", false.into());
                if lost {
                    self.set_pref("assistantModel", "".into());
                }
                self.keep_prefs();
            }
            "far" => state.asks = Some("far".into()),
            "far-yes" => {
                state.asks = None;
                self.set_pref("assistantGlobal", true.into());
                self.keep_prefs();
            }
            // Seen here, and copied to be read somewhere else.
            "sends-copy" if !state.open.remove("sends-raw") => {
                state.open.insert("sends-raw");
                let text = talk.sends.as_ref();
                let text = text.and_then(|all| serde_json::to_string_pretty(all).ok());
                win::set_clipboard_text(&text.unwrap_or_default());
            }
            _ => {}
        }
        self.show_prefs(None);
    }
}
