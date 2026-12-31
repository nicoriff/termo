//! Installing an agent's CLI for the user, from Preferences or the setup:
//! `npm install -g <package>`, the one way all five ship on every platform.
//!
//! Into npm's own global folder unless another is chosen. A CLI installed
//! elsewhere is on nobody's PATH, so that folder is remembered (AppConfig's
//! `agent_install_dirs`): Termo looks there too (bin_search's extra folders),
//! and the consoles it opens get it on theirs (pty/session.rs). Outside
//! Termo it's the user's to add.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use serde::Serialize;
use tauri::Emitter;

use crate::i18n::{tr, Msg};
use crate::pty::bin_search;

use super::agent_cli;
use super::model::AgentTarget;

/// The event each step and each line of npm's output goes out on.
const EVENT: &str = "agent-cli-install";

/// Antigravity CLI isn't on npm: Google's own script downloads the binary,
/// checks it against the published hash and puts it in the user's folder.
/// The command as its install guide gives it, for each platform's shell.
pub const ANTIGRAVITY_COMMAND: &str = if cfg!(windows) {
    "irm https://antigravity.google/cli/install.ps1 | iex"
} else {
    "curl -fsSL https://antigravity.google/cli/install.sh | bash"
};

/// The command line that installs an agent from its vendor's script; None
/// for the ones that come from npm.
fn script(target: AgentTarget) -> Option<&'static str> {
    (target == AgentTarget::Antigravity).then_some(ANTIGRAVITY_COMMAND)
}

/// `script`, ready to run. A download that fails has to fail the install,
/// not hand an empty script to the shell.
fn script_command(script: &str) -> Command {
    if cfg!(windows) {
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"]);
        cmd.arg(format!("$ErrorActionPreference = 'Stop'; {script}"));
        cmd
    } else {
        let mut cmd = Command::new("bash");
        cmd.arg("-c").arg(format!("set -o pipefail; {script}"));
        cmd
    }
}

/// Where that script leaves the binary.
fn script_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|local| PathBuf::from(local).join("agy").join("bin"))
    } else {
        dirs::home_dir().map(|home| home.join(".local").join("bin"))
    }
}

/// Each agent's package on npm, as its own install guide names it.
pub fn package(target: AgentTarget) -> &'static str {
    match target {
        // See `script`.
        AgentTarget::Antigravity => "",
        AgentTarget::Claude => "@anthropic-ai/claude-code",
        AgentTarget::Codex => "@openai/codex",
        AgentTarget::Gemini => "@google/gemini-cli",
        AgentTarget::Copilot => "@github/copilot",
        AgentTarget::Grok => "@xai-official/grok",
        // Unscoped: the name its own install guide gives.
        AgentTarget::OpenCode => "opencode-ai",
    }
}

/// What the install dialog shows before anything runs.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InstallInfo {
    /// npm itself, or None when Node.js isn't installed.
    pub npm: Option<String>,
    /// npm's global folder: where a package goes unless told otherwise.
    pub default_dir: Option<String>,
    /// The user's own folder, when npm's global one takes administrator
    /// rights to write to (see `user_dir`).
    pub user_dir: Option<String>,
    pub package: String,
    /// The vendor's own install command, for an agent that isn't on npm:
    /// neither npm nor a folder to choose matters then.
    pub script: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    /// The CLI's executable, as Termo now finds it.
    pub path: String,
    /// The folder it went to when not npm's own, to remember.
    pub dir: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress<'a> {
    tool: &'a str,
    /// "checking", "installing" or "verifying".
    stage: &'a str,
    /// A line npm printed, when this is one.
    line: Option<&'a str>,
}

fn npm() -> Option<PathBuf> {
    bin_search::find_binary("npm")
}

/// The Node.js on the PATH, as it names itself ("v24.21.0"), or None when
/// there's none. Globally installed packages belong to the one that
/// installed them, so a change here is what leaves the agents behind.
pub fn node_version() -> Option<String> {
    let node = bin_search::find_binary("node")?;
    let version = agent_cli::run(&node, &["--version"]).ok()?;
    let version = version.trim();
    (!version.is_empty() && version.len() <= 40).then(|| version.to_string())
}

pub fn info(target: AgentTarget) -> InstallInfo {
    if let Some(script) = script(target) {
        return InstallInfo {
            npm: None,
            default_dir: script_dir().map(|dir| dir.display().to_string()),
            user_dir: None,
            package: String::new(),
            script: Some(script.into()),
        };
    }
    let npm = npm();
    let default_dir = npm.as_deref().and_then(global_dir);
    let user_dir = default_dir.as_deref().and_then(|dir| user_dir(Path::new(dir))).map(|dir| dir.display().to_string());
    InstallInfo {
        npm: npm.map(|path| path.display().to_string()),
        default_dir,
        user_dir,
        package: package(target).into(),
        script: None,
    }
}

