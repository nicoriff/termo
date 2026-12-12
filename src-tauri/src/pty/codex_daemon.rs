//! Keeps a Codex in a Termo console off Codex's shared background server.
//!
//! Since 0.162 Codex can run its turns in an app-server daemon shared by
//! every Codex the user starts, and its TUI joins one already running. The
//! daemon runs the hooks, with its own environment: the one of the console
//! whose Codex started it. So every Codex reported to that console (its
//! TERMO_SESSION_ID), and the others heard nothing — no status, no plan
//! usage, no notice when they were done. A Codex Termo starts gets
//! `--no-daemon`, which runs it in its own process, with its console's
//! environment.

use std::path::PathBuf;

/// Codex's flag for running without the shared server. It goes before any
/// subcommand (`codex --no-daemon resume …`), which every one accepts.
pub const NO_DAEMON: &str = "--no-daemon";

/// Where Codex keeps its own state: `$CODEX_HOME`, or `~/.codex` when unset.
pub fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".codex")))
}

/// `--no-daemon`, when this Codex has a background server it could join.
/// Codex installs the server under its home the first time it starts it,
/// so without that folder there's none to keep off — and a Codex from
/// before servers existed, which would refuse the flag, never made one.
pub fn opt_out() -> Option<&'static str> {
    let home = codex_home()?;
    has_daemon(&home).then_some(NO_DAEMON)
}

fn has_daemon(home: &std::path::Path) -> bool {
    home.join("packages").join("app-server-daemon").is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_codex_that_installed_its_server_gets_the_flag() {
        let home = std::env::temp_dir().join(format!("termo-codex-daemon-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&home).unwrap();
        assert!(!has_daemon(&home));
        std::fs::create_dir_all(home.join("packages").join("app-server-daemon")).unwrap();
        assert!(has_daemon(&home));
        let _ = std::fs::remove_dir_all(&home);
    }
}
