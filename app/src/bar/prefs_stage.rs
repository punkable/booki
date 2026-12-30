//! The window of Settings, and what its controls do: keep a value, ask
//! Windows for something, or go to another page.
use super::desk::{text, Anchor, Known};
use super::notes::{Button, Note};
use super::panel::{Panel, Used};
use super::prefs::{
    self, apps, ask, build, home, look, profiles, themes, told, tools, widgets, Eyes, Pref, Prefs,
    Program, Screen, Update,
};
use super::prefs_tools::{ask_profiles, ask_tools, look_at_tools};
use super::screen::{tell, Stage, Tell};
use super::sheet::{Act, Kind, Look, Renew};
use super::skin::{skin, Skin};
use super::tiles::Picture;
use super::words::words;
use crate::assistant::care;
use crate::config::PinnedApp;
use crate::host::spawn;
use crate::{native_text, win};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// While something is dragged along it is kept this often.
const KEEPS: Duration = Duration::from_millis(120);
/// What was pressed once waits this long for the second time.
const ARMED: Duration = Duration::from_secs(4);
const USUAL: [f32; 2] = [980.0, 760.0];

pub(super) struct Open {
    pub panel: Panel,
    pub skin: Skin,
    pub state: Prefs,
    /// Windows draws its Mica behind.
    mica: Option<(bool, bool)>,
    /// What was asked of Windows for it: glass, and dark.
    behind: Option<(bool, bool)>,
    /// How it was painted the last time.
    seen: Option<Skin>,
    /// The pages before this one, to go back.
    past: Vec<&'static str>,
    /// What was changed and is not on the disk yet.
    waits: Map<String, Value>,
    keep_at: Option<Instant>,
    disarm_at: Option<Instant>,
    /// When she of the Assistant moves again, and when she did last.
    cities: Vec<Value>,
    /// The pin that is in the hand.
    carried: Option<String>,
    /// What was changed of a pin and is not kept yet: its style and its name.
    /// Never the whole dock, which others change too.
    edited: Option<Edited>,
    /// How the dock was before each change while this window is open.
    back: Vec<Vec<PinnedApp>>,
}

/// So many of them can be taken back.
const STEPS: usize = 30;

#[derive(Default)]
struct Edited {
    id: String,
    style: Option<Value>,
    name: Option<String>,
}

impl Open {
    pub(super) fn next(&self) -> Option<Instant> {
        let caret = self.panel.next();
        let all = [caret, self.keep_at, self.disarm_at];
        all.into_iter().flatten().min()
    }

    fn edit(&mut self, id: String) -> &mut Edited {
        if self.edited.as_ref().is_none_or(|edited| edited.id != id) {
            self.edited = Some(Edited {
                id,
                ..Default::default()
            });
        }
        self.edited.get_or_insert_default()
    }
}

