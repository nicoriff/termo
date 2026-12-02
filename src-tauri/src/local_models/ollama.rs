//! Ollama's HTTP API: what it has, downloading, deleting, and the variants
//! with a bigger context that agents need.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};

use crate::i18n::{tr, Msg};

/// Long enough for a busy Ollama on a slow disk, short enough that a
/// missing one doesn't hold the panel.
const QUICK: Duration = Duration::from_secs(4);
/// Deleting or creating a variant writes to disk; give it time.
const SLOW: Duration = Duration::from_secs(120);
/// No answer is ever bigger than this (the list of models).
const MAX_BODY: u64 = 4 * 1024 * 1024;

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(3)).timeout(timeout).build()
}

fn url(host: &str, path: &str) -> String {
    format!("{}{path}", host.trim_end_matches('/'))
}

/// What a failed call says: Ollama's own `error`, or why it couldn't be reached.
fn failure(err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(_, response) => {
            let mut body = String::new();
            let _ = response.into_reader().take(16 * 1024).read_to_string(&mut body);
            let said = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|value| value.get("error").and_then(Value::as_str).map(str::to_string))
                .unwrap_or(body);
            tr(Msg::LocalOllamaError(said.trim()))
        }
        ureq::Error::Transport(transport) => tr(Msg::LocalOllamaUnreachable(&transport.to_string())),
    }
}

fn read_json(response: ureq::Response) -> Result<Value, String> {
    let mut body = String::new();
    response
        .into_reader()
        .take(MAX_BODY)
        .read_to_string(&mut body)
        .map_err(|err| tr(Msg::LocalOllamaUnreachable(&err.to_string())))?;
    serde_json::from_str(&body).map_err(|err| tr(Msg::LocalOllamaError(&err.to_string())))
}

fn get(host: &str, path: &str) -> Result<Value, String> {
    let response = agent(QUICK).get(&url(host, path)).call().map_err(failure)?;
    read_json(response)
}

fn post(host: &str, path: &str, body: &Value, timeout: Duration) -> Result<Value, String> {
    let response = agent(timeout)
        .post(&url(host, path))
        .set("Content-Type", "application/json")
        .send_string(&body.to_string())
        .map_err(failure)?;
    read_json(response)
}

/// Ollama's version, or None when nothing answers at `host`.
pub fn version(host: &str) -> Option<String> {
    get(host, "/api/version").ok()?.get("version")?.as_str().map(str::to_string)
}

/// A model Ollama has.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocalModel {
    /// As Ollama and `ollama run` name it ("qwen3:4b").
    pub name: String,
    /// On disk, in bytes.
    pub size: u64,
    /// "4.0B".
    pub parameter_size: String,
    /// "Q4_K_M".
    pub quantization: String,
    pub family: String,
    /// The most the model itself can take.
    pub max_context: Option<u64>,
    /// It can call tools: what an agent needs.
    pub tools: bool,
    /// Made by Termo from another model with a bigger context window: the
    /// model it came from and the context it runs with.
    pub variant_of: Option<String>,
    pub context: Option<u32>,
}

/// The suffix Termo gives the variants it makes: `qwen3:4b` with a 32k
/// context is `qwen3:4b-ctx32k`.
pub fn variant_name(base: &str, context: u32) -> String {
    let base = if base.contains(':') { base.to_string() } else { format!("{base}:latest") };
    format!("{base}-ctx{}k", context / 1024)
}

/// The model a variant name came from, and its context.
pub fn parse_variant(name: &str) -> Option<(String, u32)> {
    let (base, ctx) = name.rsplit_once("-ctx")?;
    let thousands: u32 = ctx.strip_suffix('k')?.parse().ok()?;
    if base.is_empty() || !base.contains(':') || thousands == 0 || thousands > 1024 {
        return None;
    }
    Some((base.to_string(), thousands * 1024))
}

fn parse_model(entry: &Value) -> Option<LocalModel> {
    let name = entry.get("name").or_else(|| entry.get("model"))?.as_str()?.to_string();
    let details = entry.get("details").cloned().unwrap_or(Value::Null);
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let tools = entry
        .get("capabilities")
        .and_then(Value::as_array)
        .is_some_and(|caps| caps.iter().any(|cap| cap.as_str() == Some("tools")));
    let (variant_of, context) = match parse_variant(&name) {
        Some((base, context)) => (Some(base), Some(context)),
        None => (None, None),
    };
    Some(LocalModel {
        size: entry.get("size").and_then(Value::as_u64).unwrap_or(0),
        parameter_size: text(&details, "parameter_size"),
        quantization: text(&details, "quantization_level"),
        family: text(&details, "family"),
        max_context: details.get("context_length").and_then(Value::as_u64),
        tools,
        variant_of,
        context,
        name,
    })
}