/// npm's global folder (`npm config get prefix`).
fn global_dir(npm: &Path) -> Option<String> {
    agent_cli::run(&npm.to_path_buf(), &["config", "get", "prefix"])
        .ok()
        .map(|output| output.trim().to_string())
        .filter(|dir| !dir.is_empty())
}

/// Where to install instead of npm's global folder `global`, when that one
/// takes administrator rights: on Linux it's `/usr` with the distribution's
/// Node.js, and `npm install -g` there fails for want of permission.
///
/// Not with sudo: npm advises against it, its install scripts would run as
/// root, and what it leaves is root's, so the agents couldn't update
/// themselves afterwards. `~/.local` instead, whose `bin` most distributions
/// already have on PATH. None on Windows, and whenever `global` can be
/// written to.
fn user_dir(global: &Path) -> Option<PathBuf> {
    if cfg!(windows) || can_write(&global.join("lib").join("node_modules")) {
        return None;
    }
    Some(dirs::home_dir()?.join(".local"))
}

/// Whether a file can be made in `dir`, or in the nearest folder above it
/// that exists (npm creates the rest).
fn can_write(dir: &Path) -> bool {
    let Some(existing) = dir.ancestors().find(|dir| dir.is_dir()) else {
        return false;
    };
    let probe = existing.join(format!(".termo-write-check-{}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Where a package installed globally under `dir` leaves its commands: the
/// folder itself on Windows, its `bin` elsewhere.
pub fn bin_dirs(dir: &Path) -> [PathBuf; 2] {
    [dir.to_path_buf(), dir.join("bin")]
}

/// The folders the user's own installs went to, for bin_search and for the
/// consoles' PATH. Called at startup and whenever the config is saved.
pub fn apply(dirs: &BTreeMap<String, String>) {
    let mut extra: Vec<PathBuf> = Vec::new();
    for dir in dirs.values().map(|dir| dir.trim()).filter(|dir| !dir.is_empty()) {
        for bin in bin_dirs(Path::new(dir)) {
            if !extra.contains(&bin) {
                extra.push(bin);
            }
        }
    }
    bin_search::set_extra_dirs(extra);
}

/// The install under way, so it can be cancelled. One at a time.
fn running() -> &'static Mutex<Option<Child>> {
    static RUNNING: Mutex<Option<Child>> = Mutex::new(None);
    &RUNNING
}

/// Whether the one under way was cancelled, to say so instead of "failed".
static CANCELLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn cancel() {
    CANCELLED.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(child) = running().lock().unwrap().as_mut() {
        crate::agents::runner::kill_tree(child);
    }
}

/// The folder as a path npm can be handed: absolute, and there (created if
/// need be).
fn checked_dir(dir: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(dir.trim());
    if !path.is_absolute() || std::fs::create_dir_all(&path).is_err() || !path.is_dir() {
        return Err(tr(Msg::AgentInstallBadFolder(dir.trim())));
    }
    Ok(path)
}

/// `npm install -g` for `target`, and the folder it goes to when that isn't
/// npm's own.
fn npm_command(target: AgentTarget, dir: Option<&str>) -> Result<(Command, Option<PathBuf>), String> {
    let npm = npm().ok_or_else(|| tr(Msg::NpmNotFound))?;
    // npm's own folder, unless it takes administrator rights: then the
    // user's (see `user_dir`), which is also what the dialog offered.
    let dir = match dir {
        Some(dir) => Some(dir.to_string()),
        None => global_dir(&npm).and_then(|global| user_dir(Path::new(&global))).map(|dir| dir.display().to_string()),
    };
    let dir = dir.as_deref().map(checked_dir).transpose()?;
    let mut cmd = Command::new(&npm);
    cmd.args(["install", "-g", "--no-fund", "--no-audit", "--loglevel", "http"]);
    if let Some(dir) = &dir {
        cmd.arg("--prefix").arg(dir);
    }
    cmd.arg(package(target));
    Ok((cmd, dir))
}

/// Installs `target`'s CLI, into `dir` when one is given, reporting each step
/// and each line npm prints. Blocking: run it off the main thread.
pub fn install(app: &tauri::AppHandle, target: AgentTarget, dir: Option<&str>) -> Result<Installed, String> {
    let tool = target.id();
    let report = |stage: &str, line: Option<&str>| {
        let _ = app.emit(EVENT, Progress { tool, stage, line });
    };
    report("checking", None);
    let (mut cmd, dir) = match script(target) {
        Some(script) => (script_command(script), script_dir()),
        None => npm_command(target, dir)?,
    };

    let mut slot = running().lock().unwrap();
    if slot.is_some() {
        return Err(tr(Msg::AgentInstallBusy));
    }
    CANCELLED.store(false, std::sync::atomic::Ordering::Relaxed);
    cmd
        // Nothing to answer: a question gets EOF instead of hanging.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NO_COLOR", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own group, so cancelling ends what it started too.
        cmd.process_group(0);
    }
    report("installing", None);
    let mut child = cmd.spawn().map_err(|err| tr(Msg::AgentInstallFailed(&err.to_string())))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    *slot = Some(child);
    drop(slot);

    // npm's progress goes to stderr; what it installed, to stdout. The last
    // lines of either explain a failure.
    let tail = std::sync::Arc::new(Mutex::new(Vec::<String>::new()));
    let pump = |stream: Option<Box<dyn std::io::Read + Send>>| {
        let (app, tail) = (app.clone(), tail.clone());
        std::thread::spawn(move || {
            let Some(stream) = stream else { return };
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let line = line.trim_end();
                if line.is_empty() {
                    continue;
                }
                let _ = app.emit(EVENT, Progress { tool, stage: "installing", line: Some(line) });
                let mut tail = tail.lock().unwrap();
                tail.push(line.to_string());
                if tail.len() > 12 {
                    tail.remove(0);
                }
            }
        })
    };
    let readers = [
        pump(stdout.map(|out| Box::new(out) as Box<dyn std::io::Read + Send>)),
        pump(stderr.map(|err| Box::new(err) as Box<dyn std::io::Read + Send>)),
    ];
    for reader in readers {
        let _ = reader.join();
    }
    // The pipes closed: it's over, or about to be.
    let status = running().lock().unwrap().take().and_then(|mut child| child.wait().ok());
    if CANCELLED.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(tr(Msg::AgentInstallCancelled));
    }
    if !status.is_some_and(|status| status.success()) {
        // What npm said last, without the request log around it.
        let said: Vec<String> =
            tail.lock().unwrap().iter().filter(|line| !line.starts_with("npm http")).cloned().collect();
        let detail = if said.is_empty() { tool.to_string() } else { said.join("\n") };
        // A folder the user can't write to: say what to do about it.
        if said.iter().any(|line| line.contains("EACCES") || line.contains("EPERM")) {
            return Err(tr(Msg::AgentInstallNoPermission(&detail)));
        }
        return Err(tr(Msg::AgentInstallFailed(&detail)));
    }

    report("verifying", None);
    // Found from now on, before the config that remembers the folder is saved.
    if let Some(dir) = &dir {
        let mut extra = bin_search::extra_dirs();
        for bin in bin_dirs(dir) {
            if !extra.contains(&bin) {
                extra.push(bin);
            }
        }
        bin_search::set_extra_dirs(extra);
    }
    let path = agent_cli::locate(target, None).ok_or_else(|| tr(Msg::AgentInstalledNotFound(tool)))?;
    Ok(Installed { path: path.display().to_string(), dir: dir.map(|dir| dir.display().to_string()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_agent_has_a_package() {
        for target in [
            AgentTarget::Claude,
            AgentTarget::Codex,
            AgentTarget::Gemini,
            AgentTarget::Copilot,
            AgentTarget::Grok,
            AgentTarget::OpenCode,
        ] {
            let name = package(target);
            assert!(agent_cli::is_valid_component_name(name), "{name}");
        }
        // The vendors' own scopes, where they publish under one.
        assert!(package(AgentTarget::Claude).starts_with("@anthropic-ai/"));
    }

    #[test]
    fn a_folder_to_install_into_must_be_absolute() {
        assert!(checked_dir("relative/folder").is_err());
        assert!(checked_dir("").is_err());
        let dir = std::env::temp_dir().join(format!("termo-install-{}", uuid::Uuid::new_v4())).join("nested");
        let checked = checked_dir(&dir.display().to_string()).unwrap();
        assert!(checked.is_dir());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn a_folder_that_cant_be_written_to_is_told_apart() {
        let dir = std::env::temp_dir().join(format!("termo-install-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        // npm creates lib/node_modules itself: the folder above it decides.
        assert!(can_write(&dir.join("lib").join("node_modules")));
        assert!(user_dir(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With the distribution's Node.js, npm's global folder is root's.
    #[cfg(unix)]
    #[test]
    fn a_global_folder_of_roots_sends_the_install_to_the_users() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("termo-install-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root can write anywhere: nothing to tell apart there.
        if !can_write(&dir) {
            assert_eq!(user_dir(&dir), dirs::home_dir().map(|home| home.join(".local")));
        }
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_users_folders_are_searched_once_each() {
        let dirs: BTreeMap<String, String> =
            [("grok".to_string(), "/opt/agents".to_string()), ("codex".to_string(), "/opt/agents".to_string()), ("claude".to_string(), " ".to_string())].into();
        apply(&dirs);
        assert_eq!(bin_search::extra_dirs(), [PathBuf::from("/opt/agents"), PathBuf::from("/opt/agents/bin")]);
        apply(&BTreeMap::new());
        assert!(bin_search::extra_dirs().is_empty());
    }
}
