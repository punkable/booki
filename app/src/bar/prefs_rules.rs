//! What the page of the rules does: one is understood, made, changed and
//! thrown away.
use super::prefs::Pref;
use super::prefs_stage::{know, Fact};
use super::screen::Stage;
use crate::assistant::help::{help, text_of, Part};
use crate::host::spawn;
use crate::native_text;
use crate::rules::{self, Known};
use serde_json::{json, Map, Value};

impl Stage {
    fn rules_now(&self) -> Map<String, Value> {
        let mut now = self.prefs_now();
        match now["rules"].take() {
            Value::Object(all) => all,
            _ => Map::new(),
        }
    }
    fn keep_rules(&mut self, all: Map<String, Value>) {
        self.set_pref("rules", all.into());
        self.keep_prefs();
    }

    /// One more, on or to be looked at first. False: there are too many.
    fn add_rule(&mut self, mut rule: Value, on: bool) -> bool {
        let mut all = self.rules_now();
        if all.len() >= rules::MOST {
            return false;
        }
        let id = rules::fresh(&all);
        rule["on"] = on.into();
        all.insert(id.clone(), rule);
        if let Some(open) = &mut self.desk.prefs {
            open.state.rule = Some(id);
        }
        self.keep_rules(all);
        true
    }
    /// What the Assistant proposed, and was accepted.
    pub(super) fn accept_rule(&mut self, mut rule: Value) {
        let mut all = self.cfg.rules.clone();
        rule["on"] = true.into();
        all.insert(rules::fresh(&all), rule);
        self.keep_all([("rules".to_string(), all.into())].into_iter().collect());
    }

    /// Something of the one that is open. `value` may be several at once.
    pub(super) fn set_rule(&mut self, key: &str, value: Value) {
        let open = self.desk.prefs.as_ref();
        let Some(id) = open.and_then(|open| open.state.rule.clone()) else {
            return;
        };
        let mut all = self.rules_now();
        let Some(rule) = all.get_mut(&id) else { return };
        if value.is_null() {
            if let Some(rule) = rule.as_object_mut() {
                rule.remove(key);
            }
        } else {
            rule[key] = value;
        }
        self.set_pref("rules", all.into());
    }

    /// What was written in one of its fields.
    pub(super) fn write_rule(&mut self, field: &str, written: &str) {
        match field {
            "rule.name" => {
                let name: String = written.chars().take(120).collect();
                self.set_rule("name", name.into());
            }
            "rule.from" | "rule.to" => {
                let Some(at) = super::chores::time_of(written) else {
                    return;
                };
                self.set_rule(field.trim_start_matches("rule."), at.into());
            }
            _ => return,
        }
        self.keep_prefs();
    }

    /// What there is here for a rule to speak of.
    pub(super) fn known_for_rules(&self) -> Known {
        fn walk(pins: &[crate::config::PinnedApp], into: &mut Vec<(String, String)>) {
            for pin in pins {
                walk(&pin.children, into);
                if pin.kind == "app" && !pin.path.is_empty() {
                    into.push((pin.name.clone(), pin.path.clone()));
                }
            }
        }
        let mut apps = Vec::new();
        walk(&self.cfg.pinned, &mut apps);
        let facts = self.desk.prefs.as_ref().map(|open| &open.state.facts);
        let shelf = facts.and_then(|facts| facts.shelf.as_ref());
        let offers = shelf.into_iter().flat_map(|shelf| &shelf.apps);
        apps.extend(offers.map(|one| (one.name.clone(), one.path.clone())));
        Known {
            apps,
            profiles: crate::profiles::names(),
            lights: facts
                .and_then(|facts| facts.lights.clone())
                .unwrap_or_default(),
        }
    }

