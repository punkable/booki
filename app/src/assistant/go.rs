//! OpenCode Go over its documented address, with the person's own key.
use crate::clock::rfc3339_seconds;
use crate::opencode::UsageWindow;
use crate::util::Secret;
use serde_json::{json, Value};
use std::io::{BufRead, Read};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const BASE: &str = "https://opencode.ai/inference/go";
const AGENT: &str = concat!("booki/", env!("CARGO_PKG_VERSION"));
/// Good at this, quick and generous within the plan, best first.
const PREFERRED: [&str; 3] = ["glm-5.3", "glm-5.3-flash", "kimi-k3.1-pro"];
/// Processed outside Europe and the United States, as OpenCode documents:
/// only for who has accepted it here, and allowed "Global" in OpenCode too.
const FAR: [&str; 2] = ["deepseek", "longcat"];

#[cfg(all(windows, booki_alpha))]
const NAME: &str = "BookiAlpha/OpenCodeGo";
#[cfg(all(windows, not(any(booki_alpha, booki_dev))))]
const NAME: &str = "Booki/OpenCodeGo";
#[cfg(all(windows, booki_dev))]
const NAME: &str = "BookiDev/OpenCodeGo";

/// Only in what Booki is tested and photographed with, never in an installer:
/// answers written beforehand, one a line, in place of OpenCode. Nothing is
/// sent then, nor any key read.
#[cfg(any(booki_dev, debug_assertions))]
fn rehearsed() -> Option<Vec<String>> {
    let file = std::env::var("BOOKI_ANSWERS").ok()?;
    let text = std::fs::read_to_string(file).ok()?;
    Some(text.lines().map(str::to_string).collect())
}
#[cfg(not(any(booki_dev, debug_assertions)))]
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

/// Who hears an answer while it is written: all of it so far. False when
/// nobody waits for it any more.
pub(super) type Hears<'a> = &'a mut dyn FnMut(&str) -> bool;

pub(super) fn send(
    path: &str,
    key: Option<&str>,
    talk: Option<(&str, &Value)>,
) -> Result<Value, String> {
    let mut nobody = |_: &str| true;
    match reach(path, key, talk, &mut nobody)? {
        Came::Whole(value) => Ok(value),
        Came::Written(text) => Ok(json!({ "choices": [{ "message": { "content": text } }] })),
    }
}

enum Came {
    Whole(Value),
    Written(String),
}

/// `talk`: the conversation it is part of, and what is said.
fn reach(
    path: &str,
    key: Option<&str>,
    talk: Option<(&str, &Value)>,
    hears: Hears,
) -> Result<Came, String> {
    let most = Duration::from_secs(if talk.is_some() { 120 } else { 12 });
    let agent = crate::reach::agent(
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(most))
            // The key goes to this address and to no other.
            .max_redirects(0)
            .https_only(true)
            .http_status_as_error(false)
            .user_agent(AGENT)
            .build(),
    );
    let url = format!("{BASE}{path}");
    let bearer = key.map(|key| Secret::new(format!("Bearer {key}")));
    let sent = match talk {
        Some((session, body)) => {
            let mut request = agent.post(&url).header("content-type", "application/json");
            if let Some(bearer) = &bearer {
                request = request.header("authorization", &**bearer);
            }
            let request = request.header("x-opencode-session", session);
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
    let kind = response.headers().get("content-type");
    let comes = kind.and_then(|kind| kind.to_str().ok());
    let comes = comes.is_some_and(|kind| kind.starts_with("text/event-stream"));
    let mut body = response.body_mut().as_reader().take(4 * 1024 * 1024);
    if comes {
        return written(&mut std::io::BufReader::new(body), hears).map(Came::Written);
    }
    let mut bytes = Vec::new();
    body.read_to_end(&mut bytes).map_err(|_| "offline")?;
    let whole = serde_json::from_slice(&bytes).map_err(|_| "answer")?;
    Ok(Came::Whole(whole))
}

/// An answer that comes in pieces (server-sent events), put together.
fn written(from: &mut dyn BufRead, hears: Hears) -> Result<String, String> {
    let mut text = String::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = from.read_until(b'\n', &mut line).map_err(|_| "offline")?;
        let piece = String::from_utf8_lossy(&line);
        let piece = piece.trim();
        if read == 0 || piece == "data: [DONE]" || piece == "data:[DONE]" {
            break;
        }
        let Some(piece) = piece.strip_prefix("data:") else {
            continue;
        };
        let Ok(piece) = serde_json::from_str::<Value>(piece) else {
            continue;
        };
        if piece["error"].is_object() {
            return Err("offline".into());
        }
        if let Some(more) = piece["choices"][0]["delta"]["content"].as_str() {
            text += more;
            if !hears(&text) {
                return Err("stopped".into());
            }
        }
    }
    if text.is_empty() {
        return Err("answer".into());
    }
    Ok(text)
}

