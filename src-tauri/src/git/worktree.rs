//! Worktrees: a branch of the repository checked out in a folder of its own,
//! so an agent can work there while the main folder (and every other agent)
//! is left alone. Two users of this:
//!
//! - The kanban, in worktree mode, which keeps its folders in its own data
//!   (see agents/kanban/worktree.rs) and only needs `create`, `remove` and
//!   `merge`.
//! - Agent tabs opened "in a worktree" (see commands/worktree_commands.rs):
//!   the folder goes beside the repository, in `<repo>.worktrees/<task>`, on
//!   a branch `termo/wt/<task>`, and what it was made from is kept in the
//!   repository's own config (`branch.<branch>.termobase`), so the list
//!   survives restarts without any state of Termo's.
//!
//! These are actions the user asked for, so git runs the way a console would
//! (see git/mod.rs), hooks and all. Reads go through `git::read`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{brings_filters, git_command, is_branch_name, no_window, read, read_line};
use crate::i18n::{tr, Msg};

/// Branches of agent tabs' worktrees start with this.
pub const BRANCH_PREFIX: &str = "termo/wt/";
/// The kanban's own, which the kanban manages and the list leaves out.
const KANBAN_PREFIX: &str = "termo/kanban/";
/// Where a repository's preparation is remembered, relative to its root.
pub const SETUP_FILE: &str = ".termo/worktree.json";
/// How long a preparation command may take.
const SETUP_TIMEOUT: Duration = Duration::from_secs(20 * 60);
/// How much of what it printed comes back when it fails.
const OUTPUT_TAIL: usize = 4000;

// ---- Running git

pub(crate) fn run(repo: &Path, args: &[&str]) -> Result<String, String> {
    let output = git_command(repo)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| err.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let said = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let said = if said.is_empty() { String::from_utf8_lossy(&output.stdout).trim().to_string() } else { said };
        Err(if said.is_empty() { format!("git {}", args.join(" ")) } else { said })
    }
}

/// A branch name typed or saved somewhere, safe to hand to git: never an
/// option. Empty means "the current one".
fn safe_branch(name: &str) -> bool {
    let name = name.trim();
    !name.starts_with('-') && !name.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub(crate) fn branch_exists(repo: &Path, branch: &str) -> bool {
    run(repo, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok()
}

pub fn current_branch(repo: &Path) -> Option<String> {
    read_line(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).filter(|branch| branch != "HEAD")
}

/// Checks out `branch` in `folder`: a new branch from `base` (the current
/// one when empty), or the branch as it was when it's there already — a
/// task that comes back keeps its work.
pub fn create(repo: &Path, folder: &Path, branch: &str, base: &str) -> Result<(), String> {
    if folder.join(".git").exists() {
        return Ok(());
    }
    // Saved by an older build, or by hand: never as an option to git.
    if !safe_branch(branch) || !safe_branch(base) {
        return Err(tr(Msg::KanbanBadBranch));
    }
    if let Some(parent) = folder.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    // A folder left by a worktree git forgot about.
    let _ = run(repo, &["worktree", "prune"]);
    let folder_text = folder.to_string_lossy();
    if branch_exists(repo, branch) {
        run(repo, &["worktree", "add", &folder_text, branch]).map(|_| ())
    } else {
        let base = if base.trim().is_empty() { "HEAD" } else { base.trim() };
        run(repo, &["worktree", "add", "-b", branch, &folder_text, base]).map(|_| ())
    }
}

/// Takes the worktree away, and the branch with it when `drop_branch`.
pub fn remove(repo: &Path, folder: &Path, branch: &str, drop_branch: bool) {
    if folder.exists() {
        let _ = run(repo, &["worktree", "remove", "--force", &folder.to_string_lossy()]);
        let _ = std::fs::remove_dir_all(folder);
    }
    let _ = run(repo, &["worktree", "prune"]);
    if drop_branch && !branch.is_empty() {
        let _ = run(repo, &["branch", "-D", branch]);
    }
}

/// Merges `branch` into `base` in the repository's main folder, which has
/// to be on that branch. A merge that conflicts is undone: the folder is
/// left as it was and the error says why.
pub fn merge(repo: &Path, branch: &str, base: &str, message: &str) -> Result<(), String> {
    if !safe_branch(branch) || !safe_branch(base) {
        return Err(tr(Msg::KanbanBadBranch));
    }
    let current = current_branch(repo).unwrap_or_default();
    let base = if base.trim().is_empty() { current.as_str() } else { base.trim() };
    if current != base {
        return Err(tr(Msg::WorktreeMainOnOtherBranch(if current.is_empty() { "HEAD" } else { current.as_str() }, base)));
    }
    match run(repo, &["merge", "--no-ff", "-m", message, branch]) {
        Ok(_) => Ok(()),
        Err(error) => {
            let _ = run(repo, &["merge", "--abort"]);
            Err(error)
        }
    }
}

// ---- The repository's worktrees

/// One entry of `git worktree list --porcelain`.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub path: PathBuf,
    /// None on a detached HEAD.
    pub branch: Option<String>,
    pub main: bool,
}

/// Git prints forward slashes everywhere; the rest of Termo compares the
/// platform's own paths.
fn native(path: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.replace('/', "\\"))
    } else {
        PathBuf::from(path)
    }
}

