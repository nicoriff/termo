/**
 * Pure helpers for agent tabs in worktrees (no stores, tested in Node).
 */

/** The prefix of the branches Termo makes for them (see git/worktree.rs). */
export const WORKTREE_BRANCH_PREFIX = "termo/wt/";
const MAX_SLUG = 40;

/**
 * A task's name as part of a branch and a folder: "Login con OAuth" →
 * "login-con-oauth". Accents go, anything else that isn't a letter or a
 * digit becomes a dash. Empty when nothing usable is left.
 */
export function taskSlug(task: string): string {
  const plain = task
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return plain.slice(0, MAX_SLUG).replace(/-+$/g, "");
}

function normalize(path: string): string {
  const windows = /^[a-zA-Z]:[\\/]/.test(path) || path.startsWith("\\\\");
  const unified = path.replace(/\\/g, "/").replace(/\/+$/, "");
  return windows ? unified.toLowerCase() : unified;
}

/** Whether `folder` is `root` or somewhere inside it. */
export function isInside(folder: string, root: string): boolean {
  const a = normalize(folder);
  const b = normalize(root);
  return a === b || a.startsWith(`${b}/`);
}

/** The worktree (of those known) `folder` is in, if any. */
export function worktreeFor<T extends { path: string }>(folder: string | undefined, known: readonly T[]): T | undefined {
  if (!folder) return undefined;
  return known.find((worktree) => isInside(folder, worktree.path));
}

/** Splits the setup's copy list as typed in its field: one per line or comma. */
export function parseCopyList(text: string): string[] {
  return text
    .split(/[\n,]/)
    .map((item) => item.trim())
    .filter((item) => item.length > 0);
}