/// What was asked for, once it is known.
pub(crate) enum Fact {
    Autostart(bool),
    Screens(Vec<Screen>),
    Programs(Vec<Program>),
    Taken(Vec<String>),
    Update(Update),
    Told(u8, &'static str),
    /// A folder was chosen for a setting.
    Chosen(&'static str, Value),
    Deeds(Vec<told::Deed>),
    Learned(told::Learned),
    Access(String),
    Senders(Vec<Program>),
    /// A colour of the screen, for the accent or for a pin.
    Colour(String, bool),
    Shelf(prefs::Shelf),
    /// The profiles of the lights, and whether a mouse can be told its speed.
    Handles(Option<Vec<String>>, bool),
    /// What was said to be done by itself, and what OpenCode understood.
    Ruled(String, Result<Value, String>),
    Ideas(Vec<home::Idea>),
    Summary(crate::rhythms::Summary),
    /// What OpenCode thought of, from that summary.
    Thought(crate::rhythms::Summary, Result<Value, String>),
    /// What of the dock is used the most, and out of how many days.
    Most(prefs::Most),
    Weight(crate::metrics::AppUsage),
    Profiles(Vec<profiles::Profile>),
    Copy(crate::keeper::How),
    Deleted(Vec<(String, String)>),
    Tools(Vec<tools::Tool>),
    CameraModels(Vec<String>),
    Endpoints(Vec<(String, String, String)>),
    Levels(bool, u16),
    /// One of them ended what it was doing, well or not.
    ToolDone(String, Option<String>),
    Recovery(Option<(String, bool)>),
    /// A page, its icon and the group it goes to.
    Site(String, Option<String>, Option<String>),
    Review(profiles::Review),
    /// A file that came: shut, or what it has.
    Asks(String, bool),
    Came(Box<crate::carry::Came>),
    Talk(Said),
    Missing(Vec<String>),
    ClipFailed(bool),
    Cities(Vec<serde_json::Value>),
    /// A shortcut can be a pin's: its id, why not, and which.
    PinKeys(String, String, String),
    Look,
}

/// What the assistant answered.
pub(crate) enum Said {
    Ready(bool),
    Quota(Vec<(String, f32, String)>),
    Models(Vec<ask::Model>),
    Sends(Value),
    /// What is being answered to the question of this number, so far.
    Live(u32, String),
    /// To the question of this number.
    Answer(u32, Result<Box<crate::assistant::Answer>, String>),
    /// What Booki did by itself, and which of its deeds it was.
    Did(&'static str, Result<crate::assistant::Done, String>),
    /// The key was taken, or why not.
    Key(Result<Vec<(String, f32, String)>, String>),
}

pub(super) fn know(fact: Fact) {
    tell(Tell::Known(Known::Fact(fact)));
}

impl Open {
    /// Something of a page is open, and not the page itself.
    fn inside(&self) -> bool {
        let state = &self.state;
        let page = state.pin.is_some() || state.draft.is_some() || state.review.is_some();
        page || state.news || state.carry.inside()
    }
}

impl Stage {
    /// Open Settings at a page, at what one pin of the dock has, or at what
    /// the last version brought.
    pub(super) fn open_prefs(&mut self, tab: Option<&str>) {
        self.show_prefs_at(if tab == Some(NEWS) {
            Some("about")
        } else {
            tab
        });
        if tab == Some(NEWS) {
            self.do_pref("whats-new", String::new());
        }
        if let Some(kind) = tab.and_then(|tab| tab.strip_prefix("menus:")) {
            self.do_pref("menu-of", kind.into());
        }
        if tab == Some("apps:add") {
            self.do_pref("add-apps", String::new());
        }
        let pin = tab.and_then(|tab| tab.strip_prefix("widget:"));
        // Straight to where a calendar is given, ready to be written.
        let agenda = pin.and_then(|pin| pin.strip_suffix("#agenda"));
        let pin = agenda.or(pin);
        let pin = pin.map(crate::util::percent_decoded);
        if let Some(id) = pin.filter(|id| self.any_pin(id).is_some()) {
            self.see_pin(Some(id), None);
            if let Some(open) = self.desk.prefs.as_mut().filter(|_| agenda.is_some()) {
                let title = words(native_text::current()).get("agenda.title");
                open.state.sought = Some(title.into());
                open.state.writing = "agenda";
                self.show_prefs(Some(true));
            }
        }
    }

    fn show_prefs_at(&mut self, page: Option<&str>) {
        let page = page.and_then(prefs::page_of);
        if let Some(open) = &mut self.desk.prefs {
            open.panel.bring();
            if let Some(page) = page {
                self.go_to(page);
            }
            return;
        }
        let title = native_text::text(native_text::current()).settings_title;
        // As it is all day, before this window is drawn.
        let rest = win::private_memory(std::process::id());
        let kept = Kept::read();
        let size = if kept.size[0] > 0.0 { kept.size } else { USUAL };
        let panel = match Panel::framed(&self.paint, title, size) {
            Ok(panel) => panel,
            Err(error) => {
                log::warn!("Settings could not be drawn: {error}");
                return super::desk::fail("overhaul.failed");
            }
        };
        win::set_capture_visible(panel.window().0 as isize, self.cfg.capture_visible);
        let mut state = Prefs {
            page: page.unwrap_or("home"),
            ..Default::default()
        };
        state.facts.version = env!("CARGO_PKG_VERSION").into();
        state.facts.update = crate::updates::state();
        state.facts.looked = crate::updates::looked();
        state.facts.rest = rest.map(|bytes| bytes / 1024 / 1024);
        state.facts.taken = crate::hotkeys::hotkeys_refused();
        (state.mine, state.setup_seen) = (kept.mine, kept.setup_seen);
        if page.is_none() {
            state.page = prefs::page_of(&kept.page).unwrap_or("home");
        }
        self.desk.prefs = Some(Box::new(Open {
            panel,
            skin: self.prefs_skin(),
            state,
            mica: None,
            behind: None,
            seen: None,
            past: Vec::new(),
            waits: Map::new(),
            keep_at: None,
            disarm_at: None,
            cities: Vec::new(),
            carried: None,
            edited: None,
            back: Vec::new(),
        }));
        ask_tools();
        self.show_prefs(None);
        self.ask_facts();
        ask_recovery();
        if let Some(open) = &self.desk.prefs {
            open.panel.bring();
        }
    }

    pub(super) fn shut_prefs(&mut self) {
        self.keep_prefs();
        super::shows::stop();
        if let Some(mut open) = self.desk.prefs.take() {
            if open.state.writing == "ask" {
                self.desk.chat.kept = std::mem::take(&mut open.state.written);
            }
            Kept {
                mine: open.state.mine.clone(),
                page: open.state.page.into(),
                setup_seen: open.state.setup_seen,
                size: open.panel.usual_size().unwrap_or_default(),
            }
            .write();
            open.panel.listen(false);
            open.panel.hide();
            open.panel.destroy();
        }
        if let Some(desk) = super::parts::forget_desk() {
            // Three megabytes that only these previews need.
            self.pictures.forget(&desk);
        }
        self.paint.trim(Duration::ZERO);
        win::platform::give_back(Duration::from_secs(3));
        self.close_menu();
    }

    /// It is read more than looked at: plain, in the theme that was chosen.
    fn prefs_skin(&self) -> Skin {
        let mut cfg = self.cfg.clone();
        cfg.surface_style = "solid".into();
        cfg.surface_color = "auto".into();
        cfg.material_strength = 100;
        let mut plain = skin(&cfg, &self.world, self.said_at.hour.into());
        if !plain.strong() {
            plain.fill.0 = if plain.dark { [32; 3] } else { [243; 3] };
        }
        plain.fill.1 = 1.0;
        plain
    }

    pub(super) fn prefs_now(&self) -> Value {
        let mut now = serde_json::to_value(&self.cfg).unwrap_or_default();
        if let (Some(open), Some(all)) = (&self.desk.prefs, now.as_object_mut()) {
            for (key, value) in &open.waits {
                all.insert(key.clone(), value.clone());
            }
        }
        // The style of the pin whose page is open, as one more part of it.
        if let Some(open) = &self.desk.prefs {
            if let Some(edited) = &open.edited {
                if let Some(pin) = pin_in(&mut now, &edited.id) {
                    if let Some(style) = &edited.style {
                        pin["style"] = style.clone();
                    }
                    if let Some(name) = &edited.name {
                        pin["name"] = name.as_str().into();
                    }
                }
            }
            let pin = open
                .state
                .pin
                .as_deref()
                .and_then(|id| pin_in(&mut now, id));
            let style = pin.map(|pin| pin["style"].clone());
            let draft = || open.state.draft.as_ref()?.style.clone();
            let style = style.or_else(draft).filter(Value::is_object);
            if open.state.pin.is_some() || open.state.draft.is_some() {
                now["pin"] = style.unwrap_or_else(|| json!({}));
            }
            if let Some(id) = &open.state.rule {
                now["rule"] = now["rules"][id.as_str()].clone();
            }
        }
        now
    }

    /// Draw it as it is now; `reveal` brings what was looked for into sight.
    pub(super) fn show_prefs(&mut self, reveal: Option<bool>) {
        let now = self.prefs_now();
        self.world.host_blur = win::platform::host_blur();
        let look = self.prefs_skin();
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        self.trims_at.get_or_insert_with(super::goes::trims);
        // One conversation, wherever it is seen.
        open.state.talk = self.desk.chat.talk.clone();
        if open.state.page == "appearance" && open.state.before.is_none() {
            // How it was when the page was opened, to come back to it.
            // Keep device-specific switches out of saved themes, but restore
            // them along with the other controls when undoing this session.
            let mut before = look::look_of(&now);
            for key in ["reduceTransparency", "nativeMaterial"] {
                before[key] = now[key].clone();
            }
            open.state.before = Some(before);
        }
        let Some(size) = open.panel.inside() else {
            return;
        };
        // As large as the screen, a dock that is there to stay covers its end.
        let stays = self.cfg.auto_hide_mode != "edge" && self.cfg.edge == "bottom" && self.out;
        let top = self.bar[1];
        open.state.under = match open.panel.ends().filter(|_| stays && self.bar[3] > 0.0) {
            Some((end, scale)) => ((end - top) / scale + 10.0).clamp(0.0, size[1] * 0.3),
            None => 0.0,
        };
        open.skin = look;
        // What is behind it: Mica, not with a contrast theme.
        let glass = self.world.transparency && !self.cfg.reduce_transparency && !open.skin.strong();
        let wanted = (glass, open.skin.dark);
        if open.behind != Some(wanted) {
            open.behind = Some(wanted);
            let window = open.panel.window().0 as isize;
            let there = win::platform::settings_backdrop(window, glass, open.skin.dark);
            open.mica = Some((there, open.skin.dark));
        }
        if open.mica.is_some_and(|(there, _)| there) {
            open.skin.fill.1 = 0.0;
        }
        let paint = &self.paint;
        let measure = |text: &str, size: f32, weight: i32| {
            paint.wide(text, super::paint::Type::new(size, weight))
        };
        let words = words(native_text::current());
        let eyes = Eyes {
            world: &self.world,
            around: &self.around,
            now: self.said_at,
        };
        let (sheet, place) = open.state.sheet(size, (&now, words, eyes), &measure);
        open.panel.calm = !self.world.animations;
        let desk = self.world.desktop.as_ref();
        let desk = desk.map(|file| Picture::Data(format!("desk:{file}")));
        if let Some(desk) = &desk {
            self.pictures.want(desk);
        }
        super::parts::DESK.set(desk);
        // What is already seen is not painted again.
        let was = &open.panel.sheet;
        let same = reveal == Some(false)
            && open.seen.as_ref() == Some(&open.skin)
            && (&was.cells, was.size, was.long) == (&sheet.cells, sheet.size, sheet.long);
        if same {
            return;
        }
        open.seen = Some(open.skin.clone());
        if let Err(error) = open
            .panel
            .show(paint, &open.skin, sheet, [0.0; 2], 1.0, false)
        {
            log::warn!("Settings could not be shown: {error}");
        }
        if let Some(y) = place.filter(|_| reveal == Some(true)) {
            open.panel.scroll_to(y - 60.0);
            open.state.sought = None;
        }
        self.wake();
    }

    /// Something it shows may be different.
    pub(super) fn renew_prefs(&mut self) {
        let shown = self.desk.prefs.as_ref();
        if shown.is_some_and(|open| !open.panel.pressed()) {
            self.show_prefs(Some(false));
        }
    }

    pub(super) fn go_to(&mut self, page: &'static str) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        if open.state.page != page {
            open.past.push(open.state.page);
            let old = open.past.len().saturating_sub(30);
            open.past.drain(..old);
            open.state.told = None;
        }
        open.state.page = page;
        open.state.trying = None;
        open.state.shows = false;
        open.state.changed = None;
        super::shows::stop();
        open.state.making = false;
        open.state.before = None;
        open.state.pin = None;
        (open.state.opened, open.state.aims) = (None, None);
        open.state.list = "";
        open.state.draft = None;
        open.state.refused = None;
        open.state.news = false;
        open.state.review = None;
        open.state.carry = Default::default();
        open.state.asks = None;
        open.state.chosen.clear();
        open.state.facts.cities.clear();
        // Something looked for hangs from the conversation; else one talks.
        let talks = page == "assistant" && self.desk.chat.talk.ready == Some(true);
        open.state.open.remove(super::prefs::ask::MORE);
        if talks && open.state.sought.is_some() {
            open.state.open.insert(super::prefs::ask::MORE);
        }
        let talks = talks && open.state.sought.is_none();
        open.state.writing = if talks { "ask" } else { "search" };
        open.state.written.clear();
        open.state.listens = None;
        open.panel.listen(false);
        open.panel.scroll_to(0.0);
        open.panel.scroll = 0.0;
        self.show_prefs(Some(true));
        self.ask_facts();
    }

    /// Which things of the dock open nothing any more.
    fn ask_missing(&self) {
        let pins = self.cfg.pinned.clone();
        std::thread::spawn(move || {
            let gone = crate::pin_care::missing(&pins);
            know(Fact::Missing(gone.into_iter().collect()));
        });
    }

    /// What the page that is open needs to know.
    fn ask_facts(&mut self) {
        let Some(open) = &self.desk.prefs else { return };
        match open.state.page {
            "system" => {
                std::thread::spawn(|| {
                    know(Fact::Autostart(crate::settings_file::get_autostart()));
                });
            }
            "updates" => {
                let first = crate::updates::state() == Update::Unknown;
                if first && self.cfg.look_for_updates {
                    spawn(crate::updates::look(true));
                }
            }
            "dock" => {
                std::thread::spawn(|| know(Fact::Screens(screens())));
                std::thread::spawn(|| know(Fact::Programs(programs())));
            }
            "activity" => ask_deeds(),
            "menus" => ask_shelf(false),
            "start" => {
                ask_shelf(false);
                std::thread::spawn(|| {
                    know(Fact::Autostart(crate::settings_file::get_autostart()));
                });
            }
            "notch" => self.ask_senders(false),
            "learning" => {
                self.ask_ready();
                ask_learned();
            }
            "home" => {
                self.ask_ready();
                std::thread::spawn(|| {
                    know(Fact::Autostart(crate::settings_file::get_autostart()));
                });
                ask_deeds();
                ask_weight(Duration::ZERO);
                let now = self.prefs_now();
                spawn(async move {
                    let found = crate::habits::dock_ideas().await;
                    let all = home::worth(&now, found);
                    know(Fact::Ideas(all));
                    know(Fact::Most(most_used(&now)));
                    know(Fact::Summary(crate::habits::summary()));
                });
            }
            "profiles" => ask_profiles(),
            "rules" => {
                ask_profiles();
                ask_shelf(false);
                self.ask_ready();
                super::prefs_rules::ask();
            }
            "plugins" => ask_tools(),
            "pulso"
                if crate::pulse::AVAILABLE && self.prefs_now()["mediaTools"]["pulse"] == true =>
            {
                std::thread::spawn(|| know(Fact::Endpoints(crate::pulse::sources())));
            }
            "pulso" if !crate::pulse::AVAILABLE && self.cfg.media_tools.pulso => {
                std::thread::spawn(|| know(Fact::Screens(screens())));
                super::studio::devices()
            }
            "assistant" => {
                if let Some(open) = &mut self.desk.prefs {
                    if open.state.written.is_empty() && !self.desk.chat.kept.is_empty() {
                        open.state.writing = "ask";
                        open.state.written = std::mem::take(&mut self.desk.chat.kept);
                    }
                }
                self.desk.chat.news = false;
                self.ask_ready();
                self.ask_missing();
                let talk = &mut self.desk.chat.talk;
                talk.recall();
                let past = care::past().into_iter();
                let past = past.map(|one| (one.at, care::things(&one.pins)));
                talk.past = past.collect();
            }
            "mind" => {
                self.ask_ready();
                spawn(async {
                    let sends = crate::assistant::assistant_sends().await;
                    know(Fact::Talk(Said::Sends(sends.unwrap_or_default())));
                });
            }
            "apps" => {
                ask_shelf(false);
                self.ask_missing();
            }
            _ => {}
        }
    }

    /// Whether Windows lets it hear other apps, and which ones speak.
    fn ask_senders(&self, asks: bool) {
        let rules = &self.prefs_now()["appNotices"];
        let reads = ["enabled", "badges", "codes"].iter();
        if !asks && !reads.into_iter().any(|key| rules[*key] == true) {
            return;
        }
        spawn(async move {
            let access = crate::app_notices::app_notices_access(asks).await;
            know(Fact::Access(access.unwrap_or("unavailable").into()));
            let all = crate::app_notices::app_notice_sources().await;
            let all = all.unwrap_or_default().into_iter().map(|one| Program {
                path: format!("shell:AppsFolder\\{}", one.id),
                id: one.id,
                name: one.name,
            });
            know(Fact::Senders(all.collect()));
        });
    }

    pub(super) fn fact(&mut self, fact: Fact) {
        // The talk is also held by the dock, with Settings shut.
        let fact = match fact {
            Fact::Talk(said) => return self.heard_talk(said),
            // These were asked for: with Settings shut meanwhile, they are done
            // all the same.
            Fact::Site(address, icon, group) => return self.add_site(&address, icon, group),
            Fact::Chosen(path, value) if self.desk.prefs.is_none() => {
                let result = if path == "mediaTools.folder" {
                    crate::config::update_soon(|cfg| {
                        cfg.media_tools.folder = value.as_str().ok_or("Invalid folder")?.into();
                        Ok(())
                    })
                } else {
                    crate::settings_file::change_settings(json!({path:value}))
                };
                if result.is_err() {
                    super::desk::fail("status.saveError");
                }
                return tell(Tell::Settings);
            }
            Fact::Update(state) => {
                self.update_is(state);
                return self.show_prefs(None);
            }
            fact => fact,
        };
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let facts = &mut open.state.facts;
        match fact {
            Fact::Autostart(on) => facts.autostart = Some(on),
            Fact::Screens(all) => facts.screens = all,
            Fact::Programs(all) => facts.programs = all,
            Fact::Taken(all) => facts.taken = all,
            Fact::Update(_) => {}
            Fact::Told(tone, key) => {
                open.state.told = Some((tone, text(key).into()));
                // It is said at the top, and this was asked far down.
                if open.state.page == "profiles" {
                    open.panel.scroll_to(0.0);
                }
            }
            Fact::Chosen(path, value) => {
                self.set_pref(path, value);
                self.keep_prefs();
            }
            Fact::Deeds(all) => facts.deeds = Some(all),
            Fact::Learned(all) => facts.learned = all,
            Fact::Access(access) => facts.access = Some(access),
            Fact::Senders(all) => facts.senders = all,
            Fact::Colour(colour, own) => return self.wear_colour(&colour, own),
            Fact::Shelf(shelf) => facts.shelf = Some(shelf),
            Fact::Handles(lights, mice) => (facts.lights, facts.mice) = (lights, mice),
            Fact::Ruled(text, answer) => return self.ruled(text, answer),
            Fact::Ideas(mut all) => {
                // What was thought of stays while its page is looked at.
                let thought = facts.ideas.drain(..).filter(|one| !one.why.is_empty());
                let mut thought: Vec<home::Idea> = thought.collect();
                thought.append(&mut all);
                facts.ideas = thought;
            }
            Fact::Summary(summary) => facts.summary = Some(summary),
            Fact::Thought(told, answer) => {
                facts.thinking = false;
                match answer {
                    Ok(answer) => {
                        let ignored = &self.cfg.ignored_app_suggestions;
                        let new = home::thought(&told, &answer, ignored);
                        facts.thought = Some(if new.is_empty() { "rhythm.nothing" } else { "" });
                        facts.ideas.retain(|one| one.why.is_empty());
                        facts.ideas.splice(0..0, new);
                    }
                    Err(error) => {
                        facts.thought = Some(match error.as_str() {
                            "key" => "help.key",
                            "off" => "help.off",
                            _ => "help.failed",
                        });
                    }
                }
            }
            Fact::Most(most) => facts.most = Some(most),
            Fact::Weight(now) => {
                facts.weight = Some(now);
                if open.state.page == "home" {
                    ask_weight(Duration::from_secs(3));
                }
            }
            Fact::Profiles(all) => facts.profiles = Some(all),
            Fact::Copy(how) => facts.copy = how,
            Fact::Deleted(all) => facts.deleted = all,
            Fact::Tools(all) => facts.tools = Some(all),
            Fact::CameraModels(models) => facts.camera_models = Some(models),
            Fact::Endpoints(all) => facts.endpoints = all,
            Fact::Levels(mic, peak) => {
                if open.state.page != "pulso" {
                    return;
                }
                facts.levels[usize::from(mic)] = peak;
            }
            Fact::ToolDone(id, why) => {
                facts.busy.retain(|one| *one != id);
                facts.trouble.retain(|(one, _)| *one != id);
                if let Some(why) = why {
                    facts.trouble.push((id, super::gauges::plainly(&why)));
                }
                look_at_tools();
            }
            Fact::Recovery(what) => facts.recovery = what,
            Fact::Review(review) => {
                open.state.carry.asks = None;
                open.state.carry.word.clear();
                open.state.review = Some(review);
                open.panel.scroll_to(0.0);
            }
            Fact::Asks(file, wrong) => {
                open.state.carry.asks = Some((file, wrong));
                open.state.carry.word.clear();
                open.state.writing = "carry.word";
                open.state.written.clear();
                open.panel.scroll_to(0.0);
            }
            Fact::Came(came) => {
                open.state.carry = prefs::carry::Carry {
                    came: Some(*came),
                    ..Default::default()
                };
                open.state.writing = "search";
                open.state.written.clear();
                open.panel.scroll_to(0.0);
            }
            Fact::Talk(_) | Fact::Site(..) => return,
            Fact::Missing(all) => facts.missing = all.into_iter().collect(),
            Fact::ClipFailed(failed) => facts.clip_failed = failed,
            Fact::Cities(all) => {
                let text = |one: &Value, key: &str| one[key].as_str().unwrap_or("").to_string();
                let about = |one: &Value| {
                    let all = [text(one, "admin1"), text(one, "country")];
                    let all: Vec<String> =
                        all.into_iter().filter(|part| !part.is_empty()).collect();
                    all.join(", ")
                };
                facts.cities = all
                    .iter()
                    .map(|one| (text(one, "name"), about(one)))
                    .collect();
                open.cities = all;
            }
            Fact::PinKeys(id, why, keys) if why == "ok" => {
                open.state.refused = None;
                let kept = (!keys.is_empty()).then_some(keys);
                self.change(|pins| {
                    if let Some(pin) = super::pins::find_mut(pins, &id) {
                        pin.hotkey = kept;
                    }
                });
            }
            Fact::PinKeys(id, why, keys) => open.state.refused = Some((id, why, keys)),
            Fact::Look => {}
        }
        self.renew_prefs();
    }

    fn add_site(&mut self, address: &str, icon: Option<String>, group: Option<String>) {
        let host = address.split("://").nth(1).unwrap_or(address);
        let host = host.split(['/', '?', '#', ':']).next().unwrap_or(host);
        let name = host.trim_start_matches("www.").to_string();
        self.change(|pins| {
            let id = super::pins::add(pins, group.as_deref(), &name, address, "app");
            if let Some(pin) = super::pins::find_mut(pins, &id) {
                pin.icon = icon;
            }
        });
        self.renew_prefs();
    }

    pub(super) fn prefs_hands(&mut self) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let now = Instant::now();
        if open.disarm_at.is_some_and(|at| at <= now) {
            open.disarm_at = None;
            open.state.armed = None;
            self.show_prefs(None);
        }
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        if open.keep_at.is_some_and(|at| at <= now) {
            self.keep_prefs();
        }
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let over = open.panel.over;
        let all = open.panel.hear(&self.paint);
        if open.panel.over != over {
            self.try_on();
        }
        for used in all {
            self.desk.chat.talk.sleeps = false;
            match used {
                // Several at once, as in Explorer.
                Used::Act(_, Act::Pref(Pref::Do("pin-open" | "pin-fold", id)), held)
                    if held.ctrl || held.shift =>
                {
                    if let Some(open) = &mut self.desk.prefs {
                        let chosen = &mut open.state.chosen;
                        match chosen.iter().position(|other| *other == id) {
                            Some(at) => drop(chosen.remove(at)),
                            None => chosen.push(id),
                        }
                    }
                    self.show_prefs(None);
                }
                Used::Menu(Some(menu)) => {
                    let panel = self.desk.prefs.as_ref().map(|open| &open.panel);
                    let keys = panel.is_some_and(Panel::by_keyboard);
                    let place = panel.and_then(Panel::focus_place).filter(|_| keys);
                    let anchor = place.map_or_else(|| self.at_pointer(), Anchor::Point);
                    self.open_menu(menu, anchor, keys);
                    self.desk.by_prefs = true;
                }
                Used::Take(at) => {
                    let cells = self.desk.prefs.as_ref().map(|open| &open.panel.sheet.cells);
                    let id = cells
                        .and_then(|cells| cells.get(at))
                        .map(|cell| cell.id.clone());
                    if let Some(open) = &mut self.desk.prefs {
                        open.carried = id;
                    }
                    self.carry_pin();
                }
                Used::Carry => self.carry_pin(),
                Used::Drop => self.put_pin(),
                Used::Lost => self.end_pin(),
                Used::Act(at, Act::Menu(menu), _) => {
                    let place = self.desk.prefs.as_ref();
                    let place = place.and_then(|open| open.panel.place_of(at));
                    let Some([x, y, w, h]) = place else { continue };
                    let keys = self
                        .desk
                        .prefs
                        .as_ref()
                        .is_some_and(|open| open.panel.by_keyboard());
                    self.open_menu(menu, Anchor::Point([x + w / 2.0, y + h]), keys);
                    self.desk.by_prefs = true;
                }
                Used::Act(at, Act::Pref(pref), _) => {
                    let open = self.desk.prefs.as_ref();
                    let part = open.and_then(|open| open.panel.part(at));
                    self.use_pref(pref, part);
                }
                Used::Act(_, act, held) => self.run(act, held),
                Used::Nudge(at, Act::Pref(Pref::Slide(path, range)), by) => {
                    let cell = self.desk.prefs.as_ref();
                    let cell = cell.and_then(|open| open.panel.sheet.cells.get(at));
                    if let Some(Look::Slide(part, _)) = cell.map(|cell| &cell.look) {
                        // One of its own steps each time.
                        let step = range[2] / (range[1] - range[0]);
                        let part = part + step.copysign(by);
                        self.use_pref(Pref::Slide(path, range), Some(part));
                    }
                }
                Used::Wrote(written) => {
                    let mut code = None;
                    if let Some(open) = &mut self.desk.prefs {
                        let writing = open.state.writing;
                        let whole = matches!(writing, "own.code" | "tint.code");
                        code = crate::colour::parse(written.trim())
                            .filter(|_| whole)
                            .map(|code| (code, writing == "own.code"));
                        open.state.written = written.clone();
                        match open.state.writing {
                            "pin.name" => self.name_pin(&written),
                            "carry.word" => open.state.carry.word.clone_from(&written),
                            "notch.text" => {
                                let most = super::rests::LETTERS;
                                let text: String = written.chars().take(most).collect();
                                open.keep_at = Some(Instant::now() + Duration::from_millis(500));
                                self.set_pref("notchLive.restText", text.into());
                            }
                            "copy.word" => open.state.copy_word.clone_from(&written),
                            // The key was refused, and is another one now.
                            "key" => self.desk.chat.talk.trouble = None,
                            "agenda" => super::agenda::hush(),
                            path @ ("rule.name" | "rule.from" | "rule.to") => {
                                self.write_rule(path, &written);
                            }
                            path @ ("hours.from" | "hours.to") => {
                                if let Some(at) = super::chores::time_of(&written) {
                                    let path = match path {
                                        "hours.from" => "profileRules.scheduleFrom",
                                        _ => "profileRules.scheduleTo",
                                    };
                                    self.set_pref(path, at.into());
                                    self.keep_prefs();
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some((code, own)) = code {
                        self.wear_colour(&crate::colour::hex(code), own);
                        continue;
                    }
                    self.show_prefs(None);
                }
                Used::Entered(_) => {
                    // The first of what is found, as if it was pressed.
                    let first = self.desk.prefs.as_ref().and_then(|open| {
                        let cells = open.panel.sheet.cells.iter();
                        let search = open.state.writing == "search";
                        let mut found = cells.filter_map(|cell| match &cell.act {
                            Some(Act::Pref(pref @ Pref::Found(..))) if search => Some(pref),
                            Some(Act::Pref(pref @ Pref::Do("app-add", _))) if !search => Some(pref),
                            _ => None,
                        });
                        found.next().cloned()
                    });
                    let open = self.desk.prefs.as_ref();
                    match open.map_or("", |open| open.state.writing) {
                        "city" => self.find_city(),
                        "agenda" => self.do_pref("agenda-add", String::new()),
                        "ask" => self.do_pref("ask", String::new()),
                        "rule.say" => self.do_pref("rule-say", String::new()),
                        "key" => self.do_pref("key-give", String::new()),
                        "copy.word" => self.do_pref("backup-lock", String::new()),
                        "carry.word"
                            if open.is_some_and(|open| open.state.carry.asks.is_some()) =>
                        {
                            self.do_pref("carry-read", String::new());
                        }
                        "apps" if first.is_none() => {
                            let written = open.map(|open| open.state.written.clone());
                            if let Some(site) = written.and_then(|text| apps::site(&text)) {
                                self.do_pref("site-add", site);
                            }
                        }
                        "menu.add" => {
                            let text =
                                open.map_or(String::new(), |open| open.state.written.clone());
                            let kind = open.map_or("app", |open| open.state.kind);
                            if let Some(site) = apps::site(&text) {
                                let name = prefs::parts::named(&site);
                                let about = format!("{kind}\tweb\t{name}\t{site}");
                                self.do_pref("menu-add", about);
                            }
                        }
                        "profile.new" => self.do_pref("profile-new", String::new()),
                        "profile.name" | "profile.copy" => self.name_profile(),
                        "pin.name" | "notch.text" => {
                            self.keep_prefs();
                            self.do_pref("stop-writing", String::new());
                        }
                        _ => {}
                    }
                    if let Some(pref) = first {
                        self.use_pref(pref, None);
                    }
                }
                Used::Key(key, held) => self.key_in_prefs(key, held),
                Used::Sized => self.show_prefs(None),
                Used::Close => {
                    let Some(open) = &mut self.desk.prefs else {
                        continue;
                    };
                    let inside = open.inside();
                    let busy = !open.state.written.is_empty() || open.state.writing != "search";
                    let by_keys = open.panel.escaped;
                    if busy && by_keys {
                        open.state.written.clear();
                        open.state.writing = "search";
                        self.show_prefs(None);
                    } else if inside && by_keys {
                        self.do_pref("back", String::new());
                    } else if open.state.opened.is_some() && by_keys {
                        self.pick(None);
                        self.show_prefs(None);
                    } else {
                        self.shut_prefs();
                    }
                }
                _ => {}
            }
        }
    }

    /// What the hand is on is worn by the dock of the page, not yet by the
    /// real one.
    fn try_on(&mut self) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        if open.state.page != "appearance" || open.panel.pressed() {
            return;
        }
        let cells = &open.panel.sheet.cells;
        let cell = open.panel.over.and_then(|at| cells.get(at));
        let tried = cell.and_then(|cell| match &cell.act {
            Some(Act::Pref(Pref::Wear(patch, name))) => Some((patch.clone(), name.clone())),
            // Resting on the way back shows how it was.
            Some(Act::Pref(Pref::Do("look-back", _))) => {
                let before = open.state.before.clone()?;
                Some((before, text("themes.before").to_string()))
            }
            Some(Act::Pref(Pref::Set("surfaceStyle", style))) => {
                Some((json!({ "surfaceStyle": style }), cell.name.clone()))
            }
            _ => None,
        });
        if open.state.trying != tried {
            open.state.trying = tried;
            self.show_prefs(None);
        }
    }

    /// "Sea · Glass", and a number when there is one already.
    fn name_of_look(&self, now: &Value, kept: &[Value]) -> String {
        let words = words(native_text::current());
        let picture = self.world.wallpaper.as_ref();
        let colours = picture.map_or(&[][..], |one| one.colours.as_slice());
        let all = themes::all(picture.and_then(|one| one.accent.as_deref()), colours);
        let theme = themes::worn(now, &all).map(|at| &all[at]);
        let style = now["surfaceStyle"].as_str().unwrap_or("glass");
        let name = format!(
            "{} · {}",
            themes::name(theme, words),
            words.of("finish", style, "glass")
        );
        let there = |name: &str| kept.iter().any(|one| one["name"] == name);
        let more = (2..100).map(|nth| format!("{name} {nth}"));
        let mut all = std::iter::once(name.clone()).chain(more);
        all.find(|name| !there(name)).unwrap_or(name)
    }

    /// Put on a whole look.
    fn wear(&mut self, patch: &Value) {
        if let Some(open) = &mut self.desk.prefs {
            open.state.trying = None;
        }
        for (key, value) in patch.as_object().into_iter().flatten() {
            self.set_pref(key, value.clone());
        }
        self.keep_prefs();
    }

    /// The accent, or the colour of the pin whose page is open.
    fn wear_colour(&mut self, colour: &str, own: bool) {
        if own {
            return self.wear_own(colour);
        }
        self.set_style("color", colour.into());
        if let Some(open) = &mut self.desk.prefs {
            open.keep_at.get_or_insert_with(|| Instant::now() + KEEPS);
        }
        self.show_prefs(None);
    }

    /// The colour the hand is on: the accent, or the one of the pin.
    fn colour_now(&self, own: bool) -> crate::colour::Rgb {
        let now = self.prefs_now();
        let open = self.desk.prefs.as_ref();
        let pin = open.and_then(|open| {
            let id = open.state.pin.as_deref()?;
            super::pins::find(&self.cfg.pinned, id)
        });
        let pin = pin.or(open.and_then(|open| open.state.draft.as_ref()));
        let kept = if own {
            now["accent"].as_str().map(str::to_string)
        } else {
            let kept = now["pin"]["color"].as_str().map(str::to_string);
            kept.or(pin.map(widgets::tint))
        };
        kept.and_then(|kept| crate::colour::parse(&kept))
            .unwrap_or([223, 170, 117])
    }

    /// A colour of one's own: it is remembered, to find it again.
    fn wear_own(&mut self, colour: &str) {
        self.tell_change("own", String::new());
        for (key, value) in themes::own(colour).as_object().into_iter().flatten() {
            self.set_pref(key, value.clone());
        }
        if let Some(open) = &mut self.desk.prefs {
            open.state.making = true;
            open.state.mine = colour.into();
            open.keep_at.get_or_insert_with(|| Instant::now() + KEEPS);
        }
        self.show_prefs(None);
    }

    fn key_in_prefs(&mut self, key: u16, held: super::hands::Held) {
        const ESCAPE: u16 = 0x1b;
        const F: u16 = 0x46;
        const K: u16 = 0x4b;
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        const W: u16 = 0x57;
        const LEFT: u16 = 0x25;
        const BACK: u16 = 0xa6;
        let Some(path) = open.state.listens else {
            if key == BACK || (key == LEFT && held.alt) {
                if open.inside() {
                    return self.do_pref("back", String::new());
                }
                if let Some(page) = open.past.pop() {
                    self.go_to(page);
                    if let Some(open) = &mut self.desk.prefs {
                        open.past.pop(); // going back is not going on
                    }
                    self.show_prefs(None);
                }
                return;
            }
            if key == W && held.ctrl && !held.alt {
                return self.shut_prefs();
            }
            let cells = &open.panel.sheet.cells;
            let on = open.panel.focus.and_then(|at| cells.get(at));
            let on = on.map(|cell| cell.id.clone()).filter(|id| !id.is_empty());
            const DELETE: u16 = 0x2e;
            const UP: u16 = 0x26;
            const DOWN: u16 = 0x28;
            match (on, key) {
                (Some(id), UP | DOWN) if held.alt => return self.step_pin(&id, key == DOWN),
                (Some(id), DELETE) => {
                    self.keep_prefs();
                    return self.remove(&id, None);
                }
                _ => {}
            }
            if held.ctrl && (key == F || key == K) {
                open.state.writing = "search";
                open.state.written.clear();
                self.show_prefs(None);
                if let Some(open) = &mut self.desk.prefs {
                    open.panel.write_in(true);
                }
            }
            return;
        };
        let held = [held.ctrl, held.alt, held.shift, held.win];
        let kept = prefs::accelerator(key, held);
        if kept.is_none() && key != ESCAPE {
            return;
        }
        open.state.listens = None;
        open.panel.listen(false);
        match kept {
            Some(kept) => self.set_keys(path, &kept),
            None => self.show_prefs(None),
        }
    }

    /// What it is called, as it is written.
    fn name_pin(&mut self, name: &str) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        if let Some(id) = open.state.subject().map(str::to_string) {
            open.edit(id).name = Some(name.into());
            // Once it is not being written any more, or for a moment.
            open.keep_at = Some(Instant::now() + Duration::from_millis(500));
        }
    }

    /// Where what is in the hand would go, over the list.
    fn pin_goes(&self) -> Option<(apps::Goes, [f32; 4])> {
        let open = self.desk.prefs.as_ref()?;
        let carried = open.carried.as_deref()?;
        let [x, y] = open.panel.pointer()?;
        let tiles: Vec<(String, [f32; 4])> = open
            .panel
            .sheet
            .cells
            .iter()
            .filter(|cell| !cell.id.is_empty())
            .map(|cell| (cell.id.clone(), cell.at))
            .collect();
        let y = y + open.panel.scroll;
        let ends = |at: usize| {
            tiles
                .iter()
                .map(move |(_, place)| place[at] + place[at + 2])
        };
        let begins = |at: usize| tiles.iter().map(move |(_, place)| place[at]);
        let (left, top) = (begins(0).reduce(f32::min)?, begins(1).reduce(f32::min)?);
        let (right, low) = (ends(0).reduce(f32::max)?, ends(1).reduce(f32::max)?);
        let near = y > top - 40.0 && y < low + 60.0 && x > left - 40.0 && x < right + 160.0;
        let goes = || apps::goes(&self.cfg.pinned, &tiles, carried, [x, y]);
        near.then(goes).flatten()
    }

    fn carry_pin(&mut self) {
        let goes = self.pin_goes();
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        // Near an end, the list goes on.
        if let (Some([_, y]), Some([_, h])) = (open.panel.pointer(), open.panel.inside()) {
            let by = if y < 50.0 {
                -14.0
            } else if y > h - 50.0 {
                14.0
            } else {
                0.0
            };
            if by != 0.0 {
                let to = open.panel.scroll + by;
                open.panel.scroll_to(to);
            }
        }
        open.panel.mark = goes.map(|(_, mark)| mark);
        open.panel.touch();
        let pin = open.carried.clone();
        let Some(pin) = pin.and_then(|id| self.any_pin(&id)) else {
            return;
        };
        let name = super::tiles::name_of(&pin, words(native_text::current()));
        let picture = self.pictures.get(&super::tiles::picture(&pin));
        self.show_name_at_pointer(&name, picture.as_deref());
        self.wake();
    }

    fn put_pin(&mut self) {
        let goes = self.pin_goes();
        let id = self
            .desk
            .prefs
            .as_mut()
            .and_then(|open| open.carried.take());
        self.end_pin();
        let (Some(id), Some((goes, _))) = (id, goes) else {
            return;
        };
        self.keep_prefs();
        // One of several that are chosen takes the others along.
        let chosen = self.forget_chosen();
        let all = if chosen.contains(&id) {
            chosen
        } else {
            vec![id]
        };
        let name = text("group.new");
        self.change(|pins| {
            let mut goes = goes;
            for id in &all {
                match &goes {
                    apps::Goes::With(other) if other == id => {}
                    apps::Goes::With(other) => {
                        let group = |pins: &[PinnedApp], id: &str| {
                            super::pins::find(pins, id).is_some_and(|pin| pin.kind == "group")
                        };
                        if group(pins, other) {
                            super::pins::place(pins, id, Some(other), None);
                            continue;
                        }
                        // One that was in a group comes out first.
                        super::pins::place(pins, id, None, Some(other));
                        super::pins::merge(pins, id, other, name);
                        if let Some(made) = super::pins::group_of(pins, other) {
                            goes = apps::Goes::With(made.id.clone());
                        }
                    }
                    apps::Goes::Before(group, before) => {
                        if before.as_ref().is_some_and(|before| all.contains(before)) {
                            continue;
                        }
                        super::pins::place(pins, id, group.as_deref(), before.as_deref());
                    }
                }
            }
        });
        self.show_prefs(None);
    }

    fn end_pin(&mut self) {
        if let Some(open) = &mut self.desk.prefs {
            open.carried = None;
            open.panel.mark = None;
            open.panel.touch();
        }
        self.hint.hide();
        self.wake();
    }

    /// One place up or down, inside its own row.
    fn step_pin(&mut self, id: &str, down: bool) {
        self.keep_prefs();
        self.change(|pins| {
            let holds = |pin: &PinnedApp| pin.children.iter().any(|child| child.id == id);
            let row = match pins.iter().position(holds) {
                Some(at) => &mut pins[at].children,
                None => pins,
            };
            let Some(at) = row.iter().position(|pin| pin.id == id) else {
                return;
            };
            let to = if down { at + 1 } else { at.wrapping_sub(1) };
            if to < row.len() {
                row.swap(at, to);
            }
        });
        // The keyboard goes with it.
        self.show_prefs(None);
        if let Some(open) = &mut self.desk.prefs {
            let at = open.panel.sheet.cells.iter().position(|cell| cell.id == id);
            open.panel.go(at);
        }
    }

    /// The page of one pin, or of one that is not on the dock yet.
    pub(super) fn see_pin(&mut self, id: Option<String>, draft: Option<PinnedApp>) {
        self.keep_prefs();
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let state = &mut open.state;
        (state.pin, state.draft, state.refused) = (id, draft, None);
        state.writing = "search";
        state.written.clear();
        state.facts.cities.clear();
        open.panel.scroll_to(0.0);
        open.panel.scroll = 0.0;
        self.show_prefs(None);
        spawn(async {
            know(Fact::ClipFailed(
                crate::clipboard::clipboard_storage_failed(),
            ));
        });
    }

    /// The group whose page is open, or that was asked for: what is added goes
    /// there.
    fn open_group(&self) -> Option<String> {
        let state = &self.desk.prefs.as_ref()?.state;
        let id = state.pin.as_deref().or(state.aims.as_deref())?;
        let pin = super::pins::find(&self.cfg.pinned, id)?;
        (pin.kind == "group").then(|| pin.id.clone())
    }

    fn forget_chosen(&mut self) -> Vec<String> {
        let open = self.desk.prefs.as_mut();
        open.map(|open| std::mem::take(&mut open.state.chosen))
            .unwrap_or_default()
    }

    /// Ask for a file or a folder, over the window of Settings.
    pub(super) fn browse(&self, folder: bool, then: impl FnOnce(String) + Send + 'static) {
        std::thread::spawn(move || {
            if let Some(path) = crate::host::pick(folder, "", None) {
                then(path.to_string_lossy().into_owned());
            }
        });
    }

    fn leave_pin(&mut self) {
        let open = self.desk.prefs.as_ref();
        let was = open.and_then(|open| open.state.pin.clone());
        self.see_pin(None, None);
        // Back to where it was opened from.
        if let (Some(open), Some(id)) = (&mut self.desk.prefs, was) {
            open.panel.go_of(&id);
        }
    }

    /// The one of the dock that is open under it.
    fn pick(&mut self, id: Option<String>) {
        if let Some(open) = &mut self.desk.prefs {
            (open.state.opened, open.state.aims) = (id, None);
        }
    }

    /// The dock was this before a change: it can be taken back from here.
    pub(super) fn step_kept(&mut self, before: Vec<PinnedApp>) {
        if let Some(open) = &mut self.desk.prefs {
            open.back.push(before);
            let old = open.back.len().saturating_sub(STEPS);
            open.back.drain(..old);
            open.state.steps = open.back.len();
        }
    }

    pub(super) fn add_pin(&mut self, pin: PinnedApp) {
        self.keep_prefs();
        self.change(|pins| pins.push(pin));
    }

    fn find_city(&mut self) {
        let open = self.desk.prefs.as_ref();
        let city = open.map_or(String::new(), |open| open.state.written.trim().into());
        if city.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            know(match crate::weather::search(&city) {
                Ok(all) if all.is_empty() => Fact::Told(0, "weather.noResults"),
                Ok(all) => {
                    let all = all.into_iter();
                    let all = all.filter_map(|one| serde_json::to_value(one).ok());
                    Fact::Cities(all.collect())
                }
                Err(_) => Fact::Told(3, "focus.weatherError"),
            });
        });
    }

    fn set_keys(&mut self, path: &'static str, kept: &str) {
        if path == "pin.keys" {
            let open = self.desk.prefs.as_ref();
            let Some(id) = open.and_then(|open| open.state.pin.clone()) else {
                return;
            };
            let kept = kept.to_string();
            spawn(async move {
                let why = if kept.is_empty() {
                    "ok".to_string()
                } else {
                    let asked = crate::hotkeys::hotkey_check(kept.clone(), id.clone());
                    asked.await.map_or("ok".into(), |why| why.to_string())
                };
                know(Fact::PinKeys(id, why, kept));
            });
            return self.show_prefs(None);
        }
        self.set_pref(path, kept.into());
        self.keep_prefs();
        self.give_keys();
    }

    /// Windows gives each shortcut to one program: say which ones it did not.
    fn give_keys(&mut self) {
        let now = self.prefs_now();
        let text = |key: &str, usual: &str| now[key].as_str().unwrap_or(usual).to_string();
        let (toggle, modifier) = (text("hotkey", ""), text("hotkeyModifier", "Alt"));
        let launcher = text("launcherHotkey", "Ctrl+Alt+Space");
        let places = now["positionHotkeys"] != false;
        spawn(async move {
            let _ = crate::hotkeys::apply_hotkeys(toggle, places, modifier, Some(launcher)).await;
            know(Fact::Taken(crate::hotkeys::hotkeys_refused()));
        });
    }

    /// The style of the pin whose page is open.
    fn set_style(&mut self, key: &str, value: Value) {
        // What it does by itself is not written down.
        let value = match (key, value.as_str()) {
            ("span", Some("auto")) | ("device" | "city", Some("")) => Value::Null,
            ("span", Some(many)) => json!(many.parse::<u8>().unwrap_or(1)),
            _ => value,
        };
        let mut now = self.prefs_now();
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let put = |style: &mut Value| {
            if !style.is_object() {
                *style = json!({});
            }
            if let Some(all) = style.as_object_mut() {
                if value.is_null() {
                    all.remove(key);
                } else {
                    all.insert(key.into(), value);
                }
            }
        };
        if let Some(draft) = &mut open.state.draft {
            put(draft.style.get_or_insert_with(|| json!({})));
        } else if let Some(id) = open.state.pin.clone() {
            if let Some(pin) = pin_in(&mut now, &id) {
                put(&mut pin["style"]);
                open.edit(id).style = Some(pin["style"].take());
            }
        }
    }

    pub(super) fn set_pref(&mut self, path: &str, value: Value) {
        if let Some(key) = path.strip_prefix("pin.") {
            return self.set_style(key, value);
        }
        if let Some(key) = path.strip_prefix("rule.") {
            return match key.starts_with('@') {
                true => self.set_rule_program(key, &value),
                false => self.set_rule(key, value),
            };
        }
        let mut now = self.prefs_now();
        let whole = path.split('.').next().unwrap_or(path);
        build::put(&mut now, path, value);
        if let Some(open) = &mut self.desk.prefs {
            open.waits.insert(whole.into(), now[whole].take());
        }
    }

    /// Put on the disk what waits, and tell everyone.
    pub(super) fn keep_prefs(&mut self) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        open.keep_at = None;
        if let Some(edited) = open.edited.take() {
            self.change(|pins| {
                if let Some(pin) = super::pins::find_mut(pins, &edited.id) {
                    if let Some(style) = edited.style {
                        let some = style.as_object().is_some_and(|all| !all.is_empty());
                        pin.style = some.then_some(style);
                    }
                    if let Some(name) = edited.name {
                        pin.name = name;
                    }
                }
            });
        }
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        if open.waits.is_empty() {
            return;
        }
        let all = std::mem::take(&mut open.waits);
        let mut seen = false;
        match crate::settings_file::change_settings(Value::Object(all)) {
            Ok(()) => {
                crate::bar::look_again();
                tell(Tell::Settings);
                seen = open.state.page != "dock";
            }
            Err(error) => {
                log::warn!("Settings: a change was not saved: {error}");
                open.state.told = Some((3, text("status.saveError").into()));
            }
        }
        if seen {
            self.was_changed();
        }
        self.refresh();
    }