pub fn parse_list(porcelain: &str) -> Vec<Listed> {
    let mut list = Vec::new();
    for block in porcelain.split("\n\n") {
        let mut path = None;
        let mut branch = None;
        let mut bare = false;
        for line in block.lines() {
            if let Some(rest) = line.strip_prefix("worktree ") {
                path = Some(native(rest.trim()));
            } else if let Some(rest) = line.strip_prefix("branch ") {
                branch = Some(rest.trim().trim_start_matches("refs/heads/").to_string());
            } else if line.trim() == "bare" {
                bare = true;
            }
        }
        if let Some(path) = path {
            let main = list.is_empty();
            if !bare {
                list.push(Listed { path, branch, main });
            } else if main {
                // A bare repository has no folder of its own to merge in.
                return Vec::new();
            }
        }
    }
    list
}

pub fn list(any: &Path) -> Vec<Listed> {
    read(any, &["worktree", "list", "--porcelain"]).map(|out| parse_list(&out)).unwrap_or_default()
}

/// Whether two paths are the same folder, as the platform compares them.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |path: &Path| {
        let text = path.to_string_lossy().replace('\\', "/");
        let text = text.trim_end_matches('/').to_string();
        if cfg!(windows) || cfg!(target_os = "macos") {
            text.to_lowercase()
        } else {
            text
        }
    };
    norm(a) == norm(b)
}

/// The repository's main folder (the one with `.git` itself), from any of
/// its worktrees or any folder inside one.
pub fn main_root(any: &Path) -> Option<PathBuf> {
    let root = super::repo_root(any)?;
    list(&root).into_iter().find(|entry| entry.main).map(|entry| entry.path)
}

/// `folder` when it's one of the repository's linked worktrees (never the
/// main folder): what every action on one checks before touching anything.
pub fn linked(folder: &Path) -> Option<(PathBuf, Listed)> {
    let root = super::repo_root(folder)?;
    let all = list(&root);
    let main = all.iter().find(|entry| entry.main)?.path.clone();
    let entry = all.into_iter().find(|entry| !entry.main && same_path(&entry.path, folder))?;
    Some((main, entry))
}

// ---- What a worktree remembers, in the repository's config

fn config_key(branch: &str, name: &str) -> String {
    format!("branch.{branch}.{name}")
}

fn get_config(main: &Path, branch: &str, name: &str) -> Option<String> {
    read_line(main, &["config", "--local", "--get", &config_key(branch, name)])
}

fn set_config(main: &Path, branch: &str, name: &str, value: &str) {
    if !value.is_empty() {
        let _ = run(main, &["config", "--local", &config_key(branch, name), value]);
    }
}

/// The branch a worktree was made from: what's saved, else what the main
/// folder is on.
fn base_of(main: &Path, branch: &str) -> String {
    get_config(main, branch, "termobase").filter(|base| safe_branch(base)).or_else(|| current_branch(main)).unwrap_or_default()
}

