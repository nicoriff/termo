//! A board in worktree mode: each task works on a branch of its own,
//! checked out in a folder of its own, so several can run at once without
//! stepping on each other. Done, the user merges the branch into the
//! board's base branch from the card.
//!
//! These are actions the user set up by choosing the mode: git runs the way
//! a console would (see git/mod.rs), hooks and all.

use std::path::{Path, PathBuf};

use crate::git;

#[cfg(test)]
use super::model::valid_branch;

/// The branch a task works on.
pub fn branch_for(number: u32, id: &str) -> String {
    let short: String = id.chars().filter(char::is_ascii_alphanumeric).take(6).collect();
    format!("termo/kanban/{number}-{short}")
}

/// Where a task's worktree goes: beside the board's file, out of the repo.
pub fn folder_for(board_dir: &Path, task_id: &str) -> PathBuf {
    board_dir.join("worktrees").join(task_id)
}

pub fn is_repo(dir: &Path) -> bool {
    git::repo_root(dir).is_some()
}

pub use crate::git::worktree::{create, current_branch, merge, remove};
#[cfg(test)]
use crate::git::worktree::{branch_exists, run};

#[cfg(test)]
mod tests {
    use super::*;

    fn git_here() -> bool {
        crate::pty::bin_search::find_binary("git").is_some()
    }

    fn temp_repo(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("termo-kanban-wt-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for args in [
            // Without `init -b`: older gits don't have it.
            vec!["init", "-q"],
            vec!["symbolic-ref", "HEAD", "refs/heads/main"],
            vec!["config", "user.email", "t@t"],
            vec!["config", "user.name", "t"],
            vec!["config", "commit.gpgsign", "false"],
        ] {
            run(&dir, &args).unwrap();
        }
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        run(&dir, &["add", "."]).unwrap();
        run(&dir, &["commit", "-q", "-m", "one"]).unwrap();
        dir
    }

    #[test]
    fn branch_names_are_safe() {
        assert_eq!(branch_for(3, "ab-cd/ef12"), "termo/kanban/3-abcdef");
        assert!(valid_branch(&branch_for(3, "x")));
        assert!(valid_branch("main") && valid_branch(""));
        assert!(!valid_branch("--upload-pack=x") && !valid_branch("a b"));
    }

    #[test]
    fn a_base_like_an_option_never_reaches_git() {
        let dir = std::env::temp_dir().join(format!("termo-kanban-wt-opt-{}", std::process::id()));
        assert!(create(&dir, &dir.join("t"), "termo/kanban/1-x", "--orphan").is_err());
        assert!(merge(&dir, "termo/kanban/1-x", "-x", "m").is_err());
        assert!(!dir.join("t").exists());
    }

    #[test]
    fn a_task_works_on_its_branch_and_merges_back() {
        if !git_here() {
            return;
        }
        let repo = temp_repo("merge");
        let folder = repo.with_extension("wt").join("t1");
        let branch = branch_for(1, "t1");
        create(&repo, &folder, &branch, "").unwrap();
        assert!(folder.join("a.txt").exists());
        // Again: already there.
        create(&repo, &folder, &branch, "").unwrap();
        std::fs::write(folder.join("b.txt"), "b\n").unwrap();
        run(&folder, &["add", "."]).unwrap();
        run(&folder, &["commit", "-q", "-m", "two"]).unwrap();
        assert!(merge(&repo, &branch, "other", "x").is_err());
        merge(&repo, &branch, "main", "Merge task 1").unwrap();
        assert!(repo.join("b.txt").exists());
        remove(&repo, &folder, &branch, true);
        assert!(!folder.exists());
        assert!(!branch_exists(&repo, &branch));
        let _ = std::fs::remove_dir_all(&repo);
        let _ = std::fs::remove_dir_all(repo.with_extension("wt"));
    }
}