/// The models Ollama has, by name.
pub fn models(host: &str) -> Result<Vec<LocalModel>, String> {
    let tags = get(host, "/api/tags")?;
    let mut models: Vec<LocalModel> = tags
        .get("models")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(parse_model).collect())
        .unwrap_or_default();
    // Ollama's cloud models are listed too once signed in: not local.
    models.retain(|model| !model.name.ends_with(":cloud") && !model.name.contains("-cloud"));
    models.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(models)
}

/// A model in memory right now.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Loaded {
    pub name: String,
    pub size: u64,
    /// The part of it on the graphics card.
    pub size_vram: u64,
}

pub fn loaded(host: &str) -> Vec<Loaded> {
    let Ok(ps) = get(host, "/api/ps") else { return Vec::new() };
    ps.get("models")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|entry| {
                    Some(Loaded {
                        name: entry.get("name")?.as_str()?.to_string(),
                        size: entry.get("size").and_then(Value::as_u64).unwrap_or(0),
                        size_vram: entry.get("size_vram").and_then(Value::as_u64).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A model name as Ollama's library writes them: `name`, `name:tag`,
/// `namespace/name:tag`. Anything else is refused before it goes anywhere.
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && name.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | ':'))
        && !name.contains("..")
}

fn checked(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if is_valid_name(name) {
        Ok(name)
    } else {
        Err(tr(Msg::LocalBadModelName(name)))
    }
}

pub fn delete(host: &str, name: &str) -> Result<(), String> {
    let name = checked(name)?;
    agent(SLOW)
        .delete(&url(host, "/api/delete"))
        .set("Content-Type", "application/json")
        .send_string(&json!({ "model": name }).to_string())
        .map_err(failure)?;
    Ok(())
}

/// Makes `base` with `context` tokens of context as a model of its own (it
/// shares the files, so it takes no space), and returns its name.
pub fn create_variant(host: &str, base: &str, context: u32) -> Result<String, String> {
    let base = checked(base)?;
    let name = variant_name(base, context);
    post(
        host,
        "/api/create",
        &json!({ "model": name, "from": base, "parameters": { "num_ctx": context }, "stream": false }),
        SLOW,
    )?;
    Ok(name)
}

/// How a download is going, as the panel shows it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PullProgress {
    pub model: String,
    /// "starting", "downloading", "verifying", "finishing" or "done".
    pub stage: &'static str,
    pub completed: u64,
    pub total: u64,
}

/// Turns the lines of Ollama's pull stream into progress, summing the parts
/// (a model is several files, each reported on its own).
#[derive(Default)]
pub struct PullTracker {
    parts: BTreeMap<String, (u64, u64)>,
}

impl PullTracker {
    /// The progress after `line`, or the error Ollama reported in it.
    pub fn line(&mut self, model: &str, line: &str) -> Result<Option<PullProgress>, String> {
        let Ok(value) = serde_json::from_str::<Value>(line) else { return Ok(None) };
        if let Some(error) = value.get("error").and_then(Value::as_str) {
            return Err(tr(Msg::LocalOllamaError(error)));
        }
        let status = value.get("status").and_then(Value::as_str).unwrap_or("");
        if let Some(digest) = value.get("digest").and_then(Value::as_str) {
            let total = value.get("total").and_then(Value::as_u64).unwrap_or(0);
            let completed = value.get("completed").and_then(Value::as_u64);
            let entry = self.parts.entry(digest.to_string()).or_insert((0, total));
            entry.1 = total.max(entry.1);
            if let Some(completed) = completed {
                entry.0 = completed.min(entry.1);
            }
        }
        let stage = if status.starts_with("pulling manifest") {
            "starting"
        } else if status.starts_with("pulling") {
            "downloading"
        } else if status.starts_with("verifying") {
            "verifying"
        } else if status == "success" {
            "done"
        } else {
            "finishing"
        };
        let (completed, total) = self.parts.values().fold((0, 0), |(c, t), (pc, pt)| (c + pc, t + pt));
        Ok(Some(PullProgress { model: model.to_string(), stage, completed, total }))
    }
}