// ---- Creating one for an agent tab

/// A task's name, as the frontend turned it into part of a branch name:
/// lowercase letters, digits and dashes.
pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 60
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Where a repository's worktrees go: beside it, never inside it, so they
/// don't show up in its explorer or its `git status`.
pub fn worktrees_dir(main: &Path) -> Option<PathBuf> {
    let name = main.file_name()?.to_string_lossy().into_owned();
    Some(main.parent()?.join(format!("{name}.worktrees")))
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    pub path: String,
    pub branch: String,
    pub base: String,
    pub main: String,
}

/// A worktree for `slug`, from `base` (the branch `from` is on when empty):
/// `termo/wt/<slug>`, with `-2`, `-3`… when that's taken.
pub fn create_for_task(from: &Path, slug: &str, base: &str, task: &str, tool: &str) -> Result<Created, String> {
    if !valid_slug(slug) {
        return Err(tr(Msg::WorktreeNeedsName));
    }
    let main = main_root(from).ok_or_else(|| tr(Msg::GitNotARepo))?;
    let dir = worktrees_dir(&main).ok_or_else(|| tr(Msg::GitNotARepo))?;
    let base = if base.trim().is_empty() {
        super::repo_root(from).and_then(|root| current_branch(&root)).unwrap_or_default()
    } else {
        base.trim().to_string()
    };
    if !base.is_empty() && !is_branch_name(&base) {
        return Err(tr(Msg::KanbanBadBranch));
    }
    let (branch, folder) = (1..100)
        .map(|n| if n == 1 { slug.to_string() } else { format!("{slug}-{n}") })
        .map(|name| (format!("{BRANCH_PREFIX}{name}"), dir.join(&name)))
        .find(|(branch, folder)| !folder.exists() && !branch_exists(&main, branch))
        .ok_or_else(|| tr(Msg::WorktreeNeedsName))?;
    create(&main, &folder, &branch, &base)?;
    set_config(&main, &branch, "termobase", &base);
    set_config(&main, &branch, "termotask", task.trim());
    set_config(&main, &branch, "termotool", tool);
    Ok(Created {
        path: folder.to_string_lossy().into_owned(),
        branch,
        base,
        main: main.to_string_lossy().into_owned(),
    })
}

// ---- Preparing the folder

/// What a new worktree needs that git doesn't bring: files it ignores
/// (`.env`), and a command (`npm install`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    /// Relative to the repository; `*` stands for any part of a name in the
    /// last step only (`.env*`, `config/*.local.json`).
    #[serde(default)]
    pub copy: Vec<String>,
    #[serde(default)]
    pub command: String,
}

/// What `.termo/worktree.json` says, if it's there and readable.
pub fn saved_setup(main: &Path) -> Option<Setup> {
    let text = std::fs::read_to_string(main.join(SETUP_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_setup(main: &Path, setup: &Setup) -> Result<(), String> {
    let path = main.join(SETUP_FILE);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    }
    let text = serde_json::to_string_pretty(setup).map_err(|err| err.to_string())?;
    std::fs::write(&path, format!("{text}\n")).map_err(|err| err.to_string())
}

/// A guess for a repository nothing was saved for: the `.env` files at its
/// top that git doesn't have, Claude's local settings, and installing its
/// packages when it has a lockfile.
pub fn suggested_setup(main: &Path) -> Setup {
    let mut copy = Vec::new();
    if let Ok(entries) = std::fs::read_dir(main) {
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name == ".env" || name.starts_with(".env."))
            .collect();
        names.sort();
        let tracked = read(main, &["ls-files", "--", ".env*"]).unwrap_or_default();
        let tracked: Vec<&str> = tracked.lines().map(str::trim).collect();
        copy.extend(names.into_iter().filter(|name| !tracked.contains(&name.as_str())));
    }
    if main.join(".claude").join("settings.local.json").is_file() {
        copy.push(".claude/settings.local.json".into());
    }
    let has = |name: &str| main.join(name).exists();
    let command = if has("pnpm-lock.yaml") {
        "pnpm install"
    } else if has("yarn.lock") {
        "yarn install"
    } else if has("bun.lockb") || has("bun.lock") {
        "bun install"
    } else if has("package.json") {
        "npm install"
    } else {
        ""
    };
    Setup { copy, command: command.into() }
}

/// A pattern that stays inside the repository: relative, no `..`.
fn safe_pattern(pattern: &str) -> bool {
    let pattern = pattern.trim().replace('\\', "/");
    !pattern.is_empty()
        && !pattern.starts_with('/')
        && !pattern.contains(':')
        && pattern.split('/').all(|part| !part.is_empty() && part != ".." && part != ".")
        && !pattern.rsplit_once('/').map_or("", |(dir, _)| dir).contains('*')
}

/// Whether `name` fits `pattern`, where `*` is any run of characters.
fn fits(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    let mut rest = name;
    for (index, part) in parts.iter().enumerate() {
        if index == 0 {
            let Some(after) = rest.strip_prefix(part) else { return false };
            rest = after;
        } else if index == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            let Some(at) = rest.find(part) else { return false };
            rest = &rest[at + part.len()..];
        }
    }
    true
}

