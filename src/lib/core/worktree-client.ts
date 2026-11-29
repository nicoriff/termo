import { invoke } from "@tauri-apps/api/core";

/** See src-tauri/src/git/worktree.rs and commands/worktree_commands.rs. */

/** What a new worktree needs that git doesn't bring. */
export interface WorktreeSetup {
  /** Relative to the repository; `*` only in the last step. */
  copy: string[];
  /** Run in the new folder before the agent starts (`npm install`). */
  command: string;
}

export interface WorktreeRepo {
  /** The repository's main folder. */
  main: string;
  /** Where new worktrees go (`<repo>.worktrees`). */
  dir: string;
  current: string | null;
  branches: string[];
  setup: WorktreeSetup;
  /** From `.termo/worktree.json` rather than a guess. */
  setupSaved: boolean;
}

export interface CreatedWorktree {
  path: string;
  branch: string;
  base: string;
  main: string;
}

export interface WorktreeStatus {
  path: string;
  main: string;
  branch: string;
  base: string;
  task: string;
  tool: string;
  /** Made by Termo for an agent tab. */
  ours: boolean;
  ahead: number;
  behind: number;
  files: number;
  insertions: number;
  deletions: number;
  /** Null when the repository keeps `git status` from being asked. */
  uncommitted: number | null;
  mainBranch: string | null;
  missing: boolean;
}

export function worktreeRepo(path: string): Promise<WorktreeRepo | null> {
  return invoke("worktree_repo", { path });
}

export function createWorktree(path: string, slug: string, base: string, task: string, tool: string): Promise<CreatedWorktree> {
  return invoke("worktree_create", { path, slug, base, task, tool });
}

/** Resolves with the files copied; rejects with the command's output. */
export function prepareWorktree(path: string, setup: WorktreeSetup, remember: boolean): Promise<string[]> {
  return invoke("worktree_prepare", { path, setup, remember });
}

export function listWorktrees(path: string): Promise<WorktreeStatus[]> {
  return invoke("worktree_list", { path });
}

export function worktreeStatus(path: string): Promise<WorktreeStatus | null> {
  return invoke("worktree_status", { path });
}

export function commitWorktree(path: string, message: string): Promise<void> {
  return invoke("worktree_commit", { path, message });
}

export function mergeWorktree(path: string): Promise<void> {
  return invoke("worktree_merge", { path });
}

/** True when conflicts were left in the worktree to resolve. */
export function mergeBaseIntoWorktree(path: string): Promise<boolean> {
  return invoke("worktree_merge_base", { path });
}

export function removeWorktree(path: string, dropBranch: boolean): Promise<void> {
  return invoke("worktree_remove", { path, dropBranch });
}
