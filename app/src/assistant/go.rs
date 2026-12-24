//! OpenCode Go over its documented address, with the person's own key.
use crate::ai_usage::{rfc3339_seconds, UsageWindow};
use crate::util::Secret;
use serde::Serialize;
use serde_json::{json, Value};
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const BASE: &str = "https://opencode.ai/inference/go";
const AGENT: &str = concat!("booki/", env!("CARGO_PKG_VERSION"));
/// Good at this, quick and generous within the plan, best first.
const PREFERRED: [&str; 3] = ["glm-5.3", "glm-5.3-flash", "kimi-k3.1-pro"];
/// Processed outside Europe and the United States, as OpenCode documents:
/// only for who has accepted it here, and allowed "Global" in OpenCode too.
const FAR: [&str; 2] = ["deepseek", "longcat"];

#[cfg(all(windows, not(booki_dev)))]
const NAME: &str = "Booki/OpenCodeGo";
#[cfg(all(windows, booki_dev))]
const NAME: &str = "BookiDev/OpenCodeGo";

/// Only in the edition Booki is tested with: answers written beforehand, one
/// a line, in place of OpenCode. Nothing is sent then, nor any key read.
#[cfg(booki_dev)]
fn rehearsed() -> Option<Vec<String>> {
    let file = std::env::var("BOOKI_ANSWERS").ok()?;
    let text = std::fs::read_to_string(file).ok()?;
    Some(text.lines().map(str::to_string).collect())
}
#[cfg(not(booki_dev))]
fn rehearsed() -> Option<Vec<String>> {
    None
}

#[cfg(windows)]
pub(super) fn key() -> Option<Secret> {
    if rehearsed().is_some() {
        return Some(Secret::new(String::new()));
    }
    crate::win::secret::read(NAME)
}
#[cfg(windows)]
pub(super) fn save_key(key: &str) -> Result<(), String> {
    *QUOTA.lock().unwrap_or_else(|e| e.into_inner()) = None;
    crate::win::secret::save(NAME, key)
}
#[cfg(windows)]
pub(super) fn forget_key() {
    *QUOTA.lock().unwrap_or_else(|e| e.into_inner()) = None;
    crate::win::secret::forget(NAME);
}
/// Elsewhere Booki only runs while it is being made: nothing is kept.
#[cfg(not(windows))]
pub(super) fn key() -> Option<Secret> {
    None
}
#[cfg(not(windows))]
pub(super) fn save_key(_: &str) -> Result<(), String> {
    Err("unsupported".into())
}
#[cfg(not(windows))]
pub(super) fn forget_key() {}

/// Whether it is written like OpenCode's keys (`oc_sk_…`). Anything else, such
/// as another password pasted by mistake, is not sent anywhere to find out.
pub(super) fn is_key(text: &str) -> bool {
    text.starts_with("oc_")
        && (20..=512).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_graphic())
}

/// What went wrong, in one word the page explains.
fn trouble(status: u16) -> &'static str {
    match status {
        401 => "key",
        402 | 403 => "plan",
        429 => "limit",
        // An option this model does not know.
        400 | 422 => "format",
        _ => "offline",
    }
}

fn send(
    path: &str,
    key: Option<&str>,
    session: Option<&str>,
    body: Option<&Value>,
) -> Result<Value, String> {
    let agent = crate::reach::agent(
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(if body.is_some() {
                120
            } else {
                12
            })))
            // The key goes to this address and to no other.
            .max_redirects(0)
            .https_only(true)
            .http_status_as_error(false)
            .user_agent(AGENT)
            .build(),
    );
    let url = format!("{BASE}{path}");
    let bearer = key.map(|key| Secret::new(format!("Bearer {key}")));
    let sent = match body {
        Some(body) => {
            let mut request = agent.post(&url).header("content-type", "application/json");
            if let Some(bearer) = &bearer {
                request = request.header("authorization", &**bearer);
            }
            if let Some(session) = session {
                request = request.header("x-opencode-session", session);
            }
            request.send(body.to_string())
        }
        None => {
            let mut request = agent.get(&url);
            if let Some(bearer) = &bearer {
                request = request.header("authorization", &**bearer);
            }
            request.call()
        }
    };
    // The error may carry the address, never the key; not even that is told.
    let mut response = sent.map_err(|_| "offline")?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(trouble(status).into());
    }
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(2 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|_| "offline")?;
    serde_json::from_slice(&bytes).map_err(|_| "answer".into())
}

