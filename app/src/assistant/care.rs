//! What keeps the dock safe from its Assistant. What the person did while she
//! was thinking is never lost, what the dock was before each change is kept,
//! and an answer that would take off a great deal says so.
use crate::config::PinnedApp;
use crate::{config, snapshot};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// How many docks of before are kept.
const KEPT: usize = 5;

/// Three ways: what she wants over what there was, with what has been changed
/// since by somebody else. Where both changed the same, she was asked for it.
fn merged(base: &Value, wanted: &Value, now: &Value) -> Value {
    if wanted == base {
        return now.clone();
    }
    if now == base {
        return wanted.clone();
    }
    let (Value::Object(was), Value::Object(new), Value::Object(own)) = (base, wanted, now) else {
        return wanted.clone();
    };
    let keys: HashSet<&String> = was.keys().chain(new.keys()).chain(own.keys()).collect();
    let mut all = Map::new();
    for key in keys {
        let of = |from: &Map<String, Value>| from.get(key).cloned().unwrap_or(Value::Null);
        let one = merged(&of(was), &of(new), &of(own));
        if !one.is_null() {
            all.insert(key.clone(), one);
        }
    }
    Value::Object(all)
}

/// A pin without what it holds.
fn alone(pin: &PinnedApp) -> PinnedApp {
    PinnedApp {
        children: Vec::new(),
        ..pin.clone()
    }
}

fn each(pins: &[PinnedApp]) -> impl Iterator<Item = &PinnedApp> {
    pins.iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
}

/// The dock as it was `wanted` when it was `base`, over how it is `now`: what
/// was added since stays, what was taken off since does not come back, and
/// what was written since in a note or a timer is the one that counts.
pub(crate) fn rebase(
    base: &[PinnedApp],
    wanted: Vec<PinnedApp>,
    now: &[PinnedApp],
) -> Vec<PinnedApp> {
    if base == now {
        return wanted;
    }
    let was: HashMap<&str, &PinnedApp> = each(base).map(|pin| (pin.id.as_str(), pin)).collect();
    let is: HashMap<&str, &PinnedApp> = each(now).map(|pin| (pin.id.as_str(), pin)).collect();
    let fresh = |pin: PinnedApp| -> Option<PinnedApp> {
        let Some(before) = was.get(pin.id.as_str()) else {
            // It comes with this change.
            return Some(pin);
        };
        let own = is.get(pin.id.as_str())?;
        let value = |pin: &PinnedApp| serde_json::to_value(alone(pin)).unwrap_or_default();
        let both = merged(&value(before), &value(&pin), &value(own));
        let mut one: PinnedApp = serde_json::from_value(both).unwrap_or_else(|_| alone(&pin));
        one.children = pin.children;
        Some(one)
    };
    let mut all: Vec<PinnedApp> = Vec::new();
    for pin in wanted {
        let held = !pin.children.is_empty();
        let Some(mut pin) = fresh(pin) else {
            continue;
        };
        pin.children = pin.children.into_iter().filter_map(&fresh).collect();
        if !(pin.kind == "group" && held && pin.children.is_empty()) {
            all.push(pin);
        }
    }
    // What is new since, where the person put it.
    let there: HashSet<String> = each(&all).map(|pin| pin.id.clone()).collect();
    let new = |pin: &PinnedApp| !was.contains_key(pin.id.as_str()) && !there.contains(&pin.id);
    let mut before: Option<&str> = None;
    for pin in now {
        if new(pin) {
            let mut pin = pin.clone();
            // What a new group took from elsewhere is there already.
            pin.children.retain(|child| new(child));
            if pin.kind != "group" || !pin.children.is_empty() {
                let at = before.and_then(|id| all.iter().position(|one| one.id == id));
                all.insert(at.map_or(all.len(), |at| at + 1), pin);
            }
        } else {
            let children: Vec<PinnedApp> = pin
                .children
                .iter()
                .filter(|one| new(one))
                .cloned()
                .collect();
            if !children.is_empty() {
                match all.iter_mut().find(|one| one.id == pin.id) {
                    Some(group) => group.children.extend(children),
                    None => all.extend(children),
                }
            }
        }
        before = Some(&pin.id);
    }
    all
}

/// The same with the pins as the settings keep them.
pub(crate) fn rebased(base: &Value, wanted: Value, now: &Value) -> Value {
    let pins = |all: &Value| serde_json::from_value::<Vec<PinnedApp>>(all.clone());
    let (Ok(base), Ok(new), Ok(now)) = (pins(base), pins(&wanted), pins(now)) else {
        return wanted;
    };
    serde_json::to_value(rebase(&base, new, &now)).unwrap_or(wanted)
}