fn read_quota(data: &Value) -> Vec<UsageWindow> {
    [("rolling", "5h"), ("weekly", "week"), ("monthly", "month")]
        .into_iter()
        .filter_map(|(name, label)| {
            let window = data.get("usage")?.get(name)?;
            Some(UsageWindow {
                label: label.into(),
                percent: window.get("percent")?.as_f64()?.clamp(0.0, 100.0) as f32,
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
    let found = read_quota(&send("/v1/usage", Some(key), None)?);
    *QUOTA.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), found.clone()));
    Ok(found)
}

static QUOTA: Mutex<Option<(Instant, Vec<UsageWindow>)>> = Mutex::new(None);

/// What is left of the plan, for the AI widget: empty without a key.
pub(crate) fn windows() -> Vec<UsageWindow> {
    if crate::config::snapshot().assistant_ai == Some(false) {
        return Vec::new();
    }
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

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Model {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Processed outside Europe and the United States.
    pub(crate) global: bool,
    /// How much of the plan a question takes, to compare one with another.
    pub(crate) takes: Option<f64>,
    /// How much it may think: quickly, or as long as it takes.
    low: bool,
    high: bool,
}

/// As OpenCode counts it: what is used, by its price, out of the limit the
/// plan has for that model. What Booki sends is some six times what it reads.
fn takes(model: &Value) -> Option<f64> {
    let text = &model["cost"]["text"];
    let price = |way: &str| text[way]["price"].as_f64();
    let limit = model["go"]["monthly_usage"]["go"].as_f64()?;
    let used = price("input")? * 6.0 + price("output")?;
    (used > 0.0 && limit > 0.0).then_some(used / limit)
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
            let can = |much: &str| {
                let all = &model["capabilities"]["reasoning"]["effort"];
                all.as_array()
                    .is_some_and(|all| all.iter().any(|one| one == much))
            };
            Some(Model {
                id: id.into(),
                name: model["name"].as_str()?.into(),
                global: FAR.iter().any(|family| id.starts_with(family)),
                takes: takes(model),
                low: can("low"),
                high: can("high"),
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
    let models = read_models(&send("/v1/models", None, None)?);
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

/// `hard`: it is given time to think, since it did not do well without.
pub(super) fn chat(
    key: &str,
    (chosen, global): (&str, bool),
    session: &str,
    (messages, hard): (&[Value], bool),
    hears: Hears,
) -> Result<String, String> {
    if let Some(all) = rehearsed() {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let text = all.get(next).cloned().ok_or("offline")?;
        // Some thought first, and some letters at a time, as the real ones come.
        std::thread::sleep(Duration::from_millis(1_200));
        let ends = text.char_indices().map(|(at, _)| at).step_by(6);
        for end in ends.chain([text.len()]) {
            if !hears(&text[..end]) {
                return Err("stopped".into());
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        return Ok(text);
    }
    let models = models()?;
    let model = pick(&models, chosen, global).ok_or("answer")?;
    // An answer has a use here and no more than that: a model that rambles is
    // cut short, and not paid for by the person. Thinking counts too.
    let most = if hard { 8_000 } else { 4_000 };
    let plain = json!({
        "model": model.id, "messages": messages, "stream": false, "max_tokens": most,
    });
    let mut body = plain.clone();
    body["stream"] = true.into();
    body["response_format"] = json!({ "type": "json_object" });
    if hard && model.high {
        body["reasoning_effort"] = "high".into();
    } else if model.low {
        body["reasoning_effort"] = "low".into();
    }
    const PATH: &str = "/openai/v1/chat/completions";
    let answer = match reach(PATH, Some(key), Some((session, &body)), hears) {
        Ok(Came::Written(text)) => return Ok(text),
        Ok(Came::Whole(answer)) => Ok(answer),
        // The request itself says what to answer; the options only help.
        Err(word) if word == "format" => send(PATH, Some(key), Some((session, &plain))),
        Err(word) => Err(word),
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
pub(super) fn said(answer: &Value) -> Option<String> {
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
    fn what_a_question_takes_is_its_price_out_of_the_limit_of_the_model() {
        let model = |input: f64, output: f64, limit: f64| {
            json!({ "cost": { "text": { "input": { "price": input }, "output": { "price": output } } },
                "go": { "monthly_usage": { "go": limit } } })
        };
        let (one, dear) = (
            takes(&model(1.0, 4.0, 200.0)),
            takes(&model(1.0, 4.0, 20.0)),
        );
        assert!((dear.unwrap() / one.unwrap() - 10.0).abs() < 1e-9);
        assert_eq!(takes(&model(1.0, 4.0, 0.0)), None);
        assert_eq!(takes(&json!({})), None);
    }

    #[test]
    fn an_answer_that_comes_in_pieces_is_put_together() {
        let piece = |text: &str| {
            let piece = json!({ "choices": [{ "delta": { "content": text } }] });
            format!("data: {piece}\r\n\r\n")
        };
        let thinks = "data: {\"choices\":[{\"delta\":{\"reasoning\":\"hm\"}}]}\n\n";
        let all = [
            ": hello\n",
            thinks,
            &piece("Uno, "),
            &piece("dós"),
            "data: [DONE]\n",
        ]
        .concat();
        let mut heard = Vec::new();
        let mut hears = |text: &str| {
            heard.push(text.to_string());
            true
        };
        let text = written(&mut all.as_bytes(), &mut hears);
        assert_eq!(text.as_deref(), Ok("Uno, dós"));
        assert_eq!(heard, ["Uno, ", "Uno, dós"]);
        let stopped = written(&mut all.as_bytes(), &mut |_| false);
        assert_eq!(stopped.unwrap_err(), "stopped");
        let broken = "data: {\"error\":{\"message\":\"x\"}}\n";
        assert!(written(&mut broken.as_bytes(), &mut |_| true).is_err());
        assert!(written(&mut "".as_bytes(), &mut |_| true).is_err());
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

    #[test]
    fn no_answer_can_end_the_dock() {
        use crate::util::batter;
        let quota = json!({ "usage": { "rolling": { "status": "ok", "percent": 30, "resetsAt": "1970-01-01T01:00:00.000Z" } },
            "data": [{ "id": "a", "pricing": { "input": 1.0 }, "context": 9 }],
            "choices": [{ "message": { "content": [{ "type": "text", "text": "{" }] } }] });
        batter::values(&quota, |data| {
            drop((read_quota(data), read_models(data), said(data)))
        });
    }
}
