//! Models that run on the user's own machine, through Ollama: finding and
//! installing it, the models it has, downloading more, where they're kept,
//! and what the computer can run. OpenCode is the agent that uses them
//! (opencode_config.rs); Ollama itself only answers prompts.
//!
//! Termo talks to Ollama over its HTTP API (`/api/*` on `ollama_host`), not
//! through its CLI: the answers are JSON and a download reports progress.

pub mod catalog;
pub mod hardware;
pub mod install;
pub mod models_dir;
pub mod ollama;
pub mod opencode_config;

use std::sync::RwLock;

use serde::Serialize;

/// Where Ollama listens unless the user says otherwise.
pub const DEFAULT_HOST: &str = "http://localhost:11434";

/// The context agents need: OpenCode's own instructions take ~11k tokens
/// before the task, and Ollama may start a model with as little as 4k.
pub const AGENT_CONTEXT: u32 = 32_768;

fn host_slot() -> &'static RwLock<String> {
    static HOST: RwLock<String> = RwLock::new(String::new());
    &HOST
}

/// The Ollama Termo talks to: the configured one, or the local default.
pub fn host() -> String {
    let host = host_slot().read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    if host.is_empty() {
        DEFAULT_HOST.to_string()
    } else {
        host
    }
}

/// Whether that Ollama is this computer's own: the one Termo can install,
/// start and move the models of.
pub fn host_is_local() -> bool {
    is_local_host(&host())
}

pub fn is_local_host(host: &str) -> bool {
    let rest = host.trim().trim_start_matches("http://").trim_start_matches("https://");
    let name = rest.split([':', '/']).next().unwrap_or("");
    matches!(name, "localhost" | "127.0.0.1" | "::1" | "[::1]" | "0.0.0.0" | "")
}

/// A host as typed, made into a base URL: scheme added, no trailing slash.
pub fn normalize_host(host: &str) -> String {
    let host = host.trim().trim_end_matches('/');
    if host.is_empty() {
        return String::new();
    }
    if host.starts_with("http://") || host.starts_with("https://") {
        host.to_string()
    } else {
        format!("http://{host}")
    }
}

/// Bytes as the messages write them: "12.3 GB".
pub fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
}

fn program_dir_slot() -> &'static RwLock<String> {
    static DIR: RwLock<String> = RwLock::new(String::new());
    &DIR
}

/// The folder the user installed Ollama into from Termo, if any.
pub fn program_dir() -> Option<std::path::PathBuf> {
    let dir = program_dir_slot().read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    (!dir.is_empty()).then(|| std::path::PathBuf::from(dir))
}

/// Called at startup and whenever the config is saved.
pub fn apply(config: &crate::config::schema::AppConfig) {
    *program_dir_slot().write().unwrap_or_else(|poisoned| poisoned.into_inner()) = config.ollama_dir.trim().to_string();
    models_dir::set_configured(&config.ollama_models_dir);
    crate::agents::local_slots::set_limit(config.local_max_concurrent);
    let host = normalize_host(&config.ollama_host);
    let changed = {
        let mut slot = host_slot().write().unwrap_or_else(|poisoned| poisoned.into_inner());
        let changed = *slot != host;
        *slot = host;
        changed
    };
    if changed {
        // OpenCode's config names the host: keep it in step.
        std::thread::spawn(opencode_config::refresh);
    }
}

/// What every console Termo opens gets, so OpenCode inside it knows the
/// local models (`OPENCODE_CONFIG`) and its Termo plugin can report back to
/// the tab (`TERMO_EXE`, see pty/agent_hooks.rs).
pub fn console_env() -> Vec<(&'static str, String)> {
    let mut env = Vec::new();
    if let Some(path) = opencode_config::path() {
        env.push(("OPENCODE_CONFIG", path.display().to_string()));
    }
    if let Ok(exe) = std::env::current_exe() {
        env.push(("TERMO_EXE", exe.display().to_string()));
    }
    env
}

/// What the Local models section shows at the top.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LocalStatus {
    /// Ollama's program, when this computer has it.
    pub program: Option<String>,
    /// It answers at `host`.
    pub running: bool,
    pub version: Option<String>,
    pub host: String,
    /// Whether `host` is this computer (installing, starting and moving
    /// models only make sense then).
    pub local: bool,
    /// Where the models are kept, when Termo can tell.
    pub models_dir: Option<String>,
    /// The disk space the models take there, in bytes.
    pub models_bytes: u64,
}

pub fn status() -> LocalStatus {
    let host = host();
    let version = ollama::version(&host);
    let local = is_local_host(&host);
    let models_dir = if local { Some(models_dir::current().display().to_string()) } else { None };
    let models_bytes = models_dir.as_deref().map(|dir| models_dir::size_of(std::path::Path::new(dir))).unwrap_or(0);
    LocalStatus {
        program: install::find().map(|path| path.display().to_string()),
        running: version.is_some(),
        version,
        host,
        local,
        models_dir,
        models_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_hosts_are_recognised() {
        assert!(is_local_host("http://localhost:11434"));
        assert!(is_local_host("http://127.0.0.1:11434/"));
        assert!(is_local_host("localhost"));
        assert!(!is_local_host("http://torre:11434"));
        assert!(!is_local_host("http://100.64.0.3:11434"));
    }

    #[test]
    fn hosts_are_normalized() {
        assert_eq!(normalize_host("torre:11434/"), "http://torre:11434");
        assert_eq!(normalize_host(" https://x.ts.net "), "https://x.ts.net");
        assert_eq!(normalize_host(""), "");
    }
}