/// The files and folders of `main` a pattern names, relative to it.
fn matches(main: &Path, pattern: &str) -> Vec<PathBuf> {
    let pattern = pattern.trim().replace('\\', "/");
    let (dir, name) = pattern.rsplit_once('/').unwrap_or(("", pattern.as_str()));
    let dir = PathBuf::from(dir);
    if !name.contains('*') {
        let path = dir.join(name);
        return if main.join(&path).exists() { vec![path] } else { Vec::new() };
    }
    let Ok(entries) = std::fs::read_dir(main.join(&dir)) else { return Vec::new() };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|entry| fits(name, entry))
        .map(|entry| dir.join(entry))
        .collect();
    found.sort();
    found
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else if to.exists() {
        // What the branch already has stays: only what's missing is copied.
        Ok(())
    } else {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Copies what `setup` names from the main folder into the worktree. Never
/// overwrites: a file the branch has stays as it is.
pub fn copy_files(main: &Path, folder: &Path, patterns: &[String]) -> Result<Vec<String>, String> {
    let mut copied = Vec::new();
    for pattern in patterns.iter().filter(|pattern| safe_pattern(pattern)) {
        for path in matches(main, pattern) {
            copy_tree(&main.join(&path), &folder.join(&path)).map_err(|err| format!("{}: {err}", path.display()))?;
            copied.push(path.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(copied)
}

fn shell_command(line: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let comspec = std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        let mut command = Command::new(comspec);
        // `/d`: no AutoRun from the registry; `/s` with the quotes: the line
        // goes to cmd.exe exactly as typed.
        command.args(["/d", "/s", "/c"]).raw_arg(format!("\"{line}\""));
        command
    }
    #[cfg(not(windows))]
    {
        // The login shell, interactive: where nvm and friends put node on PATH.
        let shell = std::env::var("SHELL").ok().filter(|shell| !shell.is_empty()).unwrap_or_else(|| "/bin/sh".into());
        let mut command = Command::new(shell);
        command.args(["-l", "-i", "-c", line]);
        command
    }
}

fn tail(text: &str) -> String {
    let text = text.trim_end();
    if text.len() <= OUTPUT_TAIL {
        return text.to_string();
    }
    let mut start = text.len() - OUTPUT_TAIL;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    format!("…{}", &text[start..])
}

/// Runs the preparation command in the worktree, to its end. Fails with
/// the last of what it printed.
pub fn run_setup(folder: &Path, line: &str) -> Result<(), String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(());
    }
    let mut command = shell_command(line);
    command.current_dir(folder).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    no_window(&mut command);
    let mut child = command.spawn().map_err(|err| tr(Msg::WorktreeSetupFailed(&err.to_string())))?;
    let output = Arc::new(Mutex::new(String::new()));
    let readers: Vec<_> = [child.stdout.take().map(|out| Box::new(out) as Box<dyn Read + Send>), child.stderr.take().map(|err| Box::new(err) as Box<dyn Read + Send>)]
        .into_iter()
        .flatten()
        .map(|mut stream| {
            let output = output.clone();
            std::thread::spawn(move || {
                let mut buffer = [0u8; 4096];
                while let Ok(read) = stream.read(&mut buffer) {
                    if read == 0 {
                        break;
                    }
                    let mut all = output.lock().unwrap();
                    all.push_str(&String::from_utf8_lossy(&buffer[..read]));
                    // Only the end is ever shown.
                    if all.len() > OUTPUT_TAIL * 4 {
                        *all = tail(&all);
                    }
                }
            })
        })
        .collect();
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() > SETUP_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => break None,
        }
    };
    for reader in readers {
        let _ = reader.join();
    }
    let printed = tail(&output.lock().unwrap());
    match status {
        Some(status) if status.success() => Ok(()),
        Some(status) => {
            let code = status.code().map(|code| code.to_string()).unwrap_or_else(|| "?".into());
            Err(format!("{}\n\n{printed}", tr(Msg::WorktreeSetupFailed(&code))))
        }
        None => Err(format!("{}\n\n{printed}", tr(Msg::WorktreeSetupTimedOut))),
    }
}

