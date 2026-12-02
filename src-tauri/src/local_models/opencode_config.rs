//! What OpenCode needs to know to use Ollama's models: a provider pointing
//! at Ollama's OpenAI-compatible endpoint, listing the models that can use
//! tools.
//!
//! It's a file of Termo's own, handed to OpenCode through `OPENCODE_CONFIG`
//! in every console Termo opens and every agent run: OpenCode merges it
//! with the user's config (verified with 1.19), so the user's own
//! `opencode.json(c)` — comments and all — is never touched.

use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use super::ollama::LocalModel;

static PATH: OnceLock<PathBuf> = OnceLock::new();

/// Where the file lives: in Termo's config folder. Called once at startup.
pub fn init(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Ok(dir) = app.path().app_config_dir() {
        let _ = PATH.set(dir.join("opencode").join("termo.json"));
    }
    std::thread::spawn(refresh);
}

/// Where the file lives, for the agents' own process (agents/host), which
/// has no app handle to ask.
pub fn set_path(path: PathBuf) {
    let _ = PATH.set(path);
}

/// The file, when it exists: what `OPENCODE_CONFIG` points at.
pub fn path() -> Option<PathBuf> {
    PATH.get().filter(|path| path.is_file()).cloned()
}

/// The provider's id, as models are named to OpenCode: `ollama/qwen3:4b`.
pub const PROVIDER: &str = "ollama";

/// How a model reads in OpenCode's list: "qwen3:4b · 32k".
fn label(model: &LocalModel) -> String {
    match (&model.variant_of, model.context) {
        (Some(base), Some(context)) => format!("{base} · {}k", context / 1024),
        _ => model.name.clone(),
    }
}

/// The config: the provider, with the models an agent can use — the ones
/// that take tools and were prepared with a context of their own. A model
/// as downloaded runs with Ollama's default context (4k on a small card),
/// which OpenCode's instructions alone overflow; listing it with the
/// model's maximum would make OpenCode count on room that isn't there.
pub fn config(host: &str, models: &[LocalModel]) -> Value {
    let mut listed = Map::new();
    for model in models.iter().filter(|model| model.tools) {
        let Some(context) = model.context.map(u64::from) else { continue };
        let entry = json!({
            "name": label(model),
            "tool_call": true,
            "limit": { "context": context, "output": 8192.min(context / 2) },
        });
        listed.insert(model.name.clone(), entry);
    }
    json!({
        "$schema": "https://opencode.ai/config.json",
        "provider": {
            PROVIDER: {
                "npm": "@ai-sdk/openai-compatible",
                "name": "Ollama",
                "options": { "baseURL": format!("{}/v1", host.trim_end_matches('/')) },
                "models": listed,
            }
        }
    })
}

/// Rewrites the file from what Ollama has now. When Ollama doesn't answer,
/// the models listed last time stay (only the address follows the config).
pub fn refresh() {
    let Some(path) = PATH.get() else { return };
    let host = super::host();
    let models = match super::ollama::models(&host) {
        Ok(models) => models,
        Err(_) => previous_models(path),
    };
    let text = serde_json::to_string_pretty(&config(&host, &models)).unwrap_or_default();
    if std::fs::read_to_string(path).ok().as_deref() == Some(text.as_str()) {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = crate::commands::download::write_atomically(path, text.as_bytes());
}

fn previous_models(path: &std::path::Path) -> Vec<LocalModel> {
    let Some(value) = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
        return Vec::new();
    };
    value
        .pointer(&format!("/provider/{PROVIDER}/models"))
        .and_then(Value::as_object)
        .map(|models| {
            models
                .iter()
                .map(|(name, entry)| {
                    let (variant_of, context) = match super::ollama::parse_variant(name) {
                        Some((base, context)) => (Some(base), Some(context)),
                        None => (None, None),
                    };
                    LocalModel {
                        name: name.clone(),
                        size: 0,
                        parameter_size: String::new(),
                        quantization: String::new(),
                        family: String::new(),
                        max_context: entry.pointer("/limit/context").and_then(Value::as_u64),
                        tools: true,
                        variant_of,
                        context,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(name: &str, tools: bool) -> LocalModel {
        let (variant_of, context) = match super::super::ollama::parse_variant(name) {
            Some((base, context)) => (Some(base), Some(context)),
            None => (None, None),
        };
        LocalModel {
            name: name.into(),
            size: 1,
            parameter_size: "4B".into(),
            quantization: "Q4".into(),
            family: "qwen3".into(),
            max_context: Some(262144),
            tools,
            variant_of,
            context,
        }
    }

    #[test]
    fn only_models_with_tools_are_listed() {
        let value = config(
            "http://localhost:11434/",
            &[model("qwen3:4b-ctx32k", true), model("qwen3:4b", true), model("llava:7b-ctx32k", false)],
        );
        let provider = &value["provider"]["ollama"];
        assert_eq!(provider["options"]["baseURL"], "http://localhost:11434/v1");
        let models = provider["models"].as_object().unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models["qwen3:4b-ctx32k"]["name"], "qwen3:4b · 32k");
        assert_eq!(models["qwen3:4b-ctx32k"]["limit"]["context"], 32768);
    }
}
