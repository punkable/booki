//! What the Assistant remembers from one talk to the next: a few things the
//! person said they like, what kind of app each one is, and where the person
//! has put each one of the dock, or took it from. It stays on this
//! PC, encrypted for its user, and every line of it can be read and taken out
//! in Settings.
use crate::bar::tiles::unnamed;
use crate::config::PinnedApp;
use crate::{config, sealed, win};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// It goes with every question: a short list is a cheap one.
const MOST: usize = 12;
const LONG: usize = 140;
const APPS: usize = 400;

/// An app and a group, by the names the person sees.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Placed {
    pub(crate) app: String,
    pub(crate) group: String,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Memory {
    /// In the person's words, or nearly; the oldest first.
    pub(crate) likes: Vec<String>,
    /// What an app starts → "games", "media"…
    pub(super) kinds: BTreeMap<String, String>,
    /// What an app starts → the group the person has it in.
    pub(super) homes: BTreeMap<String, Placed>,
    /// And those it was taken out of by hand: it is not to go back by itself.
    pub(super) apart: BTreeMap<String, Vec<Placed>>,
}

/// Every app of the dock with the group it is in: by its pin.
fn places(pins: &[PinnedApp]) -> BTreeMap<&str, (&PinnedApp, Option<&PinnedApp>)> {
    let loose = pins.iter().map(|pin| (pin, None));
    let held = pins
        .iter()
        .flat_map(|group| group.children.iter().map(move |pin| (pin, Some(group))));
    loose
        .chain(held)
        .filter(|(pin, _)| pin.kind == "app" && !pin.path.is_empty())
        .map(|(pin, group)| (pin.id.as_str(), (pin, group)))
        .collect()
}

impl Memory {
    /// True when there is something new in it.
    fn learn(&mut self, likes: &[String]) -> bool {
        let before = self.likes.clone();
        for like in likes {
            let like: String = like.split_whitespace().collect::<Vec<_>>().join(" ");
            let like: String = like.chars().take(LONG).collect();
            if like.chars().count() < 4 || super::tells_a_secret(&like) {
                continue;
            }
            let same = |one: &String| one.to_lowercase() == like.to_lowercase();
            if !self.likes.iter().any(same) {
                self.likes.push(like);
            }
        }
        let over = self.likes.len().saturating_sub(MOST);
        self.likes.drain(..over);
        self.likes != before
    }

    fn unlearn(&mut self, likes: &[String]) -> bool {
        let before = self.likes.len();
        let gone = |one: &String| likes.iter().any(|like| like.trim() == one);
        self.likes.retain(|one| !gone(one));
        self.likes.len() != before
    }

    /// What a change of the dock by the person says of where they want each app.
    fn see(
        &mut self,
        before: &[PinnedApp],
        after: &[PinnedApp],
        key: impl Fn(&str) -> String,
    ) -> bool {
        let old = (self.homes.clone(), self.apart.clone());
        // A group that is called something else is the same group.
        for group in before.iter().filter(|pin| pin.kind == "group") {
            let now = after.iter().find(|pin| pin.id == group.id);
            let Some(now) = now.filter(|now| now.name != group.name && !unnamed(&now.name)) else {
                continue;
            };
            let homes = self.homes.values_mut();
            for placed in homes.chain(self.apart.values_mut().flatten()) {
                if placed.group == group.name {
                    placed.group.clone_from(&now.name);
                }
            }
            for child in now.children.iter().filter(|pin| pin.kind == "app") {
                self.settle(&key(&child.path), child, &now.name);
            }
        }
        let was = places(before);
        for (id, (pin, group)) in places(after) {
            let left = was.get(id).and_then(|(_, group)| *group);
            if left.map(|group| &group.id) == group.map(|group| &group.id) {
                continue;
            }
            let start = key(&pin.path);
            // Out of a group that is still there: not when it was undone.
            let there = |group: &&PinnedApp| after.iter().any(|pin| pin.id == group.id);
            if let Some(left) = left.filter(there).filter(|group| !unnamed(&group.name)) {
                self.homes.remove(&start);
                let apart = self.apart.entry(start.clone()).or_default();
                apart.retain(|placed| placed.group != left.name);
                apart.push(Placed {
                    app: pin.name.clone(),
                    group: left.name.clone(),
                });
            }
            if let Some(group) = group.filter(|group| !unnamed(&group.name)) {
                self.settle(&start, pin, &group.name);
            }
        }
        while self.homes.len() > APPS {
            self.homes.pop_first();
        }
        while self.apart.len() > APPS {
            self.apart.pop_first();
        }
        (&self.homes, &self.apart) != (&old.0, &old.1)
    }