// ---- Folder trust

/// The key Claude Code files a folder under in `.claude.json`.
fn claude_key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Trusts `folder` in Claude Code's config when the repository's main
/// folder (or one above it) already is: otherwise every new worktree asks
/// "do you trust this folder?" again. Nothing changes when it isn't.
pub fn carry_claude_trust(main: &Path, folder: &Path) {
    let Some(home) = crate::agents::console_bridge::home() else { return };
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or(home);
    let file = dir.join(".claude.json");
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    let Ok(mut config) = serde_json::from_str::<Value>(&text) else { return };
    let Some(projects) = config.get_mut("projects").and_then(Value::as_object_mut) else { return };
    let trusted = |key: &str| {
        projects
            .iter()
            .find(|(other, _)| same_path(Path::new(other.as_str()), Path::new(key)))
            .is_some_and(|(_, value)| value.get("hasTrustDialogAccepted").and_then(Value::as_bool) == Some(true))
    };
    if !main.ancestors().any(|dir| trusted(&claude_key(dir))) {
        return;
    }
    let key = claude_key(folder);
    if trusted(&key) {
        return;
    }
    let entry = projects.entry(key).or_insert_with(|| Value::Object(Default::default()));
    if let Some(entry) = entry.as_object_mut() {
        entry.insert("hasTrustDialogAccepted".into(), Value::Bool(true));
    }
    if let Ok(next) = serde_json::to_string_pretty(&config) {
        let _ = crate::agents::console_bridge::replace_file(&file, &next);
    }
}

/// The same for Gemini CLI, whose trusted folders are in
/// `~/.gemini/trustedFolders.json`.
pub fn carry_gemini_trust(main: &Path, folder: &Path) {
    let Some(home) = crate::agents::console_bridge::home() else { return };
    let file = home.join(".gemini").join("trustedFolders.json");
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    let Ok(mut config) = serde_json::from_str::<Value>(&text) else { return };
    let Some(map) = config.as_object_mut() else { return };
    let level = |path: &Path| {
        map.iter().find(|(other, _)| same_path(Path::new(other.as_str()), path)).and_then(|(_, value)| value.as_str().map(str::to_string))
    };
    let trusted = level(main).as_deref() == Some("TRUST_FOLDER")
        || main.ancestors().skip(1).any(|dir| level(dir).as_deref() == Some("TRUST_FOLDER"))
        || main.parent().is_some_and(|parent| level(parent).as_deref() == Some("TRUST_PARENT"));
    if !trusted || level(folder).is_some() {
        return;
    }
    map.insert(folder.to_string_lossy().into_owned(), Value::String("TRUST_FOLDER".into()));
    if let Ok(next) = serde_json::to_string_pretty(&config) {
        let _ = crate::agents::console_bridge::replace_file(&file, &next);
    }
}

