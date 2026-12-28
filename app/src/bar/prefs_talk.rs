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
use crate::assistant::{care, Also};
use crate::host::spawn;
use crate::opencode::UsageWindow;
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

/// The conversation, one for the dock and for Settings: what is said in one is
/// there in the other. It lasts while Booki runs and is never on the disk.
#[derive(Default)]
pub(super) struct Chat {
    session: String,
    pub talk: ask::Talk,
    /// When she has to look different, when she did last, and what for.
    beat_at: Option<Instant>,
    beaten: Option<Instant>,
    beat_for: Option<(capy::State, bool)>,
    /// What was being written when its place was shut.
    pub kept: String,
    /// Something was answered while nobody looked.
    pub news: bool,
    /// The AI was just chosen on Home: without a key, it is asked for now.
    seeks_key: bool,
    /// What is being thought out was her own idea.
    own: bool,
    /// The profile that goes out of the hours of a new one.
    rest: String,
    /// The person went to another window while she was at it: her panel stays
    /// until it can be read, and shuts by itself.
    pub left: bool,
    /// A deed of the dock is being thought out.
    deed: bool,
    leaves_at: Option<Instant>,
}

impl Chat {
    pub(super) fn next(&self) -> Option<Instant> {
        self.beat_at.into_iter().chain(self.leaves_at).min()
    }
    /// The dock is being put right, or what will change of it is written.
    pub(super) fn works(&self) -> bool {
        self.deed || (self.talk.busy && self.talk.state("") == capy::State::Writes)
    }
    /// Somebody is at it again.
    pub(super) fn tended(&mut self) {
        (self.left, self.leaves_at) = (false, None);
        self.talk.sleeps = false;
    }
    /// She is thinking of it, or has not finished saying it.
    pub(super) fn at_it(&self) -> bool {
        self.talk.busy || self.talk.typed.is_some()
    }
}