    fn settle(&mut self, start: &str, pin: &PinnedApp, group: &str) {
        if let Some(apart) = self.apart.get_mut(start) {
            apart.retain(|placed| placed.group != group);
            if apart.is_empty() {
                self.apart.remove(start);
            }
        }
        let placed = Placed {
            app: pin.name.clone(),
            group: group.to_string(),
        };
        self.homes.insert(start.to_string(), placed);
    }

    /// What goes to another PC: there an app starts from somewhere else, so
    /// each is told by its name.
    pub(crate) fn to_carry(&self) -> Self {
        let named = |placed: &Placed| (by_name(&placed.app), placed.clone());
        Self {
            likes: self.likes.clone(),
            kinds: BTreeMap::new(),
            homes: self.homes.values().map(named).collect(),
            apart: BTreeMap::new(),
        }
    }

    /// Where each app goes and does not go, with whether it does.
    pub(crate) fn placed(&self) -> impl Iterator<Item = (&Placed, bool)> {
        let homes = self.homes.values().map(|placed| (placed, true));
        homes.chain(self.apart.values().flatten().map(|placed| (placed, false)))
    }

    fn unplace(&mut self, gone: &Placed, goes: bool) -> bool {
        let before = (self.homes.len(), self.apart.len());
        if goes {
            self.homes.retain(|_, placed| placed != gone);
            return self.homes.len() != before.0;
        }
        let mut found = false;
        self.apart.retain(|_, all| {
            let many = all.len();
            all.retain(|placed| placed != gone);
            found |= all.len() != many;
            !all.is_empty()
        });
        found
    }