    /// What is about to be changed, to say what it does beside the viewer.
    fn tell_change(&mut self, key: &str, name: String) {
        let before = build::at(&self.prefs_now(), key).clone();
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        if open.state.page != "appearance" {
            return;
        }
        open.state.changed = Some(super::prefs::look::Changed {
            key: key.into(),
            before,
            name,
        });
        if open.state.shows {
            // Something else is told now.
            let same = super::prefs::look::show_of(key, &Value::Null, true)
                == Some(super::shows::Show::Passes);
            if !same {
                open.state.shows = false;
                super::shows::stop();
            }
        }
    }

    /// If it is something that moves, it is seen and not only read.
    fn show_change(&mut self) {
        let now = self.prefs_now();
        let animates = self.world.animates;
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let changed = open.state.changed.as_ref();
        let show = changed.and_then(|one| super::prefs::look::show_of(&one.key, &now, animates));
        if let Some(show) = show.filter(|_| open.state.page == "appearance") {
            super::shows::begin(show);
            open.state.shows = true;
            // The frames begin with it.
            open.panel.touch();
        }
    }

    /// The viewer goes back to the dock once a way to move was seen.
    pub(super) fn end_show(&mut self) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        if open.state.shows && super::shows::now().is_none() {
            open.state.shows = false;
            self.show_prefs(Some(false));
        }
    }

    fn arm(&mut self, what: &'static str, long: Duration) -> bool {
        let Some(open) = &mut self.desk.prefs else {
            return false;
        };
        let again = open.state.armed == Some(what);
        open.state.armed = (!again).then_some(what);
        open.disarm_at = (!again).then(|| Instant::now() + long);
        again
    }

    pub(super) fn use_pref(&mut self, pref: Pref, part: Option<f32>) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        match pref {
            Pref::Go(page) => return self.go_to(page),
            Pref::Found(label, page) => {
                open.state.sought = Some(label);
                return self.go_to(page);
            }
            Pref::Wear(patch, name) => {
                open.state.making = false;
                let whole = patch.get("iconSize").is_some();
                self.tell_change(if whole { "whole" } else { "colour" }, name);
                self.wear(&patch);
            }
            // The one that was written by hand is already there.
            Pref::Set("surfaceColor", value) if value == "#" => return,
            Pref::Set("icon.style", style) => {
                let id = open.state.pin.clone().unwrap_or_default();
                let style = style.as_str().unwrap_or("badge").to_string();
                self.change(|pins| {
                    let Some(pin) = super::pins::find_mut(pins, &id) else {
                        return;
                    };
                    let icon = pin.icon.clone().unwrap_or_default();
                    let name = icon.trim_start_matches("lib:").split(':').next();
                    pin.icon = name.map(|name| format!("lib:{name}:{style}"));
                });
            }
            Pref::Set(path, value) => {
                open.state.trying = None;
                if path.starts_with("notchLive.") || path.starts_with("notices.") {
                    open.state.heard = path.into();
                }
                if path == "monitor" {
                    let screens = open.state.facts.screens.iter();
                    let mut screens = screens.filter(|one| json!(one.index) == value);
                    let name = screens.next().map_or("", |one| one.name.as_str());
                    let name = name.to_string();
                    self.set_pref("monitorName", name.into());
                }
                self.tell_change(path, String::new());
                self.set_pref(path, value);
                self.show_change();
                self.keep_prefs();
                self.close_menu();
                match path {
                    "mediaTools.pulse" if crate::pulse::AVAILABLE && self.cfg.media_tools.pulse => {
                        return self.go_to("pulso");
                    }
                    "positionHotkeys" => self.give_keys(),
                    "notchMode" | "monitor" => self.show_notch_place(),
                    _ => {}
                }
            }
            Pref::Slide(path @ ("own.hue" | "own.light" | "tint.hue" | "tint.light"), _) => {
                let Some(part) = part else { return };
                let own = path.starts_with("own");
                let now = self.colour_now(own);
                let Some(open) = &mut self.desk.prefs else {
                    return;
                };
                let lch = crate::colour::seen(now);
                let colour = if path.ends_with("hue") {
                    open.state.hue = part * 359.9;
                    themes::colour_at(open.state.hue, themes::light_of(now))
                } else {
                    // A grey has none of its own: the last one stays.
                    let hue = if lch.vivid > 0.03 {
                        lch.hue
                    } else {
                        open.state.hue
                    };
                    themes::colour_at(hue, part)
                };
                return self.wear_colour(&crate::colour::hex(colour), own);
            }
            Pref::Slide(path, [from, to, step]) => {
                let Some(part) = part else { return };
                let value = from + (to - from) * part.clamp(0.0, 1.0);
                let value = ((value / step).round() * step).clamp(from, to);
                let value = if step.fract() == 0.0 {
                    json!(value as i64)
                } else {
                    json!(value)
                };
                if build::at(&self.prefs_now(), path) == &value {
                    return;
                }
                self.tell_change(path, String::new());
                self.set_pref(path, value);
                self.show_change();
                if let Some(open) = &mut self.desk.prefs {
                    open.keep_at.get_or_insert_with(|| Instant::now() + KEEPS);
                }
            }
            Pref::Fold(id) => {
                let opens = !open.state.open.remove(id);
                if opens {
                    open.state.open.insert(id);
                }
                if id == super::prefs::ask::MORE {
                    // One is written in and the other is read from its top.
                    open.state.writing = if opens { "search" } else { "ask" };
                    open.state.written.clear();
                    open.panel.scroll_to(0.0);
                    self.show_prefs(Some(true));
                    return self.see_talk();
                }
            }
            Pref::Write(field) => {
                open.state.writing = field;
                open.state.written.clear();
                if field == "carry.word" {
                    open.state.written.clone_from(&open.state.carry.word);
                }
                if field == "copy.word" {
                    open.state.written.clone_from(&open.state.copy_word);
                }
                if field == "notch.text" {
                    let kept = self.cfg.notch_live.get("restText");
                    let kept = kept.and_then(serde_json::Value::as_str).unwrap_or("");
                    open.state.written = kept.into();
                    open.state.heard = "notchLive.rest".into();
                }
                if field == "rule.name" {
                    let id = open.state.rule.as_deref().unwrap_or("");
                    let name = self.cfg.rules.get(id).and_then(|one| one["name"].as_str());
                    open.state.written = name.unwrap_or("").into();
                }
                if field == "pin.name" {
                    let pin = open.state.subject();
                    let pin = pin.and_then(|id| super::pins::find(&self.cfg.pinned, id));
                    open.state.written = pin.map_or(String::new(), |pin| pin.name.clone());
                }
                self.show_prefs(None);
                if let Some(open) = &mut self.desk.prefs {
                    open.panel.write_in(true);
                }
                return;
            }
            Pref::Keys(path) => {
                let on = open.state.listens != Some(path);
                open.state.listens = on.then_some(path);
                open.panel.listen(on);
            }
            Pref::NoKeys(path) => self.set_keys(path, ""),
            Pref::Do(what, about) => return self.do_pref(what, about),
        }
        self.show_prefs(None);
    }

    /// So its new place is seen.
    fn show_notch_place(&self) {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(250)); // once it is kept
            super::call(super::Call::NotchPreview);
        });
    }

    fn do_pref(&mut self, what: &'static str, about: String) {
        match what {
            "quit" => {
                // It ends all of Booki, and not only this window.
                if !self.arm("quit", ARMED) {
                    return self.show_prefs(None);
                }
                self.shut_prefs();
                log::info!("Booki was closed from its Settings");
                crate::host::exit();
                return;
            }
            "place" => {
                let (edge, slot) = about.split_once(' ').unwrap_or(("bottom", "center"));
                self.set_pref("edge", edge.into());
                self.set_pref("notchPosition", slot.into());
                self.keep_prefs();
                self.show_notch_place();
            }
            "modifier" => {
                let now = self.prefs_now();
                let now = now["hotkeyModifier"].as_str().unwrap_or("Alt");
                let has = |key: &str| now.split('+').any(|one| one == key);
                let all = ["Ctrl", "Alt", "Shift", "Super"].into_iter();
                let all: Vec<&str> = all.filter(|key| has(key) != (*key == about)).collect();
                let next = if all.is_empty() {
                    "Alt".into()
                } else {
                    all.join("+")
                };
                self.set_keys("hotkeyModifier", &next);
            }
            "autostart" => {
                let open = self.desk.prefs.as_ref();
                let on = open.and_then(|open| open.state.facts.autostart);
                let on = !on.unwrap_or(self.cfg.autostart);
                if let Some(open) = &mut self.desk.prefs {
                    open.state.facts.autostart = Some(on);
                }
                std::thread::spawn(move || {
                    if let Err(error) = crate::settings_file::apply_autostart(on) {
                        log::warn!("Settings: starting with Windows: {error}");
                    }
                    // What Windows has, not what was hoped.
                    know(Fact::Autostart(crate::settings_file::get_autostart()));
                });
                self.set_pref("autostart", on.into());
                self.keep_prefs();
            }
            "open-data" => drop(spawn(crate::settings_file::open_data_dir())),
            "diagnostics" => {
                std::thread::spawn(move || {
                    let kinds = Some(("JSON", &["json"][..]));
                    let Some(place) = crate::host::save("booki-diagnostics.json", kinds) else {
                        return;
                    };
                    spawn(async move {
                        let place = place.to_string_lossy().into_owned();
                        let done = crate::settings_file::export_diagnostics(place).await;
                        know(match done {
                            Ok(()) => Fact::Told(1, "overhaul.exported"),
                            Err(_) => Fact::Told(3, "overhaul.failed"),
                        });
                    });
                });
            }
            "reset" => {
                if self.arm("reset", ARMED) {
                    if let Some(open) = &mut self.desk.prefs {
                        open.state.undoes = true;
                    }
                    std::thread::spawn(move || {
                        let done = crate::settings_file::reset_config();
                        tell(Tell::Settings);
                        know(match done {
                            Ok(_) => Fact::Look,
                            Err(_) => Fact::Told(3, "status.saveError"),
                        });
                    });
                }
            }
            "reset-undo" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.undoes = false;
                }
                std::thread::spawn(move || {
                    let done = crate::settings_file::undo_reset();
                    tell(Tell::Settings);
                    know(match done {
                        Ok(()) => Fact::Look,
                        Err(_) => Fact::Told(3, "status.saveError"),
                    });
                });
            }
            "copy-coin" => {
                if let Some((name, address)) = prefs::coin(&about) {
                    win::set_clipboard_text(address);
                    if let Some(open) = &mut self.desk.prefs {
                        open.state.armed = Some(name);
                        open.disarm_at = Some(Instant::now() + Duration::from_millis(1600));
                    }
                }
            }
            "whats-new" => {
                self.go_to("about");
                if let Some(open) = &mut self.desk.prefs {
                    open.state.news = true;
                }
            }
            "stop-writing" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.writing = "search";
                    open.state.written.clear();
                }
            }
            "add-apps" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.open.insert("shelf");
                }
                self.go_to("apps");
                return self.use_pref(Pref::Write("apps"), None);
            }
            "start-step" => {
                let step: usize = about.parse().unwrap_or(0);
                if step > 2 {
                    if let Some(open) = &mut self.desk.prefs {
                        open.state.setup_seen = true;
                        open.state.step = 0;
                    }
                    // Who chose the AI has only its key left to give.
                    let ai = self.cfg.assistant_ai == Some(true);
                    let has = self.desk.chat.talk.ready == Some(true);
                    let page = if ai && !has { "mind" } else { "home" };
                    return self.go_to(page);
                }
                if let Some(open) = &mut self.desk.prefs {
                    open.state.step = step;
                }
                return self.go_to("start");
            }
            "start-app" => {
                let open = self.desk.prefs.as_ref();
                let shelf = open.and_then(|open| open.state.facts.shelf.clone());
                let shelf = shelf.unwrap_or_default();
                let found = shelf.apps.iter().find(|one| one.path == about);
                if let Some(name) = found.map(|one| one.name.clone()) {
                    self.change(|pins| prefs::start::turn(pins, &name, &about, &shelf));
                }
            }
            "menu-of" => {
                let mut kinds = super::menus::KINDS.into_iter();
                let kind = kinds.find(|(one, _)| *one == about);
                if let (Some(open), Some((kind, _))) = (&mut self.desk.prefs, kind) {
                    open.state.kind = kind;
                }
            }
            "menu-put" | "menu-step" | "menu-start" | "menu-gone" => {
                use super::menus::{begin, put, remove, step, Start, Where};
                let mut menus = self.prefs_now()["menus"].take();
                let mut parts = about.split(' ');
                let mut part = || parts.next().unwrap_or("");
                let (kind, key, how) = (part(), part(), part());
                match (what, how) {
                    ("menu-put", "front") => put(&mut menus, kind, key, Where::Front),
                    ("menu-put", "more") => put(&mut menus, kind, key, Where::More),
                    ("menu-put", _) => put(&mut menus, kind, key, Where::Off),
                    ("menu-step", how) => step(&mut menus, kind, key, how == "up"),
                    ("menu-gone", _) => remove(&mut menus, kind, key),
                    _ => {
                        let start = match key {
                            "short" => Start::Short,
                            "whole" => Start::Whole,
                            _ => Start::Usual,
                        };
                        begin(&mut menus, kind, start);
                    }
                }
                self.set_pref("menus", menus);
                self.keep_prefs();
            }
            "menu-add" => {
                let mut parts = about.splitn(4, '\t');
                let mut part = || parts.next().unwrap_or("");
                let (kind, what, name, path) = (part(), part(), part(), part());
                let mut menus = self.prefs_now()["menus"].take();
                let id = format!("{:x}", crate::clock::now_ms());
                if super::menus::add(&mut menus, kind, (&id, what), [name, path]) {
                    self.set_pref("menus", menus);
                    self.keep_prefs();
                }
                self.do_pref("stop-writing", String::new());
            }
            "menu-folder" | "menu-file" => {
                let folder = what == "menu-folder";
                self.browse(folder, move |path| {
                    let name = super::pins::name_of_file(&path);
                    let what = if folder { "folder" } else { "file" };
                    let mut menus = crate::config::snapshot().menus.clone();
                    let id = format!("{:x}", crate::clock::now_ms());
                    if super::menus::add(&mut menus, &about, (&id, what), [&name, &path]) {
                        know(Fact::Chosen("menus", menus));
                    }
                });
                self.do_pref("stop-writing", String::new());
            }
            "at-what" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.at_what = about.parse().unwrap_or(0);
                }
            }
            "setup-seen" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.setup_seen = true;
                }
            }
            "idea" | "idea-never" => self.use_idea(&about, what == "idea"),
            "ideas-ask" => {
                let facts = self.desk.prefs.as_mut().map(|open| &mut open.state.facts);
                if let Some(facts) = facts.filter(|facts| !facts.thinking) {
                    if let Some(told) = facts.summary.clone() {
                        (facts.thinking, facts.thought) = (true, None);
                        spawn(async move {
                            use crate::assistant::help::{help, Part};
                            let about = told.asks(native_text::current());
                            let answer = help(Part::Ideas, crate::rhythms::RULES, about).await;
                            know(Fact::Thought(told, answer));
                        });
                    }
                }
            }
            "recovered" => {
                let _ = crate::settings_file::acknowledge_config_recovery();
                ask_recovery();
            }
            "fresh" => {
                if self.arm("fresh", ARMED) {
                    std::thread::spawn(move || {
                        if crate::settings_file::start_fresh_config().is_err() {
                            know(Fact::Told(3, "overhaul.failed"));
                        }
                        tell(Tell::Settings);
                        ask_recovery();
                    });
                }
            }
            "profile-use" | "profile-new" | "profile-gone" | "profile-back" | "profile-name"
            | "profile-copy" | "review-yes" | "review-no" | "rule-day" | "backup-folder"
            | "backup-off" | "backup-lock" | "backup-read" | "carry-part" | "carry-out"
            | "carry-in" | "carry-read" | "carry-yes" => {
                return self.do_profile(what, about);
            }
            "tool-get" | "tool-gone" | "tool-pin" | "tool-see" | "tool-site" | "tool-page"
            | "terms-yes" | "terms-no" => return self.do_tool(what, about),
            what if prefs::rules::DOES.contains(&what) => return self.do_rule(what, about),
            what if prefs::ask::DOES.contains(&what) => {
                return self.do_talk(what, &about);
            }
            "site-add" | "site-icon" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.written.clear();
                }
                let group = self.open_group();
                if what == "site-add" {
                    return self.add_site(&about, None, group);
                }
                spawn(async move {
                    // Its icon is a nicety: without one it is added all the same.
                    let icon = crate::favicon::fetch_favicon(about.clone()).await;
                    know(Fact::Site(about, icon, group));
                });
            }
            "app-add" | "app-gone" => {
                let (list, id) = about.split_once(' ').unwrap_or_default();
                let mut now = self.prefs_now();
                if list == "appNotices" {
                    let mut all = now[list]["apps"].take();
                    let mut all = all.as_array_mut().map(std::mem::take).unwrap_or_default();
                    all.retain(|one| one["id"] != id);
                    let senders = self
                        .desk
                        .prefs
                        .as_ref()
                        .map(|open| &open.state.facts.senders);
                    let mut senders = senders.into_iter().flatten();
                    if let Some(one) = senders.find(|one| one.id == id && what == "app-add") {
                        all.push(json!({ "id": one.id, "name": one.name }));
                    }
                    self.set_pref("appNotices.apps", all.into());
                    self.keep_prefs();
                }
                if matches!(list, "hideForApps" | "alwaysGames" | "neverGames") {
                    let mut all: Vec<Value> =
                        now[list].take().as_array().cloned().unwrap_or_default();
                    all.retain(|one| one != id);
                    if what == "app-add" {
                        all.push(id.into());
                    }
                    if list != "hideForApps" && what == "app-add" {
                        let other = if list == "alwaysGames" {
                            "neverGames"
                        } else {
                            "alwaysGames"
                        };
                        if let Some(entries) = now[other].as_array_mut() {
                            entries.retain(|v| v != id);
                            self.set_pref(other, json!(entries));
                        }
                    }
                    self.set_pref(list, all.into());
                    self.keep_prefs();
                }
                if let Some(open) = &mut self.desk.prefs {
                    open.state.written.clear();
                }
            }
            "surprise" => {
                let seed = crate::clock::now_ms() as u32;
                let part = |by: u32| (seed.wrapping_mul(by) >> 16) as f32 / 65_535.0;
                let colour = themes::surprise(part(2_654_435_761), part(40_503_777));
                self.wear(&themes::own(&colour));
                if let Some(open) = &mut self.desk.prefs {
                    open.state.making = true;
                    open.state.mine = colour;
                }
            }
            "look-back" => {
                let open = self.desk.prefs.as_mut();
                if let Some(before) = open.and_then(|open| {
                    open.state.making = false;
                    open.state.before.clone()
                }) {
                    self.wear(&before);
                }
            }
            "look-keep" => {
                let now = self.prefs_now();
                let mut all = now["looks"].as_array().cloned().unwrap_or_default();
                let name = self.name_of_look(&now, &all);
                all.push(json!({ "name": name, "look": look::look_of(&now) }));
                all.truncate(look::MOST);
                self.set_pref("looks", all.into());
                self.keep_prefs();
            }
            "look-gone" => {
                let mut all = self.prefs_now()["looks"].take();
                let at = about.parse().unwrap_or(usize::MAX);
                if let Some(all) = all.as_array_mut().filter(|all| at < all.len()) {
                    all.remove(at);
                }
                self.set_pref("looks", all);
                self.keep_prefs();
            }
            "own" => {
                let now = self
                    .skin
                    .as_ref()
                    .map(|skin| crate::colour::hex(skin.accent));
                let mine = self.desk.prefs.as_ref().map(|open| open.state.mine.clone());
                let mine = mine.filter(|mine| !mine.is_empty()).or(now);
                let mine = mine.unwrap_or_else(|| "#dfaa75".into());
                self.wear(&themes::own(&mine));
                return self.wear_own(&mine);
            }
            "dropper" | "dropper-tint" => super::dropper::pick(move |colour| {
                know(Fact::Colour(crate::colour::hex(colour), what == "dropper"));
            }),
            "back" => {
                if let Some(open) = &mut self.desk.prefs {
                    open.state.news = false;
                    open.state.review = None;
                    open.state.carry = Default::default();
                }
                return self.leave_pin();
            }
            "pin-open" => {
                let kind = self.any_pin(&about).map(|pin| pin.kind);
                if kind.as_deref() == Some("widget") {
                    self.go_to("widgets");
                }
                if kind.is_some_and(|kind| kind != "separator") {
                    return self.see_pin(Some(about), None);
                }
            }
            "pin-fold" => {
                if let Some(open) = &mut self.desk.prefs {
                    let shut = open.state.opened.as_ref() == Some(&about);
                    open.state.opened = (!shut).then_some(about);
                    open.state.aims = None;
                    if open.state.writing == "pin.name" {
                        open.state.writing = "search";
                        open.state.written.clear();
                    }
                }
            }
            // One choice for what is told in two places.
            "tell" => {
                let mut parts = about.split(' ');
                let on = parts.next() == Some("true");
                if let Some(open) = &mut self.desk.prefs {
                    let first = parts.clone().next().unwrap_or("");
                    open.state.heard = first.into();
                }
                for path in parts {
                    self.set_pref(path, on.into());
                }
                self.keep_prefs();
            }
            "aim" => {
                // What is added next goes in that group, until it is said again.
                if let Some(open) = &mut self.desk.prefs {
                    let shut = open.state.aims.as_ref() == Some(&about);
                    open.state.aims = (!shut).then_some(about);
                }
                return self.show_prefs(None);
            }
            "list" => {
                if let Some(open) = &mut self.desk.prefs {
                    let lists = ["", "all", "widgets"];
                    let list = lists.into_iter().find(|list| *list == about);
                    open.state.list = list.unwrap_or("");
                }
            }
            "strip-undo" => {
                self.keep_prefs();
                let back = self.desk.prefs.as_mut();
                if let Some(before) = back.and_then(|open| open.back.pop()) {
                    self.change(|pins| *pins = before);
                    // It is a step back, and not one more.
                    if let Some(open) = &mut self.desk.prefs {
                        open.back.pop();
                        open.state.steps = open.back.len();
                    }
                }
            }
            "sort" => {
                self.close_menu();
                self.keep_prefs();
                let shelf = self.desk.prefs.as_ref();
                let shelf = shelf.and_then(|open| open.state.facts.shelf.clone());
                let words = words(native_text::current());
                let place = |path: &str| {
                    let shelf = shelf.as_ref()?;
                    let key = shelf.keys.get(path)?;
                    shelf.apps.iter().find(|one| one.key == *key)?.used
                };
                let rank = |pin: &PinnedApp| {
                    let all = std::iter::once(pin).chain(&pin.children);
                    all.filter_map(|pin| place(&pin.path))
                        .min()
                        .unwrap_or(usize::MAX)
                };
                let before = self.cfg.pinned.clone();
                let name = |pin: &PinnedApp| super::tiles::name_of(pin, words);
                let done = self.change(|pins| {
                    *pins = apps::sorted(std::mem::take(pins), &about, name, rank);
                });
                if done {
                    let said = words.get("library.sort").to_string();
                    self.offer_back("sort", said, before);
                }
            }
            "also" => {
                self.close_menu();
                let words = words(native_text::current());
                let mut pin = PinnedApp {
                    id: super::pins::new_id(),
                    kind: about.clone(),
                    ..Default::default()
                };
                match about.as_str() {
                    "group" => pin.name = words.get("group.new").into(),
                    "trash" => pin.name = words.get("trash.name").into(),
                    "action" => {
                        pin.name = "Booki".into();
                        pin.action = Some("settings".into());
                    }
                    "dictate" => {
                        pin.kind = "action".into();
                        pin.action = Some("dictate".into());
                    }
                    _ => {}
                }
                let id = pin.id.clone();
                self.add_pin(pin);
                self.pick(Some(id));
                if about == "group" {
                    return self.use_pref(Pref::Write("pin.name"), None);
                }
            }
            "chosen-none" => drop(self.forget_chosen()),
            "chosen-gone" => {
                let all = self.forget_chosen();
                self.keep_prefs();
                let before = self.cfg.pinned.clone();
                let many = all.len().to_string();
                self.change(|pins| {
                    for id in &all {
                        super::pins::remove(pins, id);
                    }
                });
                let words = words(native_text::current());
                let said = words.with("library.selected", "n", &many);
                self.offer_back("trash", said, before);
            }
            "chosen-group" => {
                let all = self.forget_chosen();
                self.keep_prefs();
                self.change(|pins| together(pins, &all, ""));
                let group = self.cfg.pinned.iter();
                let mut group = group.filter(|pin| {
                    let inside = |child: &PinnedApp| all.contains(&child.id);
                    pin.kind == "group" && pin.children.iter().any(inside)
                });
                let id = group.next().map(|pin| pin.id.clone());
                self.pick(id);
            }
            "app-pin" => {
                let one: (String, String, String) =
                    serde_json::from_str(&about).unwrap_or_default();
                self.keep_prefs();
                let into = Some(one.2).filter(|id| !id.is_empty());
                let into = into.or_else(|| self.open_group());
                self.change(|pins| {
                    super::pins::add(pins, into.as_deref(), &one.0, &one.1, "app");
                });
            }
            "offer-never" => {
                let mut all = self.prefs_now()["ignoredAppSuggestions"].take();
                let all = all.as_array_mut().map(std::mem::take);
                let mut all = all.unwrap_or_default();
                all.push(about.into());
                let old = all.len().saturating_sub(256);
                all.drain(..old);
                self.set_pref("ignoredAppSuggestions", all.into());
                self.keep_prefs();
            }
            "folder-pin" => {
                let (name, path): (String, String) =
                    serde_json::from_str(&about).unwrap_or_default();
                self.keep_prefs();
                let into = self.open_group();
                self.change(|pins| {
                    super::pins::add(pins, into.as_deref(), &name, &path, "folder");
                });
            }
            "browse" | "browse-folder" => {
                self.close_menu();
                let folder = what == "browse-folder";
                let into = self.open_group();
                self.browse(folder, move |path| {
                    let name = super::pins::name_of_file(&path);
                    let kind = if folder { "folder" } else { "app" };
                    super::desk::keep(|pins| {
                        super::pins::add(pins, into.as_deref(), &name, &path, kind);
                    });
                });
            }
            "relocate" => {
                let folder = self.any_pin(&about).is_some_and(|pin| pin.kind == "folder");
                self.browse(folder, move |path| {
                    super::desk::keep(|pins| {
                        if let Some(pin) = super::pins::find_mut(pins, &about) {
                            pin.path = path;
                            pin.icon = None;
                        }
                    });
                });
            }
            "shelf-again" => ask_shelf(true),
            "look-again" => self.show_change(),
            "icon" => {
                let (id, icon) = about.split_once(' ').unwrap_or_default();
                self.change(|pins| {
                    if let Some(pin) = super::pins::find_mut(pins, id) {
                        pin.icon = Some(icon.into());
                    }
                });
            }
            "widget-open" => return self.see_pin(Some(about), None),
            "widget-look" => {
                // One on the dock opens as it is; another, to try it first.
                let all = self.cfg.pinned.iter();
                let mut all = all.flat_map(|pin| std::iter::once(pin).chain(&pin.children));
                let here =
                    all.find(|pin| pin.kind == "widget" && super::cards::widget_of(pin) == about);
                return match here.map(|pin| pin.id.clone()) {
                    Some(id) => self.see_pin(Some(id), None),
                    None => self.see_pin(None, Some(new_widget(&about))),
                };
            }
            "widget-add" => {
                let pin = new_widget(&about);
                let (id, into) = (pin.id.clone(), self.open_group());
                self.keep_prefs();
                self.change(|pins| {
                    pins.push(pin);
                    if into.is_some() {
                        super::pins::place(pins, &id, into.as_deref(), None);
                    }
                });
            }
            "widget-keep" => {
                let draft = self.desk.prefs.as_mut();
                let draft = draft.and_then(|open| open.state.draft.take());
                if let Some(pin) = draft {
                    let id = pin.id.clone();
                    self.add_pin(pin);
                    return self.see_pin(Some(id), None);
                }
            }
            "widget-form" => {
                let state = self.desk.prefs.as_ref().map(|open| &open.state);
                let pin = state.and_then(|state| {
                    let kept = state.pin.as_deref().and_then(|id| self.any_pin(id));
                    state.draft.clone().or(kept)
                });
                let widget = pin.as_ref().map_or("", super::cards::widget_of);
                let mut all = super::forms::forms(widget).iter();
                if let Some(form) = all.find(|form| form.key == about) {
                    let span = match form.span {
                        0 => Value::Null,
                        span => span.into(),
                    };
                    self.set_style("form", form.key.into());
                    self.set_style("span", span);
                    self.keep_prefs();
                }
            }
            "widget-remove" => {
                self.keep_prefs();
                self.leave_pin();
                self.remove(&about, None);
            }
            "metric" => {
                let now = self.prefs_now();
                let has = |id: &str| match now["pin"]["metrics"].as_array() {
                    Some(all) => all.iter().any(|one| one == id),
                    None => matches!(id, "cpu" | "ram"),
                };
                let all = ["cpu", "ram", "disk", "net"].into_iter();
                let all: Vec<&str> = all.filter(|id| has(id) != (*id == about)).collect();
                // One always stays.
                if !all.is_empty() {
                    self.set_style("metrics", json!(all));
                    self.keep_prefs();
                }
            }
            "agenda-add" => {
                let open = self.desk.prefs.as_mut();
                let link = open.map(|open| {
                    open.state.writing = "search";
                    std::mem::take(&mut open.state.written)
                });
                let link = link.map(crate::util::Secret::new);
                let link = link.filter(|link| !link.trim().is_empty());
                let Some(link) = link.filter(|_| super::agenda::begins()) else {
                    return self.show_prefs(None);
                };
                std::thread::spawn(move || {
                    tell(Tell::Agenda(super::agenda::add(&link), true));
                    know(Fact::Look);
                });
            }
            "agenda-gone" => {
                let nth = about.parse().unwrap_or(usize::MAX);
                // It writes a file: not on the thread that draws.
                std::thread::spawn(move || {
                    tell(Tell::Agenda(super::agenda::remove(nth), true));
                    know(Fact::Look);
                });
            }
            "city" => {
                let open = self.desk.prefs.as_mut();
                let at: usize = about.parse().unwrap_or(0);
                let city = open.and_then(|open| {
                    open.state.facts.cities.clear();
                    open.state.writing = "search";
                    open.state.written.clear();
                    let all = std::mem::take(&mut open.cities);
                    all.into_iter().nth(at)
                });
                if let Some(mut city) = city {
                    self.set_style("city", city["name"].take());
                    self.set_style("latitude", city["latitude"].take());
                    self.set_style("longitude", city["longitude"].take());
                    self.keep_prefs();
                }
            }
            "restore-updates" => {
                self.set_pref("ignoredUpdates", json!([]));
                self.keep_prefs();
            }
            "media-folder" => {
                std::thread::spawn(|| {
                    if let Some(path) = crate::host::pick(true, "Pulso", None) {
                        know(Fact::Chosen(
                            "mediaTools.folder",
                            path.to_string_lossy().into_owned().into(),
                        ));
                    }
                });
            }
            "media-pin" => {
                if about == "pulso" {
                    self.add_pin(new_widget(&about));
                }
                return;
            }
            "pulse-camera" if crate::pulse::AVAILABLE && about == "usb" => {
                std::thread::spawn(|| know(Fact::CameraModels(crate::pulse::camera_models())));
            }
            "pulse-test" if crate::pulse::AVAILABLE => {
                use crate::pulse::*;
                if about == "show" {
                    show_panel();
                    return;
                }
                if about == "stop" {
                    STOP.store(true, Ordering::Release);
                    return;
                }
                let mut opts: crate::config::MediaTools =
                    serde_json::from_value(self.prefs_now()["mediaTools"].clone())
                        .unwrap_or_default();
                if !opts.pulse || RUNNING.load(Ordering::Acquire) {
                    return;
                }
                if about == "voice-light" {
                    self.set_pref("mediaTools.pulseDenoise", "light".into());
                    self.keep_prefs();
                    return self.show_prefs(None);
                }
                if matches!(
                    about.as_str(),
                    "voice-download" | "voice-import" | "voice-remove"
                ) {
                    use crate::media_update::voice_pack;
                    if about == "voice-remove"
                        && (matches!(opts.pulse_denoise.as_str(), "balanced" | "strong")
                            || !self.arm("voice-remove", Duration::from_secs(15)))
                    {
                        return self.show_prefs(None);
                    }
                    if RUNNING.swap(true, Ordering::AcqRel) {
                        return;
                    }
                    voice_pack::BUSY.store(true, Ordering::Release);
                    voice_pack::FAILED.store(false, Ordering::Release);
                    std::thread::spawn(move || {
                        voice_pack::change(&about);
                        RUNNING.store(false, Ordering::Release);
                        tell(Tell::Studio);
                    });
                    return tell(Tell::Studio);
                }
                if about == "preview" {
                    if preview(opts, || tell(Tell::Studio)) {
                        tell(Tell::Studio);
                    }
                    return;
                }
                if about == "refresh" {
                    std::thread::spawn(|| know(Fact::Endpoints(sources())));
                    return;
                }
                let Some(i) = index(&about) else {
                    return;
                };
                if matches!(about.as_str(), "meter" | "start") {
                    let Some(open) = self.desk.prefs.as_ref() else {
                        return;
                    };
                    let Some((id, _)) =
                        resolve_input(&open.state.facts.endpoints, &opts.pulse_input)
                    else {
                        std::thread::spawn(|| know(Fact::Endpoints(sources())));
                        return;
                    };
                    // Persist the preference, pass only the selected endpoint to the worker.
                    opts.pulse_input = id.to_owned();
                }
                let confirm = match about.as_str() {
                    "install-voice" => Some("install-voice"),
                    "install-cable" => Some("install-cable"),
                    "start" => Some("start-voice"),
                    _ => None,
                };
                if let Some(action) = confirm {
                    if !self.arm(action, Duration::from_secs(15)) {
                        return self.show_prefs(None);
                    }
                }
                if RUNNING.swap(true, Ordering::AcqRel) {
                    return;
                }
                STOP.store(false, Ordering::Release);
                VOICE.store(about == "start", Ordering::Release);
                TESTING.store(about == "meter", Ordering::Release);
                std::thread::spawn(move || {
                    if about == "meter" {
                        *PEAK_INPUT.lock().unwrap_or_else(|e| e.into_inner()) =
                            opts.pulse_input.clone();
                    }
                    let result = configured(&about, &opts, || tell(Tell::Studio));
                    let route = (about == "install-cable"
                        || (about == "mic" && matches!(result, Outcome::Passed(_))))
                    .then(|| run("audio"));
                    let mut results = RESULTS.lock().unwrap_or_else(|e| e.into_inner());
                    results[i] = Some(result);
                    if let Some(route) = route {
                        results[3] = Some(route);
                    }
                    if about == "install-voice" {
                        results[7] = None;
                    }
                    if about == "audio" {
                        results[5] = None;
                    }
                    drop(results);
                    VOICE.store(false, Ordering::Release);
                    TESTING.store(false, Ordering::Release);
                    RUNNING.store(false, Ordering::Release);
                    tell(Tell::Studio);
                });
                tell(Tell::Studio);
            }
            "media-command" if !crate::pulse::AVAILABLE => {
                if about == "ADVISE" && !self.arm("opencode-pauses", ARMED) {
                    return self.show_prefs(None);
                }
                if about == "START" && !self.arm("media-command", ARMED) {
                    return self.show_prefs(None);
                }
                let opts = serde_json::from_value(self.prefs_now()["mediaTools"].clone())
                    .unwrap_or_default();
                if let Some(skin) = self.skin.as_ref() {
                    super::studio::appearance(skin, self.world.animations);
                }
                super::studio::dispatch(&about, opts);
            }
            "lamps" => drop(spawn(crate::plugin_tools::rgb_open())),
            "clear-clips" => {
                if self.arm("clear-clips", ARMED) {
                    spawn(async move {
                        crate::clipboard::clipboard_clear().await;
                    });
                }
            }
            "collector-folder" => {
                std::thread::spawn(|| {
                    if let Some(folder) = crate::host::pick(true, "", None) {
                        let folder = folder.to_string_lossy().into_owned();
                        know(Fact::Chosen("collectorDirectory", folder.into()));
                    }
                });
            }
            "app-notices" => {
                let path = match about.as_str() {
                    "enabled" => "appNotices.enabled",
                    "codes" => "appNotices.codes",
                    _ => "appNotices.badges",
                };
                let on = build::at(&self.prefs_now(), path) != true;
                self.set_pref(path, on.into());
                self.keep_prefs();
                if on {
                    self.ask_senders(true);
                }
            }
            "put-back" => {
                let id: i64 = about.parse().unwrap_or(0);
                spawn(async move {
                    let all = crate::activity::activity_list().await;
                    let Some(one) = all.into_iter().find(|one| one.id == id) else {
                        return;
                    };
                    if !one.before.is_null() {
                        let back = move || crate::history::go_back(id);
                        let done = crate::util::blocking(back).await;
                        if let Ok(Err(error)) | Err(error) = done {
                            log::warn!("Settings: it could not go back: {error}");
                            return know(Fact::Told(3, "overhaul.failed"));
                        }
                        let _ = crate::activity::activity_undone(id).await;
                        tell(Tell::Settings);
                        return ask_deeds();
                    }
                    super::desk::keep(|pins| super::pins::return_all(pins, &one.pins));
                    let _ = crate::activity::activity_undone(id).await;
                    ask_deeds();
                });
            }
            "forget-deeds" => {
                spawn(async move {
                    let _ = crate::activity::activity_clear().await;
                    ask_deeds();
                });
            }
            "restore-ideas" => {
                self.set_pref("ignoredAppSuggestions", json!([]));
                self.keep_prefs();
                spawn(async {
                    let done = crate::foresight::suggestions_restore().await;
                    know(match done {
                        Ok(()) => Fact::Told(1, "learn.restored"),
                        Err(_) => Fact::Told(3, "overhaul.failed"),
                    });
                    ask_learned();
                });
            }
            "forget" => {
                if self.arm("forget", ARMED) {
                    std::thread::spawn(|| {
                        crate::brain::forget();
                        crate::habits::forget();
                        crate::sorts::forget();
                        crate::foresight::front(None);
                        crate::assistant::memory::forget_places();
                        know(Fact::Told(1, "premium.historyCleared"));
                        ask_learned();
                    });
                }
            }
            other => log::debug!("Settings: nothing is called {other}"),
        }
        self.show_prefs(None);
    }

    fn use_idea(&mut self, about: &str, does: bool) {
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        let at: usize = about.parse().unwrap_or(usize::MAX);
        if at >= open.state.facts.ideas.len() {
            return;
        }
        let idea = open.state.facts.ideas.remove(at);
        if !does {
            let mut ignored = self.prefs_now()["ignoredAppSuggestions"].take();
            let mut ignored = ignored
                .as_array_mut()
                .map(std::mem::take)
                .unwrap_or_default();
            ignored.extend(home::never(&idea).into_iter().map(Value::from));
            let old = ignored.len().saturating_sub(256);
            ignored.drain(..old);
            self.set_pref("ignoredAppSuggestions", ignored.into());
            return self.keep_prefs();
        }
        let before = self.cfg.pinned.clone();
        let words = words(native_text::current());
        let names: Vec<&str> = idea.apps.iter().map(|(name, ..)| name.as_str()).collect();
        let names = names.join(", ");
        let ids: Vec<String> = idea.apps.iter().map(|(.., id)| id.clone()).collect();
        let (glyph, said) = match idea.kind {
            "add" => ("check", words.with("ideas.added", "name", &names)),
            "group" => ("check", words.get("ideas.grouped").to_string()),
            "hours" => return self.give_part_of_day(&idea),
            "out" => ("check", words.with("rhythm.outDone", "name", &names)),
            "beside" => ("check", words.get("rhythm.besideDone").to_string()),
            _ => ("trash", words.with("ideas.removed", "names", &names)),
        };
        self.change(|pins| match idea.kind {
            "add" => {
                for (name, path, _) in &idea.apps {
                    super::pins::add(pins, None, name, path, "app");
                }
            }
            "group" => {
                // One that OpenCode thought of may not be on the dock yet.
                let there = |pins: &mut Vec<PinnedApp>, one: &(String, String, String)| match one {
                    (name, path, id) if id.is_empty() => {
                        super::pins::add(pins, None, name, path, "app")
                    }
                    (_, _, id) => id.clone(),
                };
                let all: Vec<_> = idea.apps.iter().map(|one| there(pins, one)).collect();
                together(pins, &all, &idea.name);
            }
            "out" => {
                super::pins::take_out(pins, &ids[0]);
            }
            "beside" => super::pins::after(pins, &ids[1], &ids[0]),
            _ => pins.retain(|pin| !ids.contains(&pin.id)),
        });
        self.offer_back(glyph, said, before);
    }

    /// A dock with only those apps at those hours, in a profile of its own: the
    /// one there is stays as it is, for the rest of the time.
    fn give_part_of_day(&mut self, idea: &home::Idea) {
        let Some(hours) = idea.hours.clone() else {
            return;
        };
        let words = words(native_text::current());
        let name = match idea.part {
            "" => idea.name.clone(),
            part => words.get(&format!("rhythm.name.{part}")).to_string(),
        };
        let apps = idea.apps.iter();
        let apps =
            apps.map(|(name, path, _)| (crate::programs::of(path).key, name.clone(), path.clone()));
        let apps: Vec<_> = apps.collect();
        self.keep_prefs();
        std::thread::spawn(move || {
            let known = crate::profiles::names();
            let is = |one: &str| known.iter().any(|own| own.eq_ignore_ascii_case(one));
            let mut all =
                std::iter::once(name.clone()).chain((2..99).map(|nth| format!("{name} {nth}")));
            let name = all.find(|one| !is(one)).unwrap_or(name);
            let done = crate::profiles::begin(&name, words.get("prof.first")).and_then(|rest| {
                crate::config::update(|cfg| {
                    let key = |path: &str| crate::programs::of(path).key;
                    let mut add = |name: &str, path: &str| {
                        let mut one = Vec::new();
                        super::pins::add(&mut one, None, name, path, "app");
                        one.remove(0)
                    };
                    cfg.pinned = crate::rhythms::only(&cfg.pinned, &apps, &key, &mut add);
                    Ok(())
                })?;
                crate::profiles::give_hours(&name, &hours, &rest)
            });
            if let Err(error) = done {
                log::warn!("profile: {error}");
                return super::desk::fail("overhaul.failed");
            }
            let says = words.with("prof.timed", "name", &name);
            let says = says
                .replace("{from}", &hours.from)
                .replace("{to}", &hours.to);
            let page = Act::Settings(Some("profiles".into()));
            let sees = Button::new("", words.get("assist.see"), page);
            crate::bar::say(Note::done("clock", says).with(sees));
        });
    }

    /// What is asked of Booki's own update, from its page or from a note.
    pub(super) fn update_booki(&mut self, what: Renew) {
        use crate::updates;
        match what {
            Renew::Look => {
                spawn(updates::look(true));
            }
            Renew::Get => {
                let by_hand = matches!(updates::state(), Update::There(offer) if !offer.own);
                if by_hand {
                    let page = "https://github.com/punkable/booki/releases/latest";
                    return self.run(Act::Launch(page.into(), Vec::new()), Default::default());
                }
                spawn(updates::get());
            }
            Renew::Stop => updates::stop(),
            Renew::Put => {
                // Nothing that is being changed is left behind.
                self.keep_prefs();
                spawn(updates::put());
            }
            Renew::Calm(waits) => updates::when_calm(waits),
            Renew::Skip(skips) => {
                self.keep_prefs();
                updates::skip(skips);
            }
        }
    }

    /// It is another thing now. Who does not have its page in front is told
    /// beside the dock, once, what they would have seen there.
    fn update_is(&mut self, now: Update) {
        let open = self.desk.prefs.as_mut();
        let sees = open.is_some_and(|open| {
            open.state.facts.looked = crate::updates::looked();
            open.state.facts.update = now.clone();
            open.state.page == "updates"
        });
        if sees {
            return;
        }
        let words = words(native_text::current());
        let see = || {
            let page = Act::Settings(Some("updates".into()));
            Button::new("", words.get("plugins.review"), page)
        };
        match now {
            Update::Ready(offer, false) if offer.trouble.is_none() => {
                let says = words.with("updates.ready", "v", &offer.version);
                let put = Button::new(
                    "refresh",
                    words.get("updates.restart"),
                    Act::Renew(Renew::Put),
                );
                let calm = Act::Renew(Renew::Calm(true));
                let calm = Button::new("", words.get("updates.calm"), calm);
                let note = Note::news("brand:front", says, vec![put.kind(Kind::Primary), calm]);
                self.say(note.says(words.get("updates.quick")));
            }
            Update::There(offer) | Update::Ready(offer, _) => {
                if let Some(why) = offer.trouble {
                    self.say(Note::failed(words.get(why)).with(see()));
                }
            }
            _ => {}
        }
    }
}