// ---- Where one stands

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeStatus {
    pub path: String,
    pub main: String,
    pub branch: String,
    pub base: String,
    /// The name the task was given, when Termo made it.
    pub task: String,
    /// The agent it was opened with, when Termo made it.
    pub tool: String,
    /// Made by Termo for an agent tab (its branch is `termo/wt/…`).
    pub ours: bool,
    /// Commits on the branch that the base doesn't have, and the other way.
    pub ahead: u32,
    pub behind: u32,
    /// Between the base and the branch's last commit.
    pub files: u32,
    pub insertions: u32,
    pub deletions: u32,
    /// Changes on disk not committed yet; None when the repository's config
    /// keeps `git status` from being asked (see git/mod.rs).
    pub uncommitted: Option<u32>,
    /// The branch the main folder is on: a merge goes there.
    pub main_branch: Option<String>,
    /// Git still lists it, but its folder is gone.
    pub missing: bool,
}

/// "7 files changed, 312 insertions(+), 48 deletions(-)".
pub fn parse_shortstat(text: &str) -> (u32, u32, u32) {
    let mut out = (0, 0, 0);
    for part in text.split(',') {
        let part = part.trim();
        let number = part.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0);
        if part.contains("file") {
            out.0 = number;
        } else if part.contains("insertion") {
            out.1 = number;
        } else if part.contains("deletion") {
            out.2 = number;
        }
    }
    out
}

fn status_of(main: &Path, entry: &Listed) -> WorktreeStatus {
    let branch = entry.branch.clone().unwrap_or_default();
    let base = if branch.is_empty() { String::new() } else { base_of(main, &branch) };
    let missing = !entry.path.exists();
    let mut status = WorktreeStatus {
        path: entry.path.to_string_lossy().into_owned(),
        main: main.to_string_lossy().into_owned(),
        task: get_config(main, &branch, "termotask").unwrap_or_default(),
        tool: get_config(main, &branch, "termotool").unwrap_or_default(),
        ours: branch.starts_with(BRANCH_PREFIX),
        main_branch: current_branch(main),
        missing,
        branch: branch.clone(),
        base: base.clone(),
        ..Default::default()
    };
    if !branch.is_empty() && !base.is_empty() && safe_branch(&base) {
        let range = format!("{base}...{branch}");
        if let Some(counts) = read_line(main, &["rev-list", "--left-right", "--count", &range]) {
            let mut numbers = counts.split_whitespace().map(|n| n.parse().unwrap_or(0));
            status.behind = numbers.next().unwrap_or(0);
            status.ahead = numbers.next().unwrap_or(0);
        }
        // No external diff or converter: just counting lines.
        let stat = read(main, &["diff", "--no-ext-diff", "--no-textconv", "--shortstat", &range]).unwrap_or_default();
        (status.files, status.insertions, status.deletions) = parse_shortstat(&stat);
    }
    if !missing && !brings_filters(&entry.path) {
        status.uncommitted = read(&entry.path, &["status", "--porcelain", "-z", "--untracked-files=normal", "--ignore-submodules=all"])
            .map(|out| out.split('\0').filter(|line| line.len() > 3).count() as u32);
    }
    status
}

/// The repository's linked worktrees, the kanban's left out (it shows its
/// own), Termo's first.
pub fn statuses(any: &Path) -> Vec<WorktreeStatus> {
    let Some(root) = super::repo_root(any) else { return Vec::new() };
    let all = list(&root);
    let Some(main) = all.iter().find(|entry| entry.main).map(|entry| entry.path.clone()) else { return Vec::new() };
    let mut out: Vec<WorktreeStatus> = all
        .iter()
        .filter(|entry| !entry.main)
        .filter(|entry| !entry.branch.as_deref().is_some_and(|branch| branch.starts_with(KANBAN_PREFIX)))
        .map(|entry| status_of(&main, entry))
        .collect();
    out.sort_by(|a, b| b.ours.cmp(&a.ours).then_with(|| a.branch.cmp(&b.branch)));
    out
}