    fn sort(&mut self, kinds: impl Iterator<Item = (String, &'static str)>) -> bool {
        let before = self.kinds.clone();
        for (key, kind) in kinds {
            if !key.is_empty() && (self.kinds.len() < APPS || self.kinds.contains_key(&key)) {
                self.kinds.insert(key, kind.into());
            }
        }
        self.kinds != before
    }
}

static KNOWN: Mutex<Option<Memory>> = Mutex::new(None);

fn file() -> std::path::PathBuf {
    config::config_dir().join("assistant.dat")
}

pub(crate) fn read() -> Memory {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known
        .get_or_insert_with(|| {
            // Before 2.2.3 it was encrypted without a mark of its own.
            let kept = std::fs::read(file()).unwrap_or_default();
            let open = if sealed::is_sealed(&kept) {
                sealed::read(&file())
            } else {
                win::unprotect_data(&kept)
            };
            let kept: Option<Memory> = open.and_then(|open| serde_json::from_slice(&open).ok());
            let mut kept = kept.unwrap_or_default();
            let kinds = std::mem::take(&mut kept.kinds).into_iter();
            kept.kinds = kinds
                .map(|(key, kind)| (crate::app_shelf::key_now(&key), kind))
                .collect();
            kept
        })
        .clone()
}

/// One change at a time: of two things learned at once, both are kept. Who only
/// reads does not wait for it.
static CHANGES: Mutex<()> = Mutex::new(());

fn change(edit: impl FnOnce(&mut Memory) -> bool) {
    let _one = CHANGES.lock().unwrap_or_else(|e| e.into_inner());
    let mut now = read();
    if !edit(&mut now) {
        return;
    }
    let bytes = serde_json::to_vec(&now).unwrap_or_default();
    if let Err(error) = sealed::write(&file(), &bytes) {
        log::warn!("the Assistant's memory was not kept: {error}");
    }
    *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
}

pub(super) fn learn(likes: &[String], gone: &[String]) {
    if !likes.is_empty() || !gone.is_empty() {
        change(|all| {
            let less = all.unlearn(gone);
            all.learn(likes) || less
        });
    }
}
pub(super) fn sort(kinds: Vec<(String, &'static str)>) {
    if !kinds.is_empty() {
        change(|all| all.sort(kinds.into_iter()));
    }
}
/// The dock was changed: what that says is learned, away from the screen.
pub(crate) fn see(before: Vec<PinnedApp>, after: Vec<PinnedApp>) {
    if places(&before).keys().eq(places(&after).keys()) && before == after {
        return;
    }
    std::thread::spawn(move || {
        change(|all| all.see(&before, &after, crate::app_shelf::key_of));
    });
}
/// What came from another PC, beside what there is; and where the programs that
/// are not here yet were, for when they are.
pub(crate) fn take(came: &Memory, missing: &[(String, String)]) {
    let waits = missing.iter().filter(|(_, group)| !group.is_empty());
    let waits = waits.map(|(app, group)| Placed {
        app: app.clone(),
        group: group.clone(),
    });
    let all: Vec<Placed> = came.homes.values().cloned().chain(waits).collect();
    change(|mine| {
        let before = mine.clone();
        mine.learn(&came.likes);
        for placed in all {
            let name = by_name(&placed.app);
            mine.homes.entry(name).or_insert(placed);
        }
        *mine != before
    });
}
/// Where an app is told by what it is called, for here it is not known yet.
pub(super) fn by_name(app: &str) -> String {
    format!("name:{}", app.trim().to_lowercase())
}
pub(crate) fn forget_places() {
    change(|all| {
        let had = !all.homes.is_empty() || !all.apart.is_empty();
        all.homes.clear();
        all.apart.clear();
        had
    });
}
/// Where an app goes, or not, taken out by the person.
pub(crate) fn drop_place(app: &str, group: &str, goes: bool) {
    let gone = Placed {
        app: app.into(),
        group: group.into(),
    };
    change(|all| all.unplace(&gone, goes));
}
/// One line of it, taken out by the person.
pub(crate) fn drop_like(like: &str) {
    change(|all| all.unlearn(&[like.to_string()]));
}
pub(crate) fn clear() {
    let _one = CHANGES.lock().unwrap_or_else(|e| e.into_inner());
    *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Memory::default());
    let _ = std::fs::remove_file(file());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn dock(shape: Value) -> Vec<PinnedApp> {
        let mut all: Vec<PinnedApp> = serde_json::from_value(shape).unwrap();
        for pin in &mut all {
            for child in &mut pin.children {
                child.path = format!("C:/{}.exe", child.id);
                child.name = child.id.to_uppercase();
            }
            if pin.kind == "app" {
                pin.path = format!("C:/{}.exe", pin.id);
                pin.name = pin.id.to_uppercase();
            }
        }
        all
    }

    #[test]
    fn it_learns_where_the_person_puts_things() {
        let app = |id: &str| json!({ "id": id, "name": "", "path": "", "kind": "app" });
        let group = |name: &str, all: &[&str]| {
            let all: Vec<Value> = all.iter().map(|id| app(id)).collect();
            json!({ "id": "g", "name": name, "path": "", "kind": "group", "children": all })
        };
        let key = |path: &str| path.to_lowercase();
        let mut all = Memory::default();
        let says = |all: &Memory| -> Vec<String> {
            let one = |(placed, goes): (&Placed, bool)| {
                format!(
                    "{}{}{}",
                    placed.app,
                    if goes { ">" } else { "x" },
                    placed.group
                )
            };
            all.placed().map(one).collect()
        };
        let loose = dock(json!([app("a"), app("b"), group("Fun", &["c"])]));
        let held = dock(json!([app("b"), group("Fun", &["c", "a"])]));
        assert!(!all.see(&loose, &loose, key), "nothing was moved");
        assert!(all.see(&loose, &held, key));
        assert_eq!(says(&all), ["A>Fun"]);
        // Under another name it is the same group.
        let named = dock(json!([app("b"), group("Games", &["c", "a"])]));
        all.see(&held, &named, key);
        assert_eq!(says(&all), ["A>Games", "C>Games"]);
        let out = dock(json!([app("a"), app("b"), group("Games", &["c"])]));
        all.see(&named, &out, key);
        assert_eq!(says(&all), ["C>Games", "AxGames"]);
        all.see(&out, &named, key);
        assert_eq!(says(&all), ["A>Games", "C>Games"], "it was put back");
        let apart = dock(json!([app("b"), app("c"), app("a")]));
        all.see(&named, &apart, key);
        assert_eq!(
            says(&all),
            ["A>Games", "C>Games"],
            "a group undone says nothing"
        );
        let gone = Placed {
            app: "A".into(),
            group: "Games".into(),
        };
        assert!(all.unplace(&gone, true) && !all.unplace(&gone, true));
        assert_eq!(says(&all), ["C>Games"]);
    }

    #[test]
    fn it_keeps_a_short_list_and_no_secret() {
        let mut all = Memory::default();
        let says = |text: &str| vec![text.to_string()];
        assert!(all.learn(&says("  Games   at the end ")));
        assert!(!all.learn(&says("games at the end")), "it knew");
        assert!(!all.learn(&says("my key is oc_sk_0123456789abcdefghij")));
        assert!(!all.learn(&says("ok")));
        for at in 0..20 {
            all.learn(&says(&format!("thing number {at}")));
        }
        assert_eq!(all.likes.len(), MOST);
        assert_eq!(all.likes.last().unwrap(), "thing number 19");
        assert!(all.unlearn(&says("thing number 19")));
        assert!(all.sort([("a.exe".to_string(), "media")].into_iter()));
        assert!(!all.sort([("a.exe".to_string(), "media")].into_iter()));
    }
}
