//! Field-level optimistic concurrency: unrelated edits merge, conflicts stay explicit.
use serde_json::Value;
pub fn merge(
    current: Value,
    patch: &Value,
    base: Option<&Value>,
    expected: Option<u64>,
) -> Result<Value, String> {
    let fields = patch.as_object().ok_or("invalid config patch")?;
    let object = current.as_object().ok_or("invalid config")?;
    let mut conflicts = Vec::new();
    let mut both = Vec::new();
    for (key, desired) in fields {
        if key == "revision" || !object.contains_key(key) {
            return Err(format!("unknown or protected config field: {key}"));
        }
        if let Some(base) = base {
            let untouched = base.get(key) == object.get(key)
                || (key == "pinned"
                    && matches!((base.get(key), object.get(key)),
                        (Some(was), Some(now)) if crate::pins_merge::same(was, now)));
            if !untouched && object.get(key) != Some(desired) {
                // The dock is a list: two edits of it can nearly always be one.
                let pins = (key == "pinned")
                    .then(|| Some((base.get(key)?, object.get(key)?)))
                    .flatten()
                    .and_then(|(was, now)| crate::pins_merge::three_way(was, now, desired));
                match pins {
                    Some(pins) => both.push((key.clone(), pins)),
                    None => conflicts.push(key.clone()),
                }
            }
        } else if expected.is_some_and(|value| value != current["revision"].as_u64().unwrap_or(0)) {
            conflicts.push(key.clone());
        }
    }
    if !conflicts.is_empty() {
        return Err(format!(
            "BOOKI_CONFIG_CONFLICT:{}",
            serde_json::json!({ "keys": conflicts, "current": current })
        ));
    }
    let mut next = current;
    for (key, desired) in fields {
        next[key] = desired.clone();
    }
    for (key, merged) in both {
        next[key] = merged;
    }
    Ok(next)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn unrelated_edits_merge_without_losing_newer_preferences() {
        let current = json!({"revision":2,"theme":"dark","edge":"top"});
        let result = merge(
            current,
            &json!({"theme":"light"}),
            Some(&json!({"theme":"dark"})),
            Some(1),
        )
        .unwrap();
        assert_eq!(result["edge"], "top");
        assert_eq!(result["theme"], "light");
    }
    #[test]
    fn overlapping_edits_fail_without_replacing_current_values() {
        let current = json!({"revision":2,"edge":"top"});
        let error = merge(
            current.clone(),
            &json!({"edge":"left"}),
            Some(&json!({"edge":"bottom"})),
            Some(1),
        )
        .unwrap_err();
        let details: Value =
            serde_json::from_str(error.strip_prefix("BOOKI_CONFIG_CONFLICT:").unwrap()).unwrap();
        assert_eq!(details["current"], current);
        assert_eq!(details["keys"], json!(["edge"]));
    }
    #[test]
    fn an_edit_of_the_dock_alone_is_never_a_conflict() {
        // Two pins with one id, from an old version: they cannot be followed
        // one by one, but nobody else has touched them.
        let twice = json!([{ "id": "a", "path": "C:/a.exe" }, { "id": "a", "path": "C:/b.exe" }]);
        let mut full = twice.clone();
        full[0]["recents"] = json!([]);
        let current = json!({ "revision": 2, "pinned": full });
        let mine = json!({ "pinned": [{ "id": "a", "path": "C:/a.exe" }] });
        let kept = merge(
            current.clone(),
            &mine,
            Some(&json!({ "pinned": twice })),
            None,
        )
        .unwrap();
        assert_eq!(kept["pinned"], mine["pinned"]);
        // Someone else did: it asks, as before.
        let other = json!({ "pinned": [{ "id": "a", "path": "C:/a.exe" }, { "id": "a", "path": "C:/c.exe" }] });
        assert!(merge(current, &mine, Some(&other), None).is_err());
    }

    #[test]
    fn identical_concurrent_edits_are_safe_but_revision_is_protected() {
        let current = json!({"revision":2,"edge":"top"});
        assert!(merge(
            current.clone(),
            &json!({"edge":"top"}),
            Some(&json!({"edge":"bottom"})),
            Some(1)
        )
        .is_ok());
        assert!(merge(current, &json!({"revision":99}), None, None).is_err());
    }
}
