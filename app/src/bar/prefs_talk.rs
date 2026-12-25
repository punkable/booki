//! What the page of the assistant does: it asks, and nothing changes until
//! the person says so. The key goes straight to where Windows keeps secrets
//! and is forgotten here.
use super::capy;
use super::chores;
use super::hands::Held;
use super::prefs::ask;
use super::prefs_stage::{know, Fact, Said};
use super::screen::Stage;
use super::sheet::Act;
use super::words::words;
use crate::ai_usage::UsageWindow;
use crate::assistant::Also;
use crate::host::spawn;
use crate::util::Secret;
use crate::{assistant, native_text, win};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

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

/// What became of the last thing it proposed. A few are enough to go on.
fn became(talk: &mut ask::Talk, how: &'static str) {
    if talk.lately.len() >= 6 {
        talk.lately.remove(0);
    }
    talk.lately.push(how);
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
        // An answer that comes with the window shut waits for it.
        let mut nobody = ("", String::new());
        let mut runs = Vec::new();
        let (talk, writing, written) = match (&mut self.desk.prefs, &mut self.desk.talk) {
            (Some(open), _) => {
                let state = &mut open.state;
                (&mut state.talk, &mut state.writing, &mut state.written)
            }
            (None, Some((_, talk))) => (talk, &mut nobody.0, &mut nobody.1),
            (None, None) => return,
        };
        match said {
            Said::Ready(ready) => {
                talk.ready = Some(ready);
                if ready {
                    ask_plan();
                }
            }
            Said::Live(turn, _) if turn != TURN.load(Ordering::Relaxed) => return,
            Said::Live(_, text) => {
                if talk.busy {
                    // It is written on the screen at its own pace.
                    talk.typed.get_or_insert(0);
                    talk.live = text;
                }
                return;
            }
            Said::Did(..) => return,
            Said::Begins(also) => return self.bring_about(also),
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
                if answer.say.is_empty() {
                    talk.typed = None;
                } else {
                    talk.typed.get_or_insert(0);
                    talk.said.push((true, answer.say));
                }
                talk.learned = answer.remember;
                talk.memory = assistant::memory::read().likes;
                talk.nothing = answer.nothing;
                talk.live.clear();
                talk.page = answer.page.as_deref().and_then(super::prefs::page_of);
                talk.next = answer.next;
                // Opening something is all that was asked: it is just done.
                let opens = |one: &Also| matches!(one, Also::Open(..));
                let only = answer.pinned.is_none() && answer.settings.is_empty();
                let mut also = answer.also;
                if only && talk.draft.is_none() && also.iter().all(opens) {
                    runs = std::mem::take(&mut also);
                }
                talk.also.extend(also);
                talk.wider = answer
                    .need_apps
                    .map(|many| (asked.unwrap_or_default(), many));
                let (pins, mut settings) = talk.draft.take().unwrap_or_default();
                let new = answer
                    .pinned
                    .and_then(|pins| serde_json::to_value(pins).ok());
                settings.extend(answer.settings);
                let pins = new.or(pins);
                let some = pins.is_some() || !settings.is_empty() || !talk.also.is_empty();
                talk.draft = some.then_some((pins, settings));
                ask_plan();
            }
            Said::Answer(_, Err(why)) => {
                talk.busy = false;
                talk.typed = None;
                talk.live.clear();
                talk.trouble = Some(trouble(&why));
                // The question goes back to where it can be sent again.
                if let Some((_, text)) = talk.said.pop() {
                    *writing = "ask";
                    *written = text;
                }
            }
        }
        self.show_prefs(None);
        self.see_talk();
        self.bring_about(runs);
    }

    /// What was accepted beyond where things are.
    fn bring_about(&mut self, all: Vec<Also>) {
        for one in all {
            match one {
                // These went with the pins.
                Also::Task(_) | Also::Note(_) => {}
                Also::Open(name, path, args) => {
                    let pin = crate::config::PinnedApp {
                        name,
                        path,
                        args,
                        kind: "app".into(),
                        ..Default::default()
                    };
                    self.launch(pin, None);
                }
                Also::Profile(name) => self.run(Act::Profile(name), Held::default()),
                Also::Timer(minutes) => {
                    let now = super::screen::now();
                    self.change(|pins| {
                        let mut all =
                            pins.iter_mut()
                                .flat_map(|pin| match pin.children.is_empty() {
                                    true => vec![pin],
                                    false => pin.children.iter_mut().collect(),
                                });
                        let focus = all.find(|pin| pin.widget.as_deref() == Some("focus"));
                        if let Some(pin) = focus {
                            let style = pin.style.get_or_insert_with(|| json!({}));
                            chores::begin(style, minutes, &now);
                        }
                    });
                }
            }
        }
    }

    /// She lives: what she says is written a little more, and she moves. Only
    /// while her page is open, and no more often than she needs.
    pub(super) fn beat_talk(&mut self) {
        const REST: Duration = Duration::from_secs(90);
        let now = Instant::now();
        let calm = !self.world.animations;
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        if open.state.page != "assistant" || open.state.talk.ready != Some(true) {
            open.beat_at = None;
            return;
        }
        let written = match open.state.writing {
            "ask" => open.state.written.clone(),
            _ => String::new(),
        };
        let does = |talk: &super::prefs::ask::Talk| (talk.state(&written), talk.typed.is_some());
        // What she has to do now does not wait for the end of a rest.
        let same = open.beat_for == Some(does(&open.state.talk));
        if same && open.beat_at.is_some_and(|at| at > now) {
            return;
        }
        capy::STILL.set(calm);
        let past = open.beaten.map_or(0.034, |at| (now - at).as_secs_f32());
        open.beaten = Some(now);
        let talk = &mut open.state.talk;
        let mut written_more = false;
        if let Some(typed) = talk.typed {
            let long = talk.last().map_or(0, |text| text.chars().count());
            let left = long.saturating_sub(typed);
            // Quicker the more there is: nobody waits for a long answer.
            let pace = 45.0 + left as f32 * 2.6;
            let more = (pace * past.min(0.12)).ceil() as usize;
            let next = if calm { long } else { (typed + more).min(long) };
            written_more = next != typed || (next == long && !talk.busy);
            talk.typed = (next < long || talk.busy).then_some(next);
        }
        let state = talk.state(&written);
        let (t, since) = capy::moment(state);
        if state == capy::State::Calm && !talk.sleeps && since > REST.as_secs_f32() {
            talk.sleeps = true;
            written_more = true;
        }
        let typing = talk.typed.is_some();
        open.beat_for = Some((state, typing));
        let wait = if typing {
            0.034
        } else {
            capy::next(state, t, since)
        };
        // With nothing that moves, there is only somebody's hand to wait for.
        let still = calm && !typing;
        open.beat_at = Some(now + Duration::from_secs_f32(if still { 60.0 } else { wait }));
        open.panel.touch();
        if written_more {
            self.show_prefs(None);
            self.see_talk();
        }
    }

    /// What was said last is in sight, and where to go on.
    fn see_talk(&mut self) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let talks = open.state.page == "assistant" && !open.state.talk.said.is_empty();
        if talks && open.state.writing == "ask" {
            open.panel.see_writing();
        }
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
        (talk.typed, talk.sleeps) = (None, false);
        talk.learned.clear();
        if let Some(key) = assistant::small_talk(&text) {
            // Nobody has to be paid to say good morning.
            talk.said.push((false, text));
            let says = words(native_text::current()).get(key);
            talk.said.push((true, says.into()));
            (talk.typed, talk.trouble, talk.nothing) = (Some(0), None, false);
            state.writing = "ask";
            state.written.clear();
            self.show_prefs(None);
            return self.see_talk();
        }
        // The same request again, now with the names it lacked.
        if wide {
            let asked = talk.said.iter().rposition(|(its, _)| !its);
            talk.said.truncate(asked.unwrap_or(0));
        }
        let before = talk.said.iter().map(|(its, text)| assistant::Said {
            mine: *its,
            text: text.clone(),
        });
        let draft = talk.draft.as_ref().and_then(|(pins, _)| pins.clone());
        let question = assistant::Question {
            session: open.session.clone(),
            text: text.clone(),
            before: before.collect(),
            draft: draft.and_then(|pins| serde_json::from_value(pins).ok()),
            language: native_text::current().into(),
            wide,
            now: super::screen::now(),
            lately: talk.lately.clone(),
        };
        talk.said.push((false, text));
        (talk.busy, talk.trouble, talk.undo, talk.wider) = (true, None, None, None);
        (talk.nothing, talk.well, talk.page) = (false, None, None);
        talk.next.clear();
        talk.live.clear();
        state.writing = "ask";
        state.written.clear();
        let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
        spawn(async move {
            let hears = move |text: &str| {
                let waits = TURN.load(Ordering::Relaxed) == turn;
                if waits && !text.is_empty() {
                    know(Fact::Talk(Said::Live(turn, text.into())));
                }
                waits
            };
            let answer = assistant::assistant_ask(question, kind_name, hears).await;
            know(Fact::Talk(Said::Answer(turn, answer.map(Box::new))));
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
            "memory-drop" => {
                assistant::memory::drop_like(about);
                talk.learned.retain(|like| like != about);
                talk.memory = assistant::memory::read().likes;
            }
            "ask-no" => {
                became(talk, "refused");
                talk.draft = None;
                talk.also.clear();
            }
            "ask-other" => {
                // From how the dock is, and not from what was not liked.
                became(talk, "refused");
                talk.draft = None;
                talk.also.clear();
                let text = words(native_text::current()).get("assist.otherAsk");
                self.put_question(text.into(), false);
            }
            "ask-new" => {
                TURN.fetch_add(1, Ordering::Relaxed);
                *talk = ask::Talk {
                    ready: talk.ready,
                    models: std::mem::take(&mut talk.models),
                    quota: std::mem::take(&mut talk.quota),
                    sends: talk.sends.take(),
                    memory: std::mem::take(&mut talk.memory),
                    ..Default::default()
                };
                open.session = super::pins::new_id();
            }
            "ask-yes" => {
                let Some((pins, mut settings)) = talk.draft.take() else {
                    return;
                };
                let also = std::mem::take(&mut talk.also);
                became(talk, "accepted");
                if let Some(pins) = pins {
                    settings.insert("pinned".into(), pins);
                }
                let was = |key: &String| super::prefs::build::at(&now, key).clone();
                let before = settings.keys().map(|key| (key.clone(), was(key)));
                let before: serde_json::Map<String, Value> = before.collect();
                talk.undo = (!before.is_empty()).then_some(Value::Object(before));
                for (key, value) in settings {
                    self.set_pref(&key, value);
                }
                self.keep_prefs();
                let waits = |one: &Also| !matches!(one, Also::Task(_) | Also::Note(_));
                if also.iter().any(waits) {
                    // Once the pins are on the disk: some of it counts on them.
                    spawn(async move {
                        std::thread::sleep(Duration::from_millis(500));
                        know(Fact::Talk(Said::Begins(also)));
                    });
                }
            }
            "ask-undo" => {
                let Some(Value::Object(before)) = talk.undo.take() else {
                    return;
                };
                became(talk, "undone");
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
