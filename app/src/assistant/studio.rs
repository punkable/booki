//! The assistant may choose between locally detected pauses. Never pass a
//! filename, media, transcript, dock history or executable arguments.
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    remove: Vec<usize>,
}

fn checked(raw: &str, count: usize) -> Option<Vec<bool>> {
    let proposal: Proposal = serde_json::from_str(raw).ok()?;
    if proposal.remove.len() > count {
        return None;
    }
    let mut selected = vec![false; count];
    for index in proposal.remove {
        let slot = selected.get_mut(index)?;
        if *slot {
            return None;
        }
        *slot = true;
    }
    Some(selected)
}

#[cfg(windows)]
pub(crate) fn suggest(pauses: &[(u64, u64)]) -> Option<Vec<bool>> {
    if pauses.is_empty() || pauses.len() > 48 {
        return None;
    }
    let key = super::key()?;
    let cfg = crate::config::snapshot();
    let instructions="Select only unusually long silences to shorten, preserving natural pauses. Input is an array of [start,end] pairs in milliseconds, with 250 ms margins already excluded. Compare durations, spacing and clusters. If unsure omit. Return a JSON object with only remove, an array of unique zero-based indices. Never invent times.";
    let chat = [
        serde_json::json!({"role":"system","content":instructions}),
        serde_json::json!({"role":"user","content":serde_json::to_string(pauses).ok()?}),
    ];
    let session = format!("studio{}", crate::clock::now_ms());
    let raw = super::go::chat(
        &key,
        (&cfg.assistant_model, cfg.assistant_global),
        &session,
        (&chat, false),
        &mut |_| true,
    )
    .ok()?;
    checked(&raw, pauses.len())
}

#[test]
fn only_existing_local_intervals_can_be_selected() {
    assert_eq!(
        checked(r#"{"remove":[1]}"#, 3),
        Some(vec![false, true, false])
    );
    for text in [
        r#"{"remove":[3]}"#,
        r#"{"remove":[1,1]}"#,
        r#"{"remove":[-1]}"#,
        r#"{"remove":[],"path":"elsewhere"}"#,
    ] {
        assert_eq!(checked(text, 3), None);
    }
}