/// Back to a dock of before: everything where it was and what is not there any
/// more, with what is written now in the notes, and what is new at the end.
pub(crate) fn back_to(past: Vec<PinnedApp>, now: &[PinnedApp]) -> Vec<PinnedApp> {
    let there: HashSet<&str> = each(now).map(|pin| pin.id.as_str()).collect();
    let mut base = past.clone();
    base.retain(|pin| there.contains(pin.id.as_str()));
    for pin in &mut base {
        pin.children.retain(|one| there.contains(one.id.as_str()));
    }
    // Of a group that is gone, what is still somewhere is known too.
    let gone = past.iter().filter(|pin| !there.contains(pin.id.as_str()));
    let inside = gone.flat_map(|pin| pin.children.iter().cloned());
    let inside: Vec<PinnedApp> = inside
        .filter(|one| there.contains(one.id.as_str()))
        .collect();
    base.extend(inside);
    rebase(&base, past, now)
}

/// How many things a change takes off, and of how many.
pub(crate) fn takes(before: &[PinnedApp], after: &[PinnedApp]) -> (usize, usize) {
    let counts = |pin: &&PinnedApp| !matches!(pin.kind.as_str(), "separator" | "group");
    let stay: HashSet<&str> = each(after).map(|pin| pin.id.as_str()).collect();
    let all = each(before).filter(counts).count();
    let gone = each(before)
        .filter(counts)
        .filter(|pin| !stay.contains(pin.id.as_str()));
    (gone.count(), all)
}

/// How many things there are on a dock.
pub(crate) fn things(pins: &[PinnedApp]) -> usize {
    takes(pins, pins).1
}

/// Enough to stop and look before saying yes.
pub(crate) fn is_much((gone, all): (usize, usize)) -> bool {
    gone >= 5 || (gone >= 2 && gone * 2 >= all)
}

/// A dock as it was before the Assistant changed it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Past {
    pub(crate) at: i64,
    pub(crate) pins: Vec<PinnedApp>,
}

fn add(all: &mut Vec<Past>, pins: Vec<PinnedApp>, at: i64) {
    if pins.is_empty() || all.last().is_some_and(|last| last.pins == pins) {
        return;
    }
    all.push(Past { at, pins });
    let over = all.len().saturating_sub(KEPT);
    all.drain(..over);
}

static FILE: Mutex<()> = Mutex::new(());
fn path() -> std::path::PathBuf {
    config::config_dir().join("assistant-before.json")
}