fn screens() -> Vec<Screen> {
    let all = win::displays::displays().into_iter().enumerate();
    all.map(|(at, one)| Screen {
        index: at as i32,
        name: one.name,
        size: one.size,
        primary: one.primary,
    })
    .collect()
}

/// The programs that have a window, by the name of their file.
fn programs() -> Vec<Program> {
    let mut all: Vec<Program> = Vec::new();
    for one in win::list_windows() {
        let file = one.exe.rsplit(['\\', '/']).next().unwrap_or("");
        let id = file.to_lowercase();
        if id.is_empty() || all.iter().any(|other| other.id == id) {
            continue;
        }
        let name = if one.app.is_empty() {
            id.trim_end_matches(".exe").to_string()
        } else {
            one.app
        };
        all.push(Program {
            id,
            name,
            path: one.exe,
        });
    }
    all.sort_by_key(|one| crate::util::plain(&one.name));
    all
}

/// A new group of these, where the first of them was.
fn together(pins: &mut Vec<PinnedApp>, all: &[String], name: &str) {
    let first = pins.iter().position(|pin| {
        let inside = pin.children.iter().any(|child| all.contains(&child.id));
        inside || all.contains(&pin.id)
    });
    let group = PinnedApp {
        id: super::pins::new_id(),
        kind: "group".into(),
        name: match name {
            "" => text("group.new").into(),
            name => name.into(),
        },
        ..Default::default()
    };
    let id = group.id.clone();
    pins.insert(first.unwrap_or(pins.len()), group);
    for one in all {
        super::pins::place(pins, one, Some(&id), None);
    }
}

