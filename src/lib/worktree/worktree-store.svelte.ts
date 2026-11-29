import { listWorktrees, type WorktreeStatus } from "$lib/core/worktree-client";
import { isInside, worktreeFor } from "./worktree-model";

/** Folders already asked about wait this long before being asked again. */
const RECHECK_MS = 60_000;

/** What the finish dialog is open for (see WorktreeFinishDialog). */
export interface WorktreeFinish {
  path: string;
  /** Set when closing a tab asked for it: "Leave it for later" closes it. */
  closing?: { tileId: string; sessionId: string };
}

/**
 * The worktrees of the repositories the open tabs are in, so a tab in one
 * shows it (see TileChrome) and closing the last of them asks what to do
 * with it. Kept by the repository's main folder.
 */
class WorktreeStore {
  byMain = $state<Record<string, WorktreeStatus[]>>({});
  finish = $state<WorktreeFinish | null>(null);

  /** Folders asked about lately (outside any known repository), and when. */
  private asked = new Map<string, number>();
  private pending: ReturnType<typeof setTimeout> | undefined;

  get all(): WorktreeStatus[] {
    return Object.values(this.byMain).flat();
  }

  /** The worktree `folder` is in, if it's one of those known. */
  forFolder(folder: string | undefined): WorktreeStatus | undefined {
    return worktreeFor(folder, this.all);
  }

  /** Reads the worktrees of the repository `folder` is in. */
  async refresh(folder: string): Promise<WorktreeStatus[]> {
    let list: WorktreeStatus[] = [];
    try {
      list = await listWorktrees(folder);
    } catch {
      return [];
    }
    this.asked.set(folder, Date.now());
    const main = list[0]?.main;
    if (main) {
      this.byMain = { ...this.byMain, [main]: list };
    } else {
      // None left in that repository (or no repository): forget the ones
      // known for it.
      const next = { ...this.byMain };
      for (const [key, entries] of Object.entries(next)) {
        if (isInside(folder, key) || entries.some((entry) => isInside(folder, entry.path))) delete next[key];
      }
      this.byMain = next;
    }
    return list;
  }

  /** Makes sure the repositories of these folders were looked at, without
   * asking again about one a known repository already covers. */
  track(folders: (string | undefined)[]): void {
    clearTimeout(this.pending);
    this.pending = setTimeout(() => {
      const now = Date.now();
      const seen = new Set<string>();
      for (const folder of folders) {
        if (!folder || seen.has(folder)) continue;
        seen.add(folder);
        const known = Object.entries(this.byMain).some(
          ([main, entries]) => isInside(folder, main) || entries.some((entry) => isInside(folder, entry.path)),
        );
        if (known) continue;
        const last = this.asked.get(folder);
        if (last !== undefined && now - last < RECHECK_MS) continue;
        this.asked.set(folder, now);
        void this.refresh(folder);
      }
    }, 400);
  }

  openFinish(finish: WorktreeFinish): void {
    this.finish = finish;
  }

  closeFinish(): void {
    this.finish = null;
  }
}

export const worktreeStore = new WorktreeStore();