fn read_quota(data: &Value) -> Vec<UsageWindow> {
    [("rolling", "5h"), ("weekly", "week"), ("monthly", "month")]
        .into_iter()
        .filter_map(|(name, label)| {
            let window = data.get("usage")?.get(name)?;
            Some(UsageWindow {
                label: label.into(),
                percent: window.get("percent")?.as_f64()?.clamp(0.0, 100.0),
                resets_at: window
                    .get("resetsAt")
                    .and_then(Value::as_str)
                    .and_then(rfc3339_seconds)
                    .unwrap_or(0),
            })
        })
        .collect()
}

pub(super) fn quota(key: &str) -> Result<Vec<UsageWindow>, String> {
    if rehearsed().is_some() {
        return Ok(Vec::new());
    }
    let found = read_quota(&send("/v1/usage", Some(key), None, None)?);
    *QUOTA.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), found.clone()));
    Ok(found)
}

static QUOTA: Mutex<Option<(Instant, Vec<UsageWindow>)>> = Mutex::new(None);

/// What is left of the plan, for the AI widget: empty without a key.
pub(crate) fn windows() -> Vec<UsageWindow> {
    let known = QUOTA.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some((at, windows)) = &known {
        if at.elapsed() < Duration::from_secs(240) {
            return windows.clone();
        }
    }
    let Some(key) = key() else {
        return Vec::new();
    };
    // A moment without network keeps what was known.
    quota(&key).unwrap_or_else(|_| known.map(|(_, windows)| windows).unwrap_or_default())
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct Model {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Processed outside Europe and the United States.
    pub(crate) global: bool,
    #[serde(skip)]
    low: bool,
}

/// Only models that answer in this format, and whose provider neither keeps
/// what it is sent nor trains with it.
fn read_models(data: &Value) -> Vec<Model> {
    let mut found: Vec<Model> = data["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|model| {
            model["recommended_api"] == "chat-completions"
                && model["capabilities"]["structured_output"] == true
                && model["go"]["zdr"] == true
                && model["go"]["training"] == false
                && !model["go"]["monthly_usage"].is_null()
        })
        .filter_map(|model| {
            let id = model["id"].as_str()?;
            Some(Model {
                id: id.into(),
                name: model["name"].as_str()?.into(),
                global: FAR.iter().any(|family| id.starts_with(family)),
                low: model["capabilities"]["reasoning"]["effort"]
                    .as_array()
                    .is_some_and(|efforts| efforts.iter().any(|effort| effort == "low")),
            })
        })
        .collect();
    let place = |model: &Model| PREFERRED.iter().position(|id| *id == model.id);
    found.sort_by_key(|model| place(model).unwrap_or(PREFERRED.len()));
    found
}

pub(super) fn models() -> Result<Vec<Model>, String> {
    static KNOWN: Mutex<Option<(Instant, Vec<Model>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, models)) = known.as_ref() {
        if at.elapsed() < Duration::from_secs(3_600) {
            return Ok(models.clone());
        }
    }
    let models = read_models(&send("/v1/models", None, None, None)?);
    if models.is_empty() {
        return Err("answer".into());
    }
    *known = Some((Instant::now(), models.clone()));
    Ok(models)
}

/// The one that answers. Never one that is gone, that now keeps what it is
/// sent, or that is processed far away without having been allowed.
fn pick<'a>(models: &'a [Model], chosen: &str, global: bool) -> Option<&'a Model> {
    let mut allowed = models.iter().filter(|model| global || !model.global);
    let first = models.iter().find(|model| !model.global);
    allowed.find(|model| model.id == chosen).or(first)
}