    pub(super) fn do_rule(&mut self, what: &'static str, about: String) {
        match what {
            "rule-say" => {
                let known = self.known_for_rules();
                let Some(open) = &mut self.desk.prefs else {
                    return;
                };
                let text = open.state.written.trim().to_string();
                if open.state.writing != "rule.say" || text.is_empty() || open.state.rule_thinks {
                    return self.use_pref(Pref::Write("rule.say"), None);
                }
                (open.state.rule_thinks, open.state.rule_wrong) = (true, None);
                let about = json!({ "text": text, "language": native_text::current(),
                    "profiles": known.profiles, "lights": known.lights });
                spawn(async move {
                    let answer = help(Part::Rules, rules::RULES, about).await;
                    know(Fact::Ruled(text, answer));
                });
            }
            "rule-example" => {
                self.use_pref(Pref::Write("rule.say"), None);
                if let Some(open) = &mut self.desk.prefs {
                    open.state.written = about;
                }
                self.show_prefs(None);
                if let Some(open) = &mut self.desk.prefs {
                    open.panel.write_in(false);
                }
                return;
            }
            "rule-new" => {
                self.add_rule(json!({ "when": "game", "quiet": true }), false);
                return self.see_rule();
            }
            "rule-open" => {
                if let Some(open) = &mut self.desk.prefs {
                    let same = open.state.rule.as_ref() == Some(&about);
                    open.state.rule = (!same).then_some(about);
                    open.state.writing = "search";
                    open.state.written.clear();
                }
            }
            "rule-on" => {
                let mut all = self.rules_now();
                if let Some(rule) = all.get_mut(&about) {
                    rule["on"] = (rule["on"] != true).into();
                }
                self.keep_rules(all);
            }
            "rule-gone" => {
                let mut all = self.rules_now();
                all.remove(&about);
                self.keep_rules(all);
            }
            "rule-weekday" => {
                let day: u8 = about.parse().unwrap_or(0);
                let id = self
                    .desk
                    .prefs
                    .as_ref()
                    .and_then(|open| open.state.rule.clone());
                let all = self.rules_now();
                let rule = id.and_then(|id| rules::Rule::of(&id, all.get(&id)?));
                let Some(rules::When::Hours(_, _, mut days)) = rule.map(|rule| rule.when) else {
                    return;
                };
                match days.iter().position(|one| *one == day) {
                    // With none it would be every day again.
                    Some(at) if days.len() > 1 => drop(days.remove(at)),
                    Some(_) => {}
                    None => days.push(day),
                }
                self.set_rule("days", json!(days));
                self.keep_prefs();
            }
            // Which program: of all there are, in a menu.
            "rule-pick" => {
                let key = if about == "app" {
                    "rule.@app"
                } else {
                    "rule.@open"
                };
                let mut seen = std::collections::HashSet::new();
                let mut apps = self.known_for_rules().apps;
                apps.retain(|(name, path)| !name.is_empty() && seen.insert(path.to_lowercase()));
                apps.sort_by_key(|(name, _)| crate::util::plain(name));
                let mut all: Vec<(Value, String)> = Vec::new();
                if about != "app" {
                    let none = super::desk::text("rule.leave").to_string();
                    all.push((Value::Null, none));
                }
                let apps = apps.into_iter().take(300);
                all.extend(apps.map(|(name, path)| (json!([path, name]), name)));
                let choice = super::prefs::build::Choice {
                    path: key,
                    all,
                    now: Value::Bool(false),
                };
                let menu = super::sheet::Menu::Choices(choice);
                return self.open_menu(menu, self.at_pointer(), false);
            }
            _ => {}
        }
        self.show_prefs(None);
    }

    /// The program that was chosen, by its path and its name.
    pub(super) fn set_rule_program(&mut self, key: &str, value: &Value) {
        let keys = match key {
            "@app" => ["app", "appName"],
            _ => ["open", "openName"],
        };
        for (at, key) in keys.into_iter().enumerate() {
            self.set_rule(key, value[at].clone());
        }
    }

    /// OpenCode understood it, or says why not.
    pub(super) fn ruled(&mut self, text: String, answer: Result<Value, String>) {
        let known = self.known_for_rules();
        let Some(open) = &mut self.desk.prefs else {
            return;
        };
        open.state.rule_thinks = false;
        let answer = match answer {
            Ok(answer) => answer,
            Err(error) => {
                self.show_prefs(None);
                return self.help_failed(&error);
            }
        };
        let lacks = rules::missing(&answer, &known).map(|name| {
            let words = super::words::words(native_text::current());
            words.with("rules.noSuch", "name", &name)
        });
        open.state.rule_wrong.clone_from(&lacks);
        let Some(rule) = rules::clean(&answer, &text, &known) else {
            let says = lacks.or_else(|| text_of(&answer, "no", 200));
            self.rule_wrong(says.unwrap_or_else(|| super::desk::text("rules.unclear").into()));
            return self.show_prefs(None);
        };
        open.state.written.clear();
        open.state.writing = "search";
        if self.add_rule(rule, false) {
            return self.see_rule();
        }
        self.rule_wrong(super::desk::text("rules.many").into());
        self.show_prefs(None);
    }
    /// The one that is open, brought into sight.
    fn see_rule(&mut self) {
        let words = super::words::words(native_text::current());
        let all = rules::all(&self.rules_now());
        if let Some(open) = &mut self.desk.prefs {
            let id = open.state.rule.as_deref();
            let one = all.iter().find(|one| Some(&*one.id) == id);
            let named = |one: &rules::Rule| match one.name.as_str() {
                "" => one.waits(words),
                name => name.to_string(),
            };
            open.state.sought = one.map(named);
        }
        self.show_prefs(Some(true));
        if let Some(open) = &mut self.desk.prefs {
            open.state.sought = None;
        }
    }
    fn rule_wrong(&mut self, says: String) {
        if let Some(open) = &mut self.desk.prefs {
            open.state.rule_wrong = Some(says);
        }
    }
}

/// What this page has to know: the lights there are, and whether there is a
/// mouse whose speed can be told.
pub(super) fn ask() {
    std::thread::spawn(|| {
        let lights = crate::host::block_on(crate::plugin_tools::rgb_profiles()).ok();
        know(Fact::Handles(lights, crate::kin::logi::there()));
    });
}