/// How long it takes to read, before what says it goes.
fn reading(text: &str) -> Duration {
    let letters = text.chars().count() as u64;
    Duration::from_millis((5_000 + letters * 45).min(20_000))
}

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
    all.map(|one| (one.label, one.percent, when(one.resets_at)))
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
            takes: one.takes,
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
    fn talks_in_settings(&self) -> bool {
        let open = self.desk.prefs.as_ref();
        open.is_some_and(|open| open.state.page == "assistant")
    }
    pub(super) fn talks_on_dock(&self) -> bool {
        self.gauge_kind() == super::gauge::ASSISTANT
    }

    /// What the person is writing to her.
    fn asked(&self) -> String {
        if self.talks_on_dock() {
            let gauge = self.desk.gauge.as_ref();
            return gauge.map_or(String::new(), |gauge| gauge.written.clone());
        }
        let open = self.desk.prefs.as_ref();
        let open = open.filter(|open| open.state.writing == "ask");
        open.map_or(String::new(), |open| open.state.written.clone())
    }

    /// Have this written where it is asked, to go on from it.
    fn write_ask(&mut self, text: String) {
        if self.talks_on_dock() {
            if let Some(gauge) = &mut self.desk.gauge {
                gauge.written = text;
            }
        } else if let Some(open) = &mut self.desk.prefs {
            open.state.writing = "ask";
            open.state.written = text;
        } else {
            self.desk.chat.kept = text;
        }
    }

    /// Wherever it is seen.
    pub(super) fn show_talk(&mut self) {
        self.show_prefs(None);
        if self.talks_on_dock() {
            self.show_gauge(false);
        }
        self.see_talk();
        self.tell_tile();
    }

    /// Her card on the dock is told what she does.
    fn tell_tile(&mut self) {
        let chat = &self.desk.chat;
        let state = match chat.talk.state(&self.asked()) {
            // Asleep she would never keep still.
            capy::State::Asleep => capy::State::Calm,
            state => state,
        };
        let said = chat.talk.last().unwrap_or("").trim();
        let said: String = said.chars().take(80).collect();
        let now = super::cards::Helper {
            state,
            said,
            news: chat.news,
        };
        if self.around.readings.helper != now {
            self.around.readings.helper = now;
            self.refresh();
        }
    }

    /// Ask whether there is a key, once.
    pub(super) fn ask_ready(&mut self) {
        if self.desk.chat.talk.ready.is_none() {
            spawn(async {
                let ready = assistant::assistant_status().await.has_key;
                know(Fact::Talk(Said::Ready(ready)));
            });
        }
    }

    /// Her panel by the dock; `text`: and ask her that.
    pub(super) fn talk_here(&mut self, text: String) {
        let own =
            |pin: &crate::config::PinnedApp| pin.widget.as_deref() == Some(super::gauge::ASSISTANT);
        let pin = self.cfg.pinned.iter().find(|pin| own(pin));
        let id = pin.map(|pin| pin.id.clone());
        if !self.talks_on_dock() {
            let id = id.unwrap_or_else(|| super::gauge::ASSISTANT_ALONE.into());
            let at = self.shown.iter().position(|shown| shown.tile.id == id);
            let anchor = self.beside_tile(at);
            self.open_gauge(&id, anchor, true);
        }
        if !text.is_empty() {
            self.put_question(text, false);
        }
    }

    /// What was accepted, on the disk; with Settings open or without.
    pub(super) fn keep_all(&mut self, all: serde_json::Map<String, Value>) {
        // What is not of the dock itself changes with no show.
        if !all.is_empty() {
            self.enchant();
        }
        if self.desk.prefs.is_some() {
            for (key, value) in all {
                self.set_pref(&key, value);
            }
            return self.keep_prefs();
        }
        let mut patch = serde_json::Map::new();
        let mut now = serde_json::to_value(&self.cfg).unwrap_or_default();
        for (path, value) in all {
            // "notchLive.media" is kept with the rest of its own.
            let whole = path.split('.').next().unwrap_or(&path).to_string();
            super::prefs::build::put(&mut now, &path, value);
            patch.insert(whole.clone(), now[&whole].clone());
        }
        if let Err(error) = crate::settings_file::change_settings(Value::Object(patch)) {
            log::warn!("assistant: a change was not saved: {error}");
            super::desk::fail("status.saveError");
        }
        crate::bar::look_again();
        super::screen::tell(super::screen::Tell::Settings);
    }

    /// With the AI or without it, everywhere in Booki. The key stays kept.
    fn choose_mind(&mut self, ai: bool) {
        self.set_pref("assistantAi", ai.into());
        self.keep_prefs();
        let talk = &mut self.desk.chat.talk;
        if !ai {
            // Nobody waits for what was being asked.
            TURN.fetch_add(1, Ordering::Relaxed);
            (talk.busy, talk.wider) = (false, None);
        }
        // Known again in a moment, with what was chosen.
        talk.ready = None;
        self.desk.chat.seeks_key = ai;
        self.ask_ready();
        self.show_prefs(None);
    }

    /// Have the dock put right, on this PC and at once.
    pub(super) fn put_right(&mut self, what: &'static str) {
        self.close_menu();
        self.keep_prefs();
        let talk = &mut self.desk.chat.talk;
        (talk.trouble, talk.well, talk.undo, talk.draft) = (None, None, None, None);
        talk.nothing = false;
        self.desk.chat.deed = true;
        self.wake();
        spawn(async move {
            let done = assistant::assistant_deed(what, kind_name).await;
            know(Fact::Talk(Said::Did(what, done)));
        });
    }

    pub(super) fn did(&mut self, what: &'static str, done: Result<assistant::Done, String>) {
        self.desk.chat.deed = false;
        let words = words(native_text::current());
        let there = self.talks_in_settings() || self.talks_on_dock();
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
            if there {
                self.desk.chat.talk.well = Some(says);
                return self.show_talk();
            }
            self.say(super::notes::Note::done("info", words.get(says)));
            return;
        };
        if done.asks {
            // Something would leave the dock: seen first, wherever it began.
            if !there {
                self.open_prefs(Some("assistant"));
            }
            self.desk.chat.talk.base = serde_json::to_value(&done.before).ok();
            self.desk.chat.talk.draft = serde_json::to_value(after)
                .ok()
                .map(|pins| (Some(pins), serde_json::Map::new()));
            return self.show_talk();
        }
        // Somebody may have moved something meanwhile: theirs stays.
        let mut before = Vec::new();
        self.enchant();
        let saved = self.change(|pins| {
            before.clone_from(pins);
            *pins = care::rebase(&done.before, after, pins);
        });
        if !saved {
            self.say(super::notes::Note::failed(words.get("assist.failed")));
            return;
        }
        care::keep(before.clone());
        if there {
            let talk = &mut self.desk.chat.talk;
            talk.undo = Some(json!({ "pinned": before }));
            talk.after = Some(json!({ "pinned": self.cfg.pinned }));
            return self.show_talk();
        }
        let said = words.get(match what {
            "fix" => "assist.fixed",
            _ => "assist.done",
        });
        self.offer_back("sparkles", said.into(), before);
    }

    pub(super) fn heard_talk(&mut self, said: Said) {
        let mut runs = Vec::new();
        let mut back = None;
        let mut answered = false;
        // She thought of it by herself, and this is what came of it.
        let own = matches!(&said, Said::Answer(turn, _) if *turn == TURN.load(Ordering::Relaxed))
            && std::mem::take(&mut self.desk.chat.own);
        let talk = &mut self.desk.chat.talk;
        match said {
            Said::Ready(ready) => {
                talk.ready = Some(ready);
                // What was open before this was known.
                self.renew_flyout();
                self.look_for_hits();
                let seeks = std::mem::take(&mut self.desk.chat.seeks_key) && !ready;
                let home = self.desk.prefs.as_ref();
                if seeks && home.is_some_and(|open| open.state.page == "home") {
                    return self.go_to("mind");
                }
                if ready {
                    ask_plan();
                    if self.talks_on_dock() {
                        // It was opened before this was known.
                        self.write_in_gauge();
                    }
                    let open = self.desk.prefs.as_mut();
                    let open = open.filter(|open| {
                        open.state.page == "assistant"
                            && open.state.writing == "search"
                            && open.state.written.is_empty()
                            && open.state.sought.is_none()
                    });
                    if let Some(open) = open {
                        open.state.writing = "ask";
                        open.state.written = std::mem::take(&mut self.desk.chat.kept);
                    }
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
            Said::Quota(all) => talk.quota = all,
            Said::Models(all) => talk.models = all,
            Said::Sends(all) => talk.sends = Some(all),
            Said::Key(Ok(all)) => {
                (talk.ready, talk.gone, talk.busy) = (Some(true), false, false);
                talk.quota = all;
                talk.trouble = None;
                ask_plan();
                // Who gives a key wants it used.
                self.set_pref("assistantAi", true.into());
                self.keep_prefs();
            }
            Said::Key(Err(why)) => {
                talk.busy = false;
                talk.trouble = Some(why);
            }
            Said::Answer(turn, _) if turn != TURN.load(Ordering::Relaxed) => return,
            // With nothing to propose, or if it went wrong, nobody has to hear
            // of it.
            Said::Answer(_, answer)
                if own && !answer.as_ref().is_ok_and(|answer| answer.proposes()) =>
            {
                talk.busy = false;
                talk.live.clear();
                talk.said.pop();
                return self.show_talk();
            }
            Said::Answer(_, Ok(answer)) => {
                talk.busy = false;
                answered = true;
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
                talk.recall();
                talk.nothing = answer.nothing;
                talk.live.clear();
                talk.page = answer.page.as_deref().and_then(super::prefs::page_of);
                talk.next = answer.next;
                // Opening something is all that was asked: it is just done.
                let opens = |one: &Also| matches!(one, Also::Open(..));
                // More than a few at once are asked for first.
                let few = answer.also.len() <= 3;
                let only = few && answer.pinned.is_none() && answer.settings.is_empty();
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
                answered = true;
                // The question goes back to where it can be sent again.
                back = talk.said.pop().map(|(_, text)| text);
            }
        }
        if let Some(text) = back {
            self.write_ask(text);
        }
        if answered && !self.talks_in_settings() && !self.talks_on_dock() {
            self.tell_answer(own);
        }
        self.show_talk();
        self.bring_about(runs);
    }

    /// Once a week, for who wants it: she looks at the dock and proposes what
    /// she would change. Never in the middle of something.
    pub(super) fn ponder(&mut self) -> bool {
        let talk = &self.desk.chat.talk;
        let free = !talk.busy && talk.draft.is_none() && talk.also.is_empty();
        if !free || self.talks_in_settings() || self.talks_on_dock() {
            return false;
        }
        let asks = words(native_text::current()).get("assist.weekly");
        self.put_question(asks.into(), false);
        self.desk.chat.own = true;
        true
    }

    /// Nobody was looking when it came: it is said beside the dock, and her
    /// card keeps a mark until it is seen.
    fn tell_answer(&mut self, own: bool) {
        let words = words(native_text::current());
        let chat = &mut self.desk.chat;
        chat.news = true;
        chat.talk.typed = None;
        let says = match (&chat.talk.trouble, chat.talk.last()) {
            (Some(why), _) => words.get(&format!("assist.err.{why}")).to_string(),
            (None, Some(says)) => says.lines().next().unwrap_or("").to_string(),
            (None, None) => return,
        };
        let short: String = says.chars().take(110).collect();
        let more = if short.len() < says.len() { "…" } else { "" };
        let opens =
            super::notes::Button::new("", words.get("assist.see"), Act::Talk(String::new()));
        let title = if own {
            "review.title"
        } else {
            "assist.answered"
        };
        let note = super::notes::Note::done("sparkles", words.get(title));
        self.say(note.says(format!("{short}{more}")).with(opens));
    }

    /// What was accepted beyond where things are.
    fn bring_about(&mut self, all: Vec<Also>) {
        for one in all {
            match one {
                // These went with the pins.
                Also::Task(_) | Also::Note(_) | Also::Born(..) => {}
                Also::Update(names) => self.use_fresh(super::fresh::New::Named(names)),
                Also::Timed(name, hours) => {
                    let mut rest = std::mem::take(&mut self.desk.chat.rest);
                    if rest.is_empty() {
                        rest.clone_from(&self.cfg.last_profile);
                    }
                    if let Err(error) = crate::profiles::give_hours(&name, &hours, &rest) {
                        log::warn!("profile: {error}");
                        super::desk::fail("overhaul.failed");
                        continue;
                    }
                    let says = words(native_text::current()).get("prof.timed");
                    let says = says
                        .replace("{name}", &name)
                        .replace("{from}", &hours.from)
                        .replace("{to}", &hours.to);
                    self.say(super::notes::Note::done("clock", says));
                }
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
                Also::Mail => self.clean_mail(),
                Also::Rule(rule) => self.accept_rule(rule),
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
    /// where she is seen, and no more often than she needs.
    pub(super) fn beat_talk(&mut self) {
        const REST: Duration = Duration::from_secs(90);
        let now = Instant::now();
        let calm = !self.world.animations;
        let ready = self.desk.chat.talk.ready == Some(true);
        let near = (self.talks_in_settings() && ready) || self.talks_on_dock();
        let tile = self.her_tile().filter(|_| self.out && !self.dark);
        self.leave_talk(now);
        let written = self.asked();
        let chat = &mut self.desk.chat;
        let does = (chat.talk.state(&written), chat.talk.typed.is_some());
        // On the dock alone she keeps still until somebody comes near.
        let rests = !near && does.0 == capy::State::Calm && !self.near;
        if (!near && tile.is_none()) || rests {
            chat.beat_at = None;
            return;
        }
        // What she has to do now does not wait for the end of a rest.
        if chat.beat_for == Some(does) && chat.beat_at.is_some_and(|at| at > now) {
            return;
        }
        capy::STILL.set(calm);
        let past = chat.beaten.map_or(0.034, |at| (now - at).as_secs_f32());
        chat.beaten = Some(now);
        let talk = &mut chat.talk;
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
        if near && state == capy::State::Calm && !talk.sleeps && since > REST.as_secs_f32() {
            talk.sleeps = true;
            written_more = true;
        }
        let typing = talk.typed.is_some();
        chat.beat_for = Some((state, typing));
        let wait = match () {
            () if typing => 0.034,
            // A card is small: half the pictures are enough.
            () if !near => capy::next(state, t, since).max(0.066),
            () => capy::next(state, t, since),
        };
        // With nothing that moves, there is only somebody's hand to wait for.
        let still = calm && !typing;
        chat.beat_at = Some(now + Duration::from_secs_f32(if still { 60.0 } else { wait }));
        if self.talks_in_settings() {
            if let Some(open) = &mut self.desk.prefs {
                open.panel.touch();
            }
        }
        if self.talks_on_dock() {
            if let Some(panel) = &mut self.desk.gauge_panel {
                panel.touch();
            }
        }
        if written_more {
            self.show_talk();
        } else {
            self.tell_tile();
        }
        if let Some(at) = self.her_tile().filter(|_| tile.is_some()) {
            self.paint_tile(at);
        }
        self.wake();
    }

    /// Her card on the dock, if she has one there.
    fn her_tile(&self) -> Option<usize> {
        use super::cards::Body;
        use super::tiles::Face;
        let hers =
            |face: &Face| matches!(face, Face::Card(card) if matches!(card.body, Body::Helper(..)));
        self.shown.iter().position(|shown| hers(&shown.tile.face))
    }

    /// The person went to another window while she was at it. Once she is done,
    /// it stays as long as it takes to read.
    fn leave_talk(&mut self, now: Instant) {
        let chat = &mut self.desk.chat;
        if !chat.left || chat.at_it() {
            return;
        }
        let Some(at) = chat.leaves_at else {
            let says = chat.talk.last().unwrap_or("");
            chat.leaves_at = Some(now + reading(says));
            return;
        };
        if now < at {
            return;
        }
        let over = |panel: &super::panel::Panel| panel.shown && panel.over.is_some();
        if self.desk.gauge_panel.as_ref().is_some_and(over) {
            self.desk.chat.leaves_at = Some(now + Duration::from_secs(2));
            return;
        }
        // What waits for an answer is not forgotten.
        self.desk.chat.news = self.desk.chat.talk.draft.is_some();
        self.desk.chat.tended();
        if self.talks_on_dock() {
            self.close_gauge();
        }
        self.tell_tile();
    }

    /// What was said last is in sight, and where to go on.
    pub(super) fn see_talk(&mut self) {
        let chat = &self.desk.chat;
        if chat.talk.said.is_empty() {
            return;
        }
        let typing = chat.at_it();
        let sees = |panel: &mut super::panel::Panel| {
            let hers = |cell: &&super::sheet::Cell| {
                matches!(cell.look, super::sheet::Look::Capy(_)) && !cell.fixed
            };
            let her = panel.sheet.cells.iter().find(hers).map(|cell| cell.at[1]);
            let end = panel.sheet.beyond();
            // While she speaks, from its beginning; then, what comes of it.
            let from = her.map_or(end, |y| y - panel.sheet.view[0] - 6.0);
            panel.scroll_to(if typing { from.min(end) } else { end });
        };
        if self.talks_on_dock() {
            if let Some(panel) = &mut self.desk.gauge_panel {
                sees(panel);
            }
        }
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let there = open.state.page == "assistant";
        if there && !open.state.open.contains(ask::MORE) {
            sees(&mut open.panel);
        }
    }

    fn put_question(&mut self, text: String, wide: bool) {
        let chat = &mut self.desk.chat;
        if chat.session.is_empty() {
            chat.session = super::pins::new_id();
        }
        chat.tended();
        chat.news = false;
        let talk = &mut chat.talk;
        if text.trim().is_empty() || talk.busy {
            return;
        }
        if assistant::tells_a_secret(&text) {
            // It is not even kept in the talk.
            zeroize::Zeroize::zeroize(&mut { text });
            talk.trouble = Some("secret".into());
            if let Some(open) = &mut self.desk.prefs {
                zeroize::Zeroize::zeroize(&mut open.state.written);
            }
            if let Some(gauge) = &mut self.desk.gauge {
                zeroize::Zeroize::zeroize(&mut gauge.written);
            }
            return self.show_talk();
        }
        (talk.typed, talk.sleeps, chat.own) = (None, false, false);
        talk.learned.clear();
        if let Some(key) = assistant::small_talk(&text) {
            // Nobody has to be paid to say good morning.
            talk.said.push((false, text));
            let says = words(native_text::current()).get(key);
            talk.said.push((true, says.into()));
            (talk.typed, talk.trouble, talk.nothing) = (Some(0), None, false);
            self.write_ask(String::new());
            return self.show_talk();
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
        if draft.is_none() {
            // From here on, what changes is somebody else's.
            talk.base = serde_json::to_value(&self.cfg.pinned).ok();
        }
        let question = assistant::Question {
            session: chat.session.clone(),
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
        self.write_ask(String::new());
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
        self.show_talk();
    }

    pub(super) fn do_talk(&mut self, what: &'static str, about: &str) {
        self.keep_prefs();
        let now = self.prefs_now();
        let asked = self.asked();
        self.desk.chat.tended();
        let talk = &mut self.desk.chat.talk;
        match what {
            "ask" => {
                let text = if about.is_empty() {
                    asked
                } else {
                    about.into()
                };
                if text.trim().is_empty() {
                    if self.talks_on_dock() {
                        return self.write_in_gauge();
                    }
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
            "mood" => self.wear_mood(about),
            "mind" => self.choose_mind(about == "ai"),
            "ask-wide" => {
                if let Some((text, _)) = talk.wider.take() {
                    self.put_question(text, true);
                }
            }
            "ask-narrow" => talk.wider = None,
            "ask-stop" => {
                TURN.fetch_add(1, Ordering::Relaxed);
                talk.busy = false;
                let asked = talk.said.pop();
                let own = std::mem::take(&mut self.desk.chat.own);
                if let Some((_, text)) = asked.filter(|_| !own) {
                    self.write_ask(text);
                }
            }
            "helper-add" => {
                let pin = super::prefs_stage::new_widget(super::gauge::ASSISTANT);
                self.change(|pins| {
                    let has = |pin: &crate::config::PinnedApp| {
                        pin.widget.as_deref() == Some(super::gauge::ASSISTANT)
                    };
                    if !pins.iter().any(has) {
                        pins.push(pin);
                    }
                });
            }
            "past-back" => {
                let at: i64 = about.parse().unwrap_or_default();
                let Some(past) = care::past().into_iter().find(|one| one.at == at) else {
                    return;
                };
                let before = self.cfg.pinned.clone();
                let pins = care::back_to(past.pins, &before);
                talk.undo = Some(json!({ "pinned": before }));
                talk.after = Some(json!({ "pinned": pins }));
                care::keep(before);
                let mut all = serde_json::Map::new();
                all.insert("pinned".into(), json!(pins));
                self.keep_all(all);
            }
            "memory-drop" => {
                assistant::memory::drop_like(about);
                talk.learned.retain(|like| like != about);
                talk.recall();
            }
            "place-drop" => {
                let (app, group, goes): (String, String, bool) =
                    serde_json::from_str(about).unwrap_or_default();
                assistant::memory::drop_place(&app, &group, goes);
                talk.recall();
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
                    past: std::mem::take(&mut talk.past),
                    ..Default::default()
                };
                self.desk.chat.session = super::pins::new_id();
            }
            "ask-yes" => {
                let Some((pins, mut settings)) = talk.draft.take() else {
                    return;
                };
                let mut also = std::mem::take(&mut talk.also);
                let born = also.iter().find_map(|one| match one {
                    Also::Born(name, _) => Some(name.clone()),
                    _ => None,
                });
                if let Some(name) = born {
                    // What was proposed is for that one: the dock of now is
                    // kept before anything of it changes.
                    let first = words(native_text::current()).get("prof.first");
                    let rest = match crate::profiles::begin(&name, first) {
                        Ok(rest) => rest,
                        Err(error) => {
                            log::warn!("profile: {error}");
                            (talk.draft, talk.also) = (Some((pins, settings)), also);
                            return super::desk::fail("overhaul.failed");
                        }
                    };
                    for one in &mut also {
                        if let Also::Born(name, Some(hours)) = one {
                            self.desk.chat.rest = rest.clone();
                            *one = Also::Timed(std::mem::take(name), hours.clone());
                        }
                    }
                }
                became(talk, "accepted");
                if let Some(pins) = pins {
                    let base = talk.base.take();
                    let base = base.as_ref().unwrap_or(&now["pinned"]);
                    let pins = care::rebased(base, pins, &now["pinned"]);
                    settings.insert("pinned".into(), pins);
                    care::keep(self.cfg.pinned.clone());
                }
                let was = |key: &String| super::prefs::build::at(&now, key).clone();
                let before = settings.keys().map(|key| (key.clone(), was(key)));
                let before: serde_json::Map<String, Value> = before.collect();
                talk.undo = (!before.is_empty()).then_some(Value::Object(before));
                talk.after = Some(Value::Object(settings.clone()));
                self.keep_all(settings);
                // The pins are changed by now, and some of it counts on them.
                self.bring_about(also);
            }
            "ask-undo" => {
                let Some(Value::Object(before)) = talk.undo.take() else {
                    return;
                };
                became(talk, "undone");
                let after = talk.after.take().unwrap_or_default();
                let mut back = serde_json::Map::new();
                for (key, value) in before {
                    let is = super::prefs::build::at(&now, &key);
                    if key == "pinned" {
                        // Only what was done here, and not what came later.
                        back.insert(key, care::rebased(&after["pinned"], value, is));
                    } else if after.get(&key).is_none_or(|own| own == is) {
                        back.insert(key, value);
                    }
                }
                self.keep_all(back);
            }
            "key-give" => {
                if talk.busy {
                    return;
                }
                let Some(open) = &mut self.desk.prefs else {
                    return;
                };
                let key = Secret::new(std::mem::take(&mut open.state.written));
                open.state.writing = "search";
                if !super::prefs::mind::is_key(key.trim()) {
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
                self.desk.chat.session = super::pins::new_id();
                // Another plan, another yes.
                self.set_pref("assistantAi", false.into());
                self.set_pref("assistantWeekly", false.into());
                self.keep_prefs();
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
            "far" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.asks = Some("far".into());
                }
            }
            "far-yes" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.asks = None;
                }
                self.set_pref("assistantGlobal", true.into());
                self.keep_prefs();
            }
            // Seen here, and copied to be read somewhere else.
            "sends-copy" => {
                let Some(open) = &mut self.desk.prefs else {
                    return;
                };
                if !open.state.open.remove("sends-raw") {
                    open.state.open.insert("sends-raw");
                    let text = talk.sends.as_ref();
                    let text = text.and_then(|all| serde_json::to_string_pretty(all).ok());
                    win::set_clipboard_text(&text.unwrap_or_default());
                }
            }
            _ => {}
        }
        self.show_talk();
    }
}
