<script lang="ts">
  import { t } from "$lib/i18n/i18n.svelte";
  import { TOOL_DISPLAY_NAMES } from "$lib/ai-mode/tool-names";
  import type { ToolId } from "$lib/ai-mode/pattern-table";
  import { launchAgent } from "$lib/agent-launch/launch-agent";
  import { resolveDefaultShell } from "$lib/core/default-shell";
  import { appConfigStore } from "$lib/core/app-config.svelte";
  import { collectSessions, fileName } from "$lib/layout/split-tree";
  import { sessionFolder, workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { isInside } from "$lib/worktree/worktree-model";
  import { worktreeStore } from "$lib/worktree/worktree-store.svelte";
  import type { WorktreeStatus } from "$lib/core/worktree-client";
  import { gitStore } from "./git-store.svelte";

  const root = $derived(gitStore.root);
  const list = $derived.by(() => {
    if (!root) return [];
    return Object.entries(worktreeStore.byMain).find(
      ([main, entries]) => isInside(root, main) || entries.some((entry) => isInside(root, entry.path)),
    )?.[1] ?? [];
  });

  // Read again whenever the panel's repository may have moved.
  $effect(() => {
    void gitStore.historyKey;
    if (root) void worktreeStore.refresh(root);
  });

  function inUse(path: string): boolean {
    const tree = workspaceStore.root;
    if (!tree) return false;
    return collectSessions(tree).some((loc) => {
      const folder = sessionFolder(loc.session);
      return !!folder && isInside(folder, path);
    });
  }

  function toolOf(worktree: WorktreeStatus): ToolId | null {
    return worktree.tool in TOOL_DISPLAY_NAMES ? (worktree.tool as ToolId) : null;
  }

  function openAgent(worktree: WorktreeStatus) {
    const tool = toolOf(worktree);
    const tileId = workspaceStore.focusedTileId;
    if (tool && tileId) void launchAgent(tool, tileId, worktree.path);
  }

  async function openShell(worktree: WorktreeStatus) {
    const tileId = workspaceStore.focusedTileId;
    if (!tileId) return;
    const shell = await resolveDefaultShell();
    workspaceStore.addTab(tileId, shell.path, shell.args, shell.title, worktree.path);
  }
</script>

{#if list.length === 0}
  <p class="note">{t("worktree.none")}</p>
{/if}
{#each list as worktree (worktree.path)}
  {@const tool = toolOf(worktree)}
  <div class="row" class:missing={worktree.missing}>
    <span class="text" title={worktree.path}>
      <span class="name">{worktree.task || fileName(worktree.path)}</span>
      <span class="sub">
        <span class="mono">{worktree.branch || "HEAD"}</span>
        ·
        {#if worktree.missing}
          {t("worktree.missing")}
        {:else}
          {worktree.ahead > 0 ? t("worktree.ahead", { n: String(worktree.ahead), base: worktree.base }) : t("worktree.upToDate")}
          {#if worktree.uncommitted}
            · <span class="warn">{t("worktree.dirty", { n: String(worktree.uncommitted) })}</span>
          {/if}
          {#if inUse(worktree.path)}
            · {t("worktree.inUse")}
          {/if}
        {/if}
      </span>
    </span>
    {#if !worktree.missing}
      {#if tool && appConfigStore.aiModeEnabled}
        <button class="small" title={t("worktree.openHint", { tool: TOOL_DISPLAY_NAMES[tool] })} onclick={() => openAgent(worktree)}>
          {t("worktree.open")}
        </button>
      {/if}
      <button class="small" title={t("worktree.openShellHint")} onclick={() => void openShell(worktree)}>{t("worktree.openShell")}</button>
    {/if}
    <button class="small" onclick={() => worktreeStore.openFinish({ path: worktree.path })}>{t("worktree.finish")}</button>
  </div>
{/each}

<style>
  .note {
    margin: 0;
    padding: 4px 12px 8px;
    font-size: 11px;
    opacity: 0.55;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    font-size: 12px;
  }

  .row:hover {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.04));
  }

  .row.missing .name {
    opacity: 0.5;
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .name,
  .sub {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sub {
    font-size: 11px;
    opacity: 0.6;
  }

  .mono {
    font-family: var(--terminal-font, ui-monospace, monospace);
    font-size: 10px;
  }

  .warn {
    color: #e5b567;
  }

  .small {
    flex-shrink: 0;
    padding: 2px 7px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 4px;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 11px;
    cursor: pointer;
  }

  .small:hover {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
  }
</style>