pub fn status(folder: &Path) -> Option<WorktreeStatus> {
    let (main, entry) = linked(folder)?;
    Some(status_of(&main, &entry))
}

// ---- Finishing one

/// Commits everything in the worktree that isn't yet.
pub fn commit_all(folder: &Path, message: &str) -> Result<(), String> {
    let message = message.trim();
    if message.is_empty() {
        return Err(tr(Msg::GitCommitNeedsMessage));
    }
    linked(folder).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    run(folder, &["add", "-A"])?;
    run(folder, &["commit", "-m", message]).map(|_| ())
}

/// Merges the worktree's branch into its base in the main folder, then
/// takes the worktree and its branch away. A conflict leaves both as they
/// were.
pub fn merge_back(folder: &Path) -> Result<(), String> {
    let status = status(folder).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    if status.branch.is_empty() {
        return Err(tr(Msg::GitDetached));
    }
    if status.ahead == 0 {
        return Err(tr(Msg::WorktreeNothingToMerge));
    }
    let main = PathBuf::from(&status.main);
    let label = if status.task.is_empty() { status.branch.clone() } else { status.task.clone() };
    merge(&main, &status.branch, &status.base, &format!("Merge {label} ({})", status.branch))?;
    remove(&main, folder, &status.branch, true);
    Ok(())
}

/// Brings the base into the worktree's branch, in the worktree, so its
/// agent can sort out what conflicts there instead of in the main folder.
/// True when conflicts were left to resolve.
pub fn merge_base_in(folder: &Path) -> Result<bool, String> {
    let status = status(folder).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    if status.base.is_empty() || !safe_branch(&status.base) {
        return Err(tr(Msg::KanbanBadBranch));
    }
    match run(folder, &["merge", "--no-edit", &status.base]) {
        Ok(_) => Ok(false),
        Err(error) => {
            let conflicted = read(folder, &["diff", "--name-only", "--diff-filter=U"]).is_some_and(|out| !out.trim().is_empty());
            if conflicted {
                Ok(true)
            } else {
                Err(error)
            }
        }
    }
}

