import { resolveDefaultShell } from "$lib/core/default-shell";
import { writePty } from "$lib/core/pty-client";
import { waitForConsole } from "$lib/ai-mode/restore-session";
import { workspaceStore } from "$lib/layout/workspace-store.svelte";
import { launchAgent } from "$lib/agent-launch/launch-agent";
import type { ToolId } from "$lib/ai-mode/pattern-table";

/**
 * Opens the agent in a new worktree and, when the worktree has a
 * preparation command (`npm install`), a console beside it that runs it.
 * The agent doesn't wait for the command: installing can take minutes, and
 * the agent can read the code meanwhile. The console goes first so the
 * agent's tab is the one left in front; its output shows as it runs, and if
 * it fails the console stays there to see why and run it again.
 */
export async function openInWorktree(tool: ToolId, tileId: string, folder: string, command: string): Promise<void> {
  let setupTab: string | null = null;
  if (command) {
    const shell = await resolveDefaultShell();
    setupTab = workspaceStore.addTab(tileId, shell.path, shell.args, shell.title, folder);
  }
  await launchAgent(tool, tileId, folder);
  if (!setupTab) return;
  const ptyId = await waitForConsole(setupTab);
  if (ptyId) await writePty(ptyId, `${command}\r`);
}