/// A pin of the settings as they are kept, wherever it is.
fn pin_in<'a>(now: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    for pin in now["pinned"].as_array_mut()? {
        if pin["id"] == id {
            return Some(pin);
        }
        let inside = pin["children"].as_array().into_iter().flatten();
        let at = inside.enumerate().find(|(_, one)| one["id"] == id);
        if let Some(at) = at.map(|(at, _)| at) {
            return pin["children"].get_mut(at);
        }
    }
    None
}

pub(super) fn new_widget(widget: &str) -> PinnedApp {
    PinnedApp {
        id: super::pins::new_id(),
        kind: "widget".into(),
        name: words(native_text::current()).widget(widget).into(),
        widget: Some(widget.into()),
        style: Some(json!({})),
        ..Default::default()
    }
}

fn ask_shelf(again: bool) {
    spawn(async move {
        match crate::app_shelf::app_shelf(Some(again)).await {
            Ok(shelf) => know(Fact::Shelf(prefs::Shelf {
                keys: shelf.keys.into_iter().collect(),
                known: shelf.known,
                folders: shelf.folders,
                apps: shelf
                    .apps
                    .into_iter()
                    .map(|one| apps::Offer {
                        name: one.name,
                        path: one.path,
                        key: one.key,
                        open: one.open,
                        used: one.used,
                        days: one.days,
                        minutes: one.minutes,
                        new: one.new,
                        tool: one.tool,
                    })
                    .collect(),
            })),
            Err(error) => log::warn!("Settings: the apps of this PC: {error}"),
        }
    });
}

