import { uiState } from "$lib/core/ui-state.svelte";
import { fileTabs } from "$lib/editor/file-tabs.svelte";
import { isInside } from "$lib/worktree/worktree-model";
import { worktreeStore } from "$lib/worktree/worktree-store.svelte";
import { collectSessions, fileName, isConsoleTab } from "./split-tree";
import { sessionFolder, workspaceStore } from "./workspace-store.svelte";

/** Closes a tab because the user asked to, from wherever they did: first
 * comes the question, if closing it would lose something. */
export function requestCloseTab(tileId: string, sessionId: string): void {
  const sessions = workspaceStore.root ? collectSessions(workspaceStore.root).map((loc) => loc.session) : [];
  const session = sessions.find((candidate) => candidate.id === sessionId);
  // A file with unsaved changes asks first (see CloseFileDialog).
  if (session?.filePath && fileTabs.isDirty(sessionId)) {
    uiState.requestCloseFile({ tileId, sessionId, name: fileName(session.filePath) });
    return;
  }
  // The last tab in a worktree Termo made asks what becomes of it.
  const worktree = session && isConsoleTab(session) ? worktreeStore.forFolder(sessionFolder(session)) : undefined;
  if (worktree?.ours) {
    const others = sessions.some((other) => {
      const folder = other.id === sessionId ? undefined : sessionFolder(other);
      return !!folder && isInside(folder, worktree.path);
    });
    if (!others) {
      worktreeStore.openFinish({ path: worktree.path, closing: { tileId, sessionId } });
      return;
    }
  }
  workspaceStore.closeTab(tileId, sessionId);
}