/// The oldest first.
pub(crate) fn past() -> Vec<Past> {
    let bytes = std::fs::read(path()).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Keep how the dock is before it is changed; also after Booki is shut.
pub(crate) fn keep(pins: Vec<PinnedApp>) {
    let at = crate::clock::now_ms();
    std::thread::spawn(move || {
        let _guard = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = past();
        add(&mut all, pins, at);
        let bytes = serde_json::to_vec(&all).unwrap_or_default();
        if let Err(error) = snapshot::write_bytes(&path(), &bytes) {
            log::warn!("assistant: the dock of before was not kept: {error}");
        }
    });
}

/// With the rest, when all is put as it came.
pub(crate) fn clear() {
    let _guard = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_file(path());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pins(all: Value) -> Vec<PinnedApp> {
        serde_json::from_value(all).unwrap()
    }
    fn app(id: &str) -> Value {
        json!({ "id": id, "kind": "app", "name": id, "path": format!("C:/{id}.exe") })
    }
    fn seen(all: &[PinnedApp]) -> String {
        let one = |pin: &PinnedApp| {
            let inside: Vec<&str> = pin.children.iter().map(|one| one.id.as_str()).collect();
            if inside.is_empty() {
                pin.id.clone()
            } else {
                format!("{}({})", pin.id, inside.join("+"))
            }
        };
        all.iter().map(one).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_the_person_did_meanwhile_is_not_lost() {
        let group = |id: &str, all: Vec<Value>| json!({ "id": id, "kind": "group", "name": id, "children": all });
        let base = pins(json!([app("a"), app("b"), app("c"), app("d")]));
        let wanted = pins(json!([
            app("d"),
            group("g", vec![app("a"), app("b")]),
            app("c")
        ]));
        // Nothing else happened.
        assert_eq!(seen(&rebase(&base, wanted.clone(), &base)), "d g(a+b) c");
        // One was pinned after "b", and "c" was taken off.
        let now = pins(json!([app("a"), app("b"), app("new"), app("d")]));
        let done = rebase(&base, wanted.clone(), &now);
        assert_eq!(
            seen(&done),
            "d g(a+b) new",
            "\"b\" is not on the bar any more"
        );
        // All that was going to be together was taken off.
        let now = pins(json!([app("c"), app("d")]));
        assert_eq!(seen(&rebase(&base, wanted.clone(), &now)), "d c");
        // A group of the person's own, with one of them and a new one.
        let now = pins(json!([
            group("own", vec![app("a"), app("x")]),
            app("b"),
            app("c"),
            app("d")
        ]));
        assert_eq!(seen(&rebase(&base, wanted, &now)), "d g(a+b) c own(x)");
    }

    #[test]
    fn what_was_written_meanwhile_is_the_one_that_counts() {
        let note = |text: &str, colour: &str| {
            json!({ "id": "n", "kind": "widget", "widget": "notes", "name": "",
                    "style": { "notes": [{ "id": "1", "text": text }], "variant": colour } })
        };
        let base = pins(json!([app("a"), note("old", "glass")]));
        let wanted = pins(json!([note("old", "solid"), app("a")]));
        let now = pins(json!([app("a"), note("written since", "glass")]));
        let done = rebase(&base, wanted, &now);
        assert_eq!(seen(&done), "n a");
        let style = done[0].style.as_ref().unwrap();
        assert_eq!(style["notes"][0]["text"], "written since");
        assert_eq!(style["variant"], "solid", "and what she was asked for too");
    }

    #[test]
    fn undoing_brings_back_only_what_she_did() {
        let before = pins(json!([app("a"), app("b"), app("c")]));
        let after = pins(json!([app("c"), app("a")]));
        // Since then "d" was pinned and "a" taken off.
        let now = pins(json!([app("c"), app("d")]));
        assert_eq!(seen(&rebase(&after, before, &now)), "b c d");
    }

    #[test]
    fn a_dock_of_before_comes_back_with_what_is_written_now() {
        let note = |text: &str| json!({ "id": "n", "kind": "widget", "widget": "notes", "name": "", "style": { "text": text } });
        let group = |id: &str, all: Vec<Value>| json!({ "id": id, "kind": "group", "name": id, "children": all });
        let past = pins(json!([
            app("a"),
            group("g", vec![app("b"), app("c")]),
            note("old")
        ]));
        let now = pins(json!([note("new"), app("d"), app("c")]));
        let back = back_to(past.clone(), &now);
        assert_eq!(seen(&back), "a g(b+c) n d");
        assert_eq!(back[2].style.as_ref().unwrap()["text"], "new");
        assert_eq!(seen(&back_to(past.clone(), &past)), "a g(b+c) n");
        assert_eq!(seen(&back_to(past, &[])), "a g(b+c) n");
    }

    #[test]
    fn whatever_happens_nothing_is_there_twice_nor_lost() {
        let mut seed = 7_u64;
        let mut roll = |most: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % most.max(1)
        };
        for turn in 0..3_000 {
            let mut some = |salt: usize| {
                let mut bar: Vec<PinnedApp> = Vec::new();
                let mut used = HashSet::new();
                for _ in 0..roll(9) {
                    let id = roll(12) + if roll(4) == 0 { salt } else { 0 };
                    if !used.insert(id) {
                        continue;
                    }
                    let pin = pins(json!([app(&format!("p{id}"))])).remove(0);
                    match bar.iter_mut().rfind(|one| one.kind == "group") {
                        Some(group) if roll(2) == 0 => group.children.push(pin),
                        _ if roll(3) == 0 => bar.push(PinnedApp {
                            id: format!("g{id}"),
                            kind: "group".into(),
                            children: vec![pin],
                            ..Default::default()
                        }),
                        _ => bar.push(pin),
                    }
                }
                bar
            };
            let (base, wanted, now) = (some(0), some(100), some(200));
            let done = rebase(&base, wanted.clone(), &now);
            let mut there = HashSet::new();
            for pin in each(&done) {
                assert!(there.insert(pin.id.clone()), "{turn}: {} twice", pin.id);
            }
            let old: HashSet<&str> = each(&base).map(|pin| pin.id.as_str()).collect();
            for pin in each(&now).filter(|pin| pin.kind == "app") {
                let new = !old.contains(pin.id.as_str());
                assert!(
                    !new || there.contains(&pin.id),
                    "{turn}: {} was lost",
                    pin.id
                );
            }
        }
    }

    #[test]
    fn taking_off_a_great_deal_is_told_and_the_docks_of_before_are_a_few() {
        let many: Vec<Value> = (0..12).map(|nth| app(&format!("p{nth}"))).collect();
        let all = pins(json!(many));
        assert_eq!(takes(&all, &all[..3]), (9, 12));
        assert!(is_much((9, 12)) && is_much((2, 3)) && is_much((5, 40)));
        assert!(!is_much((1, 1)) && !is_much((2, 12)) && !is_much((0, 0)));
        let mut kept = Vec::new();
        for nth in 1..12 {
            add(&mut kept, all[..nth].to_vec(), nth as i64);
            add(&mut kept, all[..nth].to_vec(), 99);
        }
        assert_eq!(kept.len(), KEPT);
        assert_eq!(kept.last().map(|one| one.pins.len()), Some(11));
        add(&mut kept, Vec::new(), 5);
        assert_eq!(kept.len(), KEPT, "an empty one is nothing to go back to");
    }
}
