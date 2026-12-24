//! Two edits of the dock made at the same time, one on the bar and one in
//! Settings, become one: what each added, moved, renamed or took away stays.
//! Only the same detail of the same pin set to two different things is left
//! for the person to decide.
use crate::config::PinnedApp;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

type Row = Option<String>;

/// The pins without their nesting: what each one is, and the order of the bar
/// (None) and of each group.
#[derive(Default)]
struct Flat {
    pins: HashMap<String, (Value, Row)>,
    rows: HashMap<Row, Vec<String>>,
}

impl Flat {
    /// None when a pin has no name of its own to follow it by.
    fn read(value: &Value) -> Option<Flat> {
        // Through the real type, so a missing field and its default are equal.
        let pins: Vec<PinnedApp> = serde_json::from_value(value.clone()).ok()?;
        let mut flat = Flat::default();
        flat.add(serde_json::to_value(pins).ok()?.as_array()?, None)?;
        Some(flat)
    }

    fn add(&mut self, pins: &[Value], row: Row) -> Option<()> {
        self.rows.entry(row.clone()).or_default();
        for pin in pins {
            let id = pin["id"].as_str().filter(|id| !id.is_empty())?.to_string();
            let mut pin = pin.clone();
            let children = pin.as_object_mut()?.remove("children");
            if self.pins.insert(id.clone(), (pin, row.clone())).is_some() {
                return None;
            }
            self.rows.get_mut(&row)?.push(id.clone());
            if let Some(children) = children.as_ref().and_then(Value::as_array) {
                if !children.is_empty() {
                    self.add(children, Some(id))?;
                }
            }
        }
        Some(())
    }

    fn row(&self, row: &Row) -> &[String] {
        self.rows.get(row).map_or(&[], Vec::as_slice)
    }
}

/// The same pins, whatever is written out or left as its default.
pub(crate) fn same(a: &Value, b: &Value) -> bool {
    let read = |value: &Value| {
        let pins: Vec<PinnedApp> = serde_json::from_value(value.clone()).ok()?;
        serde_json::to_value(pins).ok()
    };
    matches!((read(a), read(b)), (Some(a), Some(b)) if a == b)
}

/// None when both changed the same thing differently.
fn either<T: PartialEq + Clone>(base: &T, theirs: &T, mine: &T) -> Option<T> {
    if theirs == mine || mine == base {
        Some(theirs.clone())
    } else if theirs == base {
        Some(mine.clone())
    } else {
        None
    }
}

fn detail(
    base: Option<&Value>,
    theirs: Option<&Value>,
    mine: Option<&Value>,
) -> Option<Option<Value>> {
    if let Some(same) = either(&base, &theirs, &mine) {
        return Some(same.cloned());
    }
    let (Some(Value::Object(theirs)), Some(Value::Object(mine))) = (theirs, mine) else {
        return None;
    };
    let nothing = Map::new();
    let base = base.and_then(Value::as_object).unwrap_or(&nothing);
    let mut out = Map::new();
    let keys: HashSet<&String> = theirs.keys().chain(mine.keys()).collect();
    for key in keys {
        if let Some(value) = detail(base.get(key), theirs.get(key), mine.get(key))? {
            out.insert(key.clone(), value);
        }
    }
    Some(Some(Value::Object(out)))
}

/// Whoever moved something decides the order; what only the other side has
/// goes after the neighbour it had there.
fn order(
    base: &[String],
    theirs: &[String],
    mine: &[String],
    here: &HashSet<String>,
) -> Vec<String> {
    let shared = |row: &[String]| -> Vec<String> {
        row.iter()
            .filter(|id| base.contains(id) && theirs.contains(id) && mine.contains(id))
            .cloned()
            .collect()
    };
    let (lead, other) = if shared(mine) == shared(base) {
        (theirs, mine)
    } else {
        (mine, theirs)
    };
    let mut out: Vec<String> = lead
        .iter()
        .filter(|id| here.contains(*id))
        .cloned()
        .collect();
    for (at, id) in other.iter().enumerate() {
        if here.contains(id) && !out.contains(id) {
            let after = other[..at]
                .iter()
                .rev()
                .find_map(|before| out.iter().position(|known| known == before));
            out.insert(after.map_or(0, |position| position + 1), id.clone());
        }
    }
    out
}