/// Takes a worktree away; never the main folder.
pub fn discard(folder: &Path, drop_branch: bool) -> Result<(), String> {
    let (main, entry) = linked(folder).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    remove(&main, &entry.path, entry.branch.as_deref().unwrap_or(""), drop_branch);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_here() -> bool {
        crate::pty::bin_search::find_binary("git").is_some()
    }

    fn temp_repo(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("termo-wt-{name}-{}", uuid::Uuid::new_v4()));
        let dir = base.join("repo");
        std::fs::create_dir_all(&dir).unwrap();
        for args in [
            vec!["init", "-q"],
            vec!["symbolic-ref", "HEAD", "refs/heads/main"],
            vec!["config", "user.email", "t@t"],
            vec!["config", "user.name", "t"],
            vec!["config", "commit.gpgsign", "false"],
        ] {
            run(&dir, &args).unwrap();
        }
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        std::fs::write(dir.join(".gitignore"), ".env\n").unwrap();
        run(&dir, &["add", "."]).unwrap();
        run(&dir, &["commit", "-q", "-m", "one"]).unwrap();
        dir
    }

    #[test]
    fn porcelain_lists_the_main_folder_first() {
        let out = "worktree /r\nHEAD abc\nbranch refs/heads/main\n\nworktree /r.worktrees/x\nHEAD def\nbranch refs/heads/termo/wt/x\n\nworktree /r.worktrees/y\nHEAD 123\ndetached\n";
        let list = parse_list(out);
        assert_eq!(list.len(), 3);
        assert!(list[0].main && !list[1].main);
        assert_eq!(list[1].branch.as_deref(), Some("termo/wt/x"));
        assert_eq!(list[2].branch, None);
        assert!(parse_list("worktree /r\nbare\n\nworktree /w\nHEAD a\nbranch refs/heads/x\n").is_empty());
    }

    #[test]
    fn shortstat_is_read() {
        assert_eq!(parse_shortstat(" 7 files changed, 312 insertions(+), 48 deletions(-)\n"), (7, 312, 48));
        assert_eq!(parse_shortstat(" 1 file changed, 1 deletion(-)"), (1, 0, 1));
        assert_eq!(parse_shortstat(""), (0, 0, 0));
    }

    #[test]
    fn slugs_and_patterns_stay_safe() {
        assert!(valid_slug("login-con-oauth") && valid_slug("fix-12"));
        for bad in ["", "-x", "x-", "A", "a b", "a/b", "a..b", "ñ"] {
            assert!(!valid_slug(bad), "{bad}");
        }
        assert!(safe_pattern(".env*") && safe_pattern(".claude/settings.local.json") && safe_pattern("config/*.json"));
        for bad in ["", "/etc/passwd", "../x", "a/../b", "C:/x", "*/x", "a//b"] {
            assert!(!safe_pattern(bad), "{bad}");
        }
        assert!(fits(".env*", ".env") && fits(".env*", ".env.local") && !fits(".env*", "x.env"));
        assert!(fits("*.local.json", "a.local.json") && !fits("*.local.json", "a.json"));
        assert!(fits("a*b*c", "aXbYc") && !fits("a*b*c", "acb"));
    }

    #[test]
    fn a_task_gets_its_folder_beside_the_repo_and_merges_back() {
        if !git_here() {
            return;
        }
        let repo = temp_repo("task");
        std::fs::write(repo.join(".env"), "SECRET=1\n").unwrap();
        let created = create_for_task(&repo, "login", "", "Login", "claude").unwrap();
        assert_eq!(created.branch, "termo/wt/login");
        assert_eq!(created.base, "main");
        let folder = PathBuf::from(&created.path);
        assert!(folder.starts_with(repo.parent().unwrap().join("repo.worktrees")));
        // The same name again gets a number.
        let second = create_for_task(&repo, "login", "main", "Login", "codex").unwrap();
        assert_eq!(second.branch, "termo/wt/login-2");

        let setup = suggested_setup(&repo);
        assert_eq!(setup.copy, [".env"]);
        assert_eq!(copy_files(&repo, &folder, &setup.copy).unwrap(), [".env"]);
        assert!(folder.join(".env").exists());

        let listed = statuses(&repo);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].task, "Login");
        assert_eq!(listed[0].tool, "claude");
        assert_eq!(listed[0].uncommitted, Some(0));
        // From inside the worktree too.
        assert_eq!(statuses(&folder).len(), 2);

        std::fs::write(folder.join("b.txt"), "b\n").unwrap();
        assert!(merge_back(&folder).is_err(), "nothing committed yet");
        commit_all(&folder, "two").unwrap();
        let status = status(&folder).unwrap();
        assert_eq!((status.ahead, status.files, status.insertions), (1, 1, 1));
        merge_back(&folder).unwrap();
        assert!(repo.join("b.txt").exists());
        assert!(!folder.exists());
        assert!(!branch_exists(&repo, "termo/wt/login"));

        // The main folder is never one to discard.
        assert!(discard(&repo, true).is_err());
        discard(Path::new(&second.path), true).unwrap();
        assert!(statuses(&repo).is_empty());
        let _ = std::fs::remove_dir_all(repo.parent().unwrap());
    }

    #[test]
    fn a_conflict_goes_to_the_worktree_not_the_main_folder() {
        if !git_here() {
            return;
        }
        let repo = temp_repo("conflict");
        let created = create_for_task(&repo, "edit", "", "", "").unwrap();
        let folder = PathBuf::from(&created.path);
        std::fs::write(folder.join("a.txt"), "worktree\n").unwrap();
        commit_all(&folder, "wt").unwrap();
        std::fs::write(repo.join("a.txt"), "main\n").unwrap();
        run(&repo, &["commit", "-q", "-am", "main"]).unwrap();
        assert!(merge_back(&folder).is_err());
        // Undone in the main folder.
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap().trim(), "main");
        assert!(folder.exists());
        assert!(merge_base_in(&folder).unwrap());
        let _ = std::fs::remove_dir_all(repo.parent().unwrap());
    }
}