pub(super) fn chat(
    key: &str,
    (chosen, global): (&str, bool),
    session: &str,
    messages: &[Value],
) -> Result<String, String> {
    if let Some(all) = rehearsed() {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return all.get(next).cloned().ok_or_else(|| "offline".into());
    }
    let models = models()?;
    let model = pick(&models, chosen, global).ok_or("answer")?;
    let plain = json!({ "model": model.id, "messages": messages, "stream": false });
    let mut body = plain.clone();
    body["response_format"] = json!({ "type": "json_object" });
    if model.low {
        body["reasoning_effort"] = "low".into();
    }
    let post = |body: &Value| {
        send(
            "/openai/v1/chat/completions",
            Some(key),
            Some(session),
            Some(body),
        )
    };
    let answer = match post(&body) {
        // The request itself says what to answer; the options only help.
        Err(word) if word == "format" => post(&plain),
        answer => answer,
    };
    let answer = answer.map_err(|word| match word.as_str() {
        // Refused although the plan is right: OpenCode has its own switch.
        "plan" if model.global => "region".into(),
        "format" => "answer".into(),
        _ => word,
    })?;
    said(&answer).ok_or_else(|| "answer".into())
}

/// The text of the answer, whole or in parts.
fn said(answer: &Value) -> Option<String> {
    let content = &answer["choices"][0]["message"]["content"];
    let text = match content {
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect(),
        _ => content.as_str()?.to_string(),
    };
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_written_like_a_key_is_taken_for_one() {
        assert!(is_key("oc_sk_an_example_of_a_key"));
        for other in ["", "oc_sk_", "my bank password", "sk-1234567890abcdefghij"] {
            assert!(!is_key(other), "{other}");
        }
        assert!(!is_key(&format!("oc_sk_{}\r\nx-more: 1", "a".repeat(20))));
    }

    #[test]
    fn the_plan_and_its_models_are_read_as_documented() {
        let quota = read_quota(&json!({ "usage": {
            "rolling": { "status": "ok", "percent": 30, "resetsAt": "1970-01-01T01:00:00.000Z" },
            "weekly": { "status": "rate-limited", "percent": 100 },
        }}));
        let brief: Vec<_> = quota
            .iter()
            .map(|w| (w.label.as_str(), w.percent, w.resets_at))
            .collect();
        assert_eq!(brief, [("5h", 30.0, 3_600), ("week", 100.0, 0)]);
        assert!(read_quota(&json!({ "error": "x" })).is_empty());

        let answer = |content: Value| json!({ "choices": [{ "message": { "content": content } }] });
        assert_eq!(said(&answer("{}".into())).as_deref(), Some("{}"));
        let parts = json!([{ "type": "text", "text": "{" }, { "type": "text", "text": "}" }]);
        assert_eq!(said(&answer(parts)).as_deref(), Some("{}"));
        assert_eq!(said(&answer(Value::Null)), None);

        let model = |id: &str, zdr: bool, training: bool, format: &str| {
            json!({ "id": id, "name": id, "recommended_api": format,
                "capabilities": { "structured_output": true, "reasoning": { "effort": ["low"] } },
                "go": { "zdr": zdr, "training": training, "monthly_usage": { "go": 15 } } })
        };
        let models = read_models(&json!({ "data": [
            model("other", true, false, "chat-completions"),
            model("deepseek-v4-pro", true, false, "chat-completions"),
            model("keeps", false, false, "chat-completions"),
            model("trains", true, true, "chat-completions"),
            model("another-format", true, false, "messages"),
            model("glm-5.3", true, false, "chat-completions"),
        ]}));
        let ids: Vec<_> = models.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(ids, ["glm-5.3", "other", "deepseek-v4-pro"]);
        let used = |chosen, global| pick(&models, chosen, global).unwrap().id.as_str();
        assert_eq!(used("", true), "glm-5.3", "never by itself");
        assert_eq!(used("deepseek-v4-pro", false), "glm-5.3");
        assert_eq!(used("deepseek-v4-pro", true), "deepseek-v4-pro");
        assert_eq!(used("gone", false), "glm-5.3");
    }
}