pub(crate) fn three_way(base: &Value, theirs: &Value, mine: &Value) -> Option<Value> {
    let (base, theirs, mine) = (Flat::read(base)?, Flat::read(theirs)?, Flat::read(mine)?);
    let mut pins: HashMap<String, (Value, Row)> = HashMap::new();
    for id in theirs.pins.keys().chain(mine.pins.keys()) {
        let merged = match (base.pins.get(id), theirs.pins.get(id), mine.pins.get(id)) {
            (Some((was, from)), Some((a, row_a)), Some((b, row_b))) => (
                detail(Some(was), Some(a), Some(b))??,
                either(from, row_a, row_b).unwrap_or_else(|| row_b.clone()),
            ),
            // Added on both sides with one id: the same pin, if it is equal.
            (None, Some(a), Some(b)) => {
                if a.0 != b.0 {
                    return None;
                }
                b.clone()
            }
            (None, Some(new), None) | (None, None, Some(new)) => new.clone(),
            // Taken away on one side.
            _ => continue,
        };
        pins.insert(id.clone(), merged);
    }
    // A group that is gone lets its apps out onto the bar.
    let groups: HashSet<String> = pins.keys().cloned().collect();
    for (_, row) in pins.values_mut() {
        if row.as_ref().is_some_and(|group| !groups.contains(group)) {
            *row = None;
        }
    }
    let build = |row: Row| -> Vec<String> {
        let here: HashSet<String> = pins
            .iter()
            .filter(|(_, (_, parent))| *parent == row)
            .map(|(id, _)| id.clone())
            .collect();
        let mut ids = order(base.row(&row), theirs.row(&row), mine.row(&row), &here);
        let mut rest: Vec<String> = here.into_iter().filter(|id| !ids.contains(id)).collect();
        rest.sort();
        ids.extend(rest);
        ids
    };
    let whole = |id: &String| -> Value {
        let mut pin = pins[id].0.clone();
        let children: Vec<Value> = build(Some(id.clone()))
            .iter()
            .map(|child| pins[child].0.clone())
            .collect();
        if !children.is_empty() {
            pin["children"] = Value::Array(children);
        }
        pin
    };
    let merged = Value::Array(build(None).iter().map(whole).collect());
    // Nothing is allowed to get lost on the way.
    let count = Flat::read(&merged)?.pins.len();
    (count == pins.len()).then_some(merged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn app(id: &str) -> Value {
        json!({ "id": id, "kind": "app", "name": id, "path": format!("C:/{id}.exe") })
    }
    fn group(id: &str, children: &[&str]) -> Value {
        json!({ "id": id, "kind": "group", "name": id, "path": "", "children": children.iter().map(|c| app(c)).collect::<Vec<_>>() })
    }
    fn apps(ids: &[&str]) -> Value {
        Value::Array(ids.iter().map(|id| app(id)).collect())
    }
    /// "a g(x y) b"
    fn shape(value: &Value) -> String {
        let row = |pins: &Value| -> Vec<Value> { pins.as_array().cloned().unwrap_or_default() };
        row(value)
            .iter()
            .map(|pin| {
                let id = pin["id"].as_str().unwrap();
                let inner: Vec<_> = row(&pin["children"])
                    .iter()
                    .map(|c| c["id"].as_str().unwrap().to_string())
                    .collect();
                if inner.is_empty() {
                    id.to_string()
                } else {
                    format!("{id}({})", inner.join(" "))
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn merged(base: Value, theirs: Value, mine: Value) -> String {
        three_way(&base, &theirs, &mine).map_or("conflict".into(), |value| shape(&value))
    }

    #[test]
    fn additions_removals_and_moves_from_both_sides_stay() {
        let base = apps(&["a", "b", "c"]);
        assert_eq!(
            merged(
                base.clone(),
                apps(&["a", "n", "b", "c"]),
                apps(&["a", "b", "c", "m"])
            ),
            "a n b c m"
        );
        assert_eq!(
            merged(base.clone(), apps(&["a", "c"]), apps(&["c", "b", "a"])),
            "c a"
        );
        assert_eq!(
            merged(
                base.clone(),
                apps(&["b", "a", "c"]),
                apps(&["a", "b", "c", "m"])
            ),
            "b a c m"
        );
        assert_eq!(merged(base, apps(&[]), apps(&["a", "b", "c", "m"])), "m");
    }

    #[test]
    fn groups_made_filled_and_undone_meanwhile_lose_no_app() {
        let base = json!([app("a"), app("b"), group("g", &["x", "y"])]);
        // Dropped a into the group here; took y out of it there.
        let theirs = json!([app("a"), app("b"), group("g", &["x"]), app("y")]);
        let mine = json!([app("b"), group("g", &["x", "y", "a"])]);
        assert_eq!(merged(base.clone(), theirs, mine), "b g(x a) y");
        // The group was undone there while something was added to it here.
        let theirs = json!([app("a"), app("b"), app("x"), app("y")]);
        let mine = json!([app("a"), app("b"), group("g", &["x", "y", "n"])]);
        assert_eq!(merged(base, theirs, mine), "a b x y n");
    }

    #[test]
    fn different_details_merge_and_the_same_one_asks() {
        let with = |name: &str, icon: &str| json!([{ "id": "a", "kind": "app", "name": name, "path": "C:/a.exe", "icon": icon }]);
        let merged = three_way(&with("a", ""), &with("New", ""), &with("a", "i.png")).unwrap();
        assert_eq!(
            (merged[0]["name"].as_str(), merged[0]["icon"].as_str()),
            (Some("New"), Some("i.png"))
        );
        assert!(three_way(&with("a", ""), &with("One", ""), &with("Two", "")).is_none());
        // A field that is missing is its default, not a change.
        assert_eq!(
            shape(&three_way(&apps(&["a"]), &with("a", ""), &apps(&["a", "b"])).unwrap()),
            "a b"
        );
    }
}
