//! Agent tabs in a worktree of their own (see git/worktree.rs): what the
//! launch dialog asks before making one, making and preparing it, and what
//! the Git panel and the finish dialog show and do with one.
//!
//! Every action on a worktree first checks the folder is one of its
//! repository's linked worktrees, so nothing here ever removes or merges
//! from a folder that isn't.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::git::worktree::{self, Created, Setup, WorktreeStatus};
use crate::git::{read, repo_root};
use crate::i18n::{tr, Msg};

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tauri::async_runtime::spawn_blocking(work).await.ok()
}

fn absolute(path: &str) -> Option<PathBuf> {
    let path = PathBuf::from(path);
    path.is_absolute().then_some(path)
}

/// What the launch dialog offers for a folder: the repository it's in,
/// the branch to start from and the others there are, and how a new
/// worktree gets prepared.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeRepo {
    /// The repository's main folder.
    pub main: String,
    /// Where new worktrees go.
    pub dir: String,
    /// The branch the folder asked about is on.
    pub current: Option<String>,
    pub branches: Vec<String>,
    pub setup: Setup,
    /// Whether `setup` is what `.termo/worktree.json` says, rather than a guess.
    pub setup_saved: bool,
}

#[tauri::command]
pub async fn worktree_repo(path: String) -> Option<WorktreeRepo> {
    let path = absolute(&path)?;
    blocking(move || {
        let root = repo_root(&path)?;
        let main = worktree::main_root(&root)?;
        let dir = worktree::worktrees_dir(&main)?;
        let branches = read(&main, &["for-each-ref", "--format=%(refname:short)", "--sort=-committerdate", "refs/heads"])
            .map(|out| out.lines().map(str::trim).filter(|name| !name.is_empty()).map(str::to_string).collect())
            .unwrap_or_default();
        let saved = worktree::saved_setup(&main);
        Some(WorktreeRepo {
            main: main.to_string_lossy().into_owned(),
            dir: dir.to_string_lossy().into_owned(),
            current: worktree::current_branch(&root),
            branches,
            setup_saved: saved.is_some(),
            setup: saved.unwrap_or_else(|| worktree::suggested_setup(&main)),
        })
    })
    .await
    .flatten()
}

/// Makes the worktree (and its branch) for a task; `slug` is its name as
/// part of a branch, `task` as the user typed it.
#[tauri::command]
pub async fn worktree_create(path: String, slug: String, base: String, task: String, tool: String) -> Result<Created, String> {
    let path = absolute(&path).ok_or_else(|| tr(Msg::GitNotARepo))?;
    blocking(move || worktree::create_for_task(&path, &slug, &base, &task, &tool))
        .await
        .unwrap_or_else(|| Err(tr(Msg::GitFailed("worktree"))))
}

/// Gets a new worktree ready: trusts it where the main folder already is
/// and copies the files git doesn't bring. The preparation command isn't
/// run here: the launch dialog types it into a console beside the agent,
/// so the agent doesn't wait for it and its output shows as it runs.
/// `remember` saves the preparation to the repository's
/// `.termo/worktree.json`.
#[tauri::command]
pub async fn worktree_prepare(path: String, setup: Setup, remember: bool) -> Result<Vec<String>, String> {
    let folder = absolute(&path).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    blocking(move || {
        let (main, _) = worktree::linked(&folder).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
        if remember {
            worktree::save_setup(&main, &setup)?;
        }
        worktree::carry_claude_trust(&main, &folder);
        worktree::carry_gemini_trust(&main, &folder);
        worktree::carry_antigravity_trust(&main, &folder);
        worktree::copy_files(&main, &folder, &setup.copy)
    })
    .await
    .unwrap_or_else(|| Err(tr(Msg::GitFailed("worktree"))))
}

/// The worktrees of the repository `path` is in (from its main folder or
/// any worktree of it).
#[tauri::command]
pub async fn worktree_list(path: String) -> Vec<WorktreeStatus> {
    let Some(path) = absolute(&path) else { return Vec::new() };
    blocking(move || worktree::statuses(&path)).await.unwrap_or_default()
}

#[tauri::command]
pub async fn worktree_status(path: String) -> Option<WorktreeStatus> {
    let path = absolute(&path)?;
    blocking(move || worktree::status(&path)).await.flatten()
}

#[tauri::command]
pub async fn worktree_commit(path: String, message: String) -> Result<(), String> {
    let path = absolute(&path).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    blocking(move || worktree::commit_all(&path, &message)).await.unwrap_or_else(|| Err(tr(Msg::GitFailed("commit"))))
}

/// Merges the worktree's branch into its base and takes it away.
#[tauri::command]
pub async fn worktree_merge(path: String) -> Result<(), String> {
    let path = absolute(&path).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    blocking(move || worktree::merge_back(&path)).await.unwrap_or_else(|| Err(tr(Msg::GitFailed("merge"))))
}

/// Brings the base into the worktree; true when conflicts were left there.
#[tauri::command]
pub async fn worktree_merge_base(path: String) -> Result<bool, String> {
    let path = absolute(&path).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    blocking(move || worktree::merge_base_in(&path)).await.unwrap_or_else(|| Err(tr(Msg::GitFailed("merge"))))
}

#[tauri::command]
pub async fn worktree_remove(path: String, drop_branch: bool) -> Result<(), String> {
    let path = absolute(&path).ok_or_else(|| tr(Msg::WorktreeNotFound))?;
    blocking(move || worktree::discard(Path::new(&path), drop_branch)).await.unwrap_or_else(|| Err(tr(Msg::GitFailed("worktree"))))
}