/// Downloads `name`, reporting progress, until done, failed or `cancel` is
/// set. Blocking. Ollama keeps what it got: a download started again later
/// picks up where this one stopped.
pub fn pull(
    host: &str,
    name: &str,
    cancel: &AtomicBool,
    mut report: impl FnMut(&PullProgress),
) -> Result<(), String> {
    let name = checked(name)?;
    // No overall timeout: a big model takes as long as it takes. A stall
    // still ends it (no byte for this long).
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(300))
        .build();
    let response = agent
        .post(&url(host, "/api/pull"))
        .set("Content-Type", "application/json")
        .send_string(&json!({ "model": name, "stream": true }).to_string())
        .map_err(failure)?;
    let mut tracker = PullTracker::default();
    let mut done = false;
    for line in BufReader::new(response.into_reader()).lines() {
        if cancel.load(Ordering::Relaxed) {
            // Dropping the stream closes the connection, which stops Ollama.
            return Err(tr(Msg::LocalPullCancelled));
        }
        let line = line.map_err(|err| tr(Msg::LocalOllamaUnreachable(&err.to_string())))?;
        if let Some(progress) = tracker.line(name, &line)? {
            done = progress.stage == "done";
            report(&progress);
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(tr(Msg::LocalPullCancelled));
    }
    if !done {
        return Err(tr(Msg::LocalPullIncomplete));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_names_round_trip() {
        assert_eq!(variant_name("qwen3:4b", 32768), "qwen3:4b-ctx32k");
        assert_eq!(variant_name("granite4", 16384), "granite4:latest-ctx16k");
        assert_eq!(parse_variant("qwen3:4b-ctx32k"), Some(("qwen3:4b".into(), 32768)));
        assert_eq!(parse_variant("qwen3:4b"), None);
        assert_eq!(parse_variant("foo-ctx32k"), None);
        assert_eq!(parse_variant("qwen3:4b-ctxk"), None);
    }

    #[test]
    fn names_are_checked() {
        assert!(is_valid_name("qwen3.5:4b"));
        assert!(is_valid_name("hf.co/bartowski/Qwen3-4B-GGUF:Q4_K_M"));
        assert!(!is_valid_name(""));
        assert!(!is_valid_name("-rf"));
        assert!(!is_valid_name("a b"));
        assert!(!is_valid_name("../x"));
        assert!(!is_valid_name("x;rm"));
    }

    #[test]
    fn tags_are_parsed() {
        let entry = json!({
            "name": "qwen3:4b-ctx32k", "size": 2497293575u64,
            "details": { "parent_model": "qwen3:4b", "family": "qwen3", "parameter_size": "4.0B",
                         "quantization_level": "Q4_K_M", "context_length": 262144 },
            "capabilities": ["completion", "tools", "thinking"]
        });
        let model = parse_model(&entry).unwrap();
        assert_eq!(model.name, "qwen3:4b-ctx32k");
        assert!(model.tools);
        assert_eq!(model.variant_of.as_deref(), Some("qwen3:4b"));
        assert_eq!(model.context, Some(32768));
        assert_eq!(model.max_context, Some(262144));
        assert_eq!(model.quantization, "Q4_K_M");
    }

    #[test]
    fn pull_progress_adds_up_the_parts() {
        let mut tracker = PullTracker::default();
        let first = tracker.line("m", r#"{"status":"pulling manifest"}"#).unwrap().unwrap();
        assert_eq!(first.stage, "starting");
        tracker.line("m", r#"{"status":"pulling a","digest":"sha256:a","total":100}"#).unwrap();
        tracker.line("m", r#"{"status":"pulling b","digest":"sha256:b","total":50,"completed":50}"#).unwrap();
        let p = tracker.line("m", r#"{"status":"pulling a","digest":"sha256:a","total":100,"completed":40}"#).unwrap().unwrap();
        assert_eq!((p.stage, p.completed, p.total), ("downloading", 90, 150));
        let done = tracker.line("m", r#"{"status":"success"}"#).unwrap().unwrap();
        assert_eq!(done.stage, "done");
        assert!(tracker.line("m", r#"{"error":"pull model manifest: file does not exist"}"#).is_err());
        assert_eq!(tracker.line("m", "not json").unwrap(), None);
    }
}