/// The place in Settings of what the last version brought.
pub(crate) const NEWS: &str = "news";

fn ask_recovery() {
    std::thread::spawn(|| {
        let now = crate::config::recovery_status();
        let there = !now.kind.is_empty();
        know(Fact::Recovery(there.then_some((now.kind, now.blocked))));
    });
}

/// What Booki takes, after a while: again and again while Home is looked at.
fn ask_weight(after: Duration) {
    static ASKED: AtomicBool = AtomicBool::new(false);
    if ASKED.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(after);
        let now = crate::metrics::app_usage();
        ASKED.store(false, Ordering::Relaxed);
        know(Fact::Weight(now));
    });
}

/// The apps of the dock that were used on more days: their name, their path and
/// on how many; and how many days are known.
fn most_used(now: &Value) -> prefs::Most {
    let pins = serde_json::from_value(now["pinned"].clone());
    let pins: Vec<crate::config::PinnedApp> = pins.unwrap_or_default();
    let used = crate::foresight::days_used();
    let apps = pins
        .iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
        .filter(|pin| pin.kind == "app" && !pin.path.is_empty());
    let mut all: Vec<_> = apps
        .map(|pin| {
            let days = used.of(&crate::programs::of(&pin.path).key);
            (pin.name.clone(), pin.path.clone(), days)
        })
        .filter(|(.., days)| *days > 0)
        .collect();
    all.sort_by_key(|(.., days)| std::cmp::Reverse(*days));
    all.truncate(5);
    (all, if used.knows() { used.days } else { 0 })
}

fn ask_deeds() {
    spawn(async {
        let all = crate::activity::activity_list().await;
        let (words, now) = (words(native_text::current()), crate::clock::now_ms());
        let told = all.iter().enumerate().map(|(nth, one)| {
            let mut deed = told::deed(one, words, now);
            deed.back &= one.kind != "set" || crate::history::reaches(&all[..nth]);
            deed
        });
        let all = told.collect();
        know(Fact::Deeds(all));
    });
}

fn ask_learned() {
    spawn(async {
        let found = serde_json::to_value(crate::foresight::learned().await);
        let found = found.ok().and_then(|all| serde_json::from_value(all).ok());
        know(Fact::Learned(found.unwrap_or_default()));
    });
}

/// What is only a comfort of this window, apart from the settings.
#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct Kept {
    /// The last colour of one's own.
    mine: String,
    /// The page that was open, and whether the first steps were sent away.
    page: String,
    setup_seen: bool,
    /// How big it was left, when it did not fill the screen.
    size: [f32; 2],
}

impl Kept {
    fn file() -> std::path::PathBuf {
        crate::config::config_dir().join("settings-window.json")
    }
    fn read() -> Self {
        let file = std::fs::read(Self::file()).ok();
        file.and_then(|file| serde_json::from_slice(&file).ok())
            .unwrap_or_default()
    }
    fn write(&self) {
        if let Ok(file) = serde_json::to_vec(self) {
            let _ = crate::snapshot::write_bytes(&Self::file(), &file);
        }
    }
}
