<script lang="ts">
  import { fade, fly } from "svelte/transition";
  import { t } from "$lib/i18n/i18n.svelte";
  import { uiState } from "$lib/core/ui-state.svelte";
  import {
    commitWorktree,
    mergeBaseIntoWorktree,
    mergeWorktree,
    removeWorktree,
    worktreeStatus,
    type WorktreeStatus,
  } from "$lib/core/worktree-client";
  import { writePty } from "$lib/core/pty-client";
  import { getPtyId } from "$lib/terminal/pty-registry";
  import { asPaste } from "$lib/git/git-review";
  import { gitStore } from "$lib/git/git-store.svelte";
  import { aiStatusStore } from "$lib/ai-mode/ai-status-store.svelte";
  import { collectSessions, fileName } from "$lib/layout/split-tree";
  import { sessionFolder, workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { isInside } from "./worktree-model";
  import { worktreeStore } from "./worktree-store.svelte";

  const finish = $derived(worktreeStore.finish!);

  let status = $state<WorktreeStatus | null>(null);
  let loaded = $state(false);
  let working = $state(false);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);
  /** The merge failed: offer to bring the base into the worktree instead. */
  let conflicted = $state(false);
  let confirmingDiscard = $state(false);
  let committing = $state(false);
  let message = $state("");
  let dialogEl: HTMLDivElement | undefined = $state();

  const name = $derived(status?.task || status?.branch || fileName(finish.path));
  const uncommitted = $derived(status?.uncommitted ?? 0);
  const mainOnOther = $derived(
    !!status && !!status.base && !!status.mainBranch && status.mainBranch !== status.base,
  );
  const canMerge = $derived(!!status && !status.missing && status.ahead > 0 && !mainOnOther && !working);

  $effect(() => {
    dialogEl?.focus();
  });

  async function load() {
    try {
      status = await worktreeStatus(finish.path);
    } catch {
      status = null;
    }
    loaded = true;
    if (status) message = t("worktree.commitDefault", { task: status.task || status.branch });
  }
  void load();

  /** The tabs open in the worktree, the one being closed among them. */
  function tabsInside(): { tileId: string; sessionId: string }[] {
    const root = workspaceStore.root;
    if (!root) return [];
    return collectSessions(root)
      .filter((loc) => {
        const folder = sessionFolder(loc.session);
        return !!folder && isInside(folder, finish.path);
      })
      .map((loc) => ({ tileId: loc.tileId, sessionId: loc.session.id }));
  }

  function close() {
    worktreeStore.closeFinish();
    uiState.refocusTerminals();
  }

  /** The worktree is gone: so are the tabs that were in it. */
  function closeTabsAndFinish() {
    for (const tab of tabsInside()) workspaceStore.closeTab(tab.tileId, tab.sessionId);
    if (finish.closing) workspaceStore.closeTab(finish.closing.tileId, finish.closing.sessionId);
    void worktreeStore.refresh(status?.main ?? finish.path);
    close();
  }

  async function act(work: () => Promise<void>) {
    if (working) return;
    working = true;
    error = null;
    notice = null;
    try {
      await work();
    } catch (reason) {
      error = String(reason);
    } finally {
      working = false;
    }
  }

  function commit() {
    void act(async () => {
      await commitWorktree(finish.path, message);
      committing = false;
      await load();
    });
  }

  function merge() {
    if (!canMerge) return;
    void act(async () => {
      try {
        await mergeWorktree(finish.path);
      } catch (reason) {
        conflicted = true;
        throw t("worktree.conflict", { error: String(reason) });
      }
      closeTabsAndFinish();
    });
  }

  function resolveInWorktree() {
    if (!status) return;
    const base = status.base;
    void act(async () => {
      const conflicts = await mergeBaseIntoWorktree(finish.path);
      conflicted = false;
      if (!conflicts) {
        notice = t("worktree.mergeBaseClean", { base });
        await load();
        return;
      }
      // To the agent working there, in its prompt for the user to send.
      const agentTab = tabsInside().find((tab) => aiStatusStore.byId[tab.sessionId]?.tool);
      const ptyId = agentTab ? getPtyId(agentTab.sessionId) : undefined;
      if (agentTab && ptyId) {
        await writePty(ptyId, asPaste(t("worktree.resolveRequest", { base })));
        workspaceStore.setActiveSession(agentTab.tileId, agentTab.sessionId);
        notice = t("worktree.resolveSent");
      } else {
        notice = t("worktree.resolveNoAgent");
      }
      await load();
    });
  }

  function openPr() {
    // The worktree's own tab in focus is what puts its repository in the panel.
    const tab = tabsInside()[0];
    if (tab) workspaceStore.setActiveSession(tab.tileId, tab.sessionId);
    gitStore.setOpen(true);
    worktreeStore.closeFinish();
  }

  function later() {
    if (finish.closing) workspaceStore.closeTab(finish.closing.tileId, finish.closing.sessionId);
    close();
  }

  function discard() {
    const risky = !!status && (status.ahead > 0 || uncommitted > 0);
    if (risky && !confirmingDiscard) {
      confirmingDiscard = true;
      return;
    }
    void act(async () => {
      await removeWorktree(finish.path, true);
      closeTabsAndFinish();
    });
  }

  function onKeydown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      if (confirmingDiscard) confirmingDiscard = false;
      else if (committing) committing = false;
      else close();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="dialog-backdrop" onpointerdown={close} transition:fade={{ duration: 120 }}></div>

<div class="dialog-anchor">
  <div
    class="dialog"
    role="dialog"
    tabindex="-1"
    aria-label={t("worktree.finishTitle", { name })}
    bind:this={dialogEl}
    onpointerdown={(e) => e.stopPropagation()}
    onkeydown={onKeydown}
    transition:fly={{ y: -16, duration: 140 }}
  >
    <header class="head">
      <h2 class="title">{t("worktree.finishTitle", { name })}</h2>
      {#if status}
        <span class="branch mono" title={finish.path}>{status.branch} → {status.base}</span>
      {/if}
    </header>

    {#if !loaded}
      <p class="text">{t("worktree.working")}</p>
    {:else if !status || status.missing}
      <p class="text warn">{t("worktree.missing")}</p>
      <div class="actions">
        <button class="button" onclick={later}>{t("worktree.close")}</button>
        {#if status}
          <button class="button danger" disabled={working} onclick={discard}>{t("worktree.discard")}</button>
        {/if}
      </div>
    {:else}
      <div class="stats">
        <span>
          {status.ahead > 0
            ? t("worktree.summary", {
                commits: String(status.ahead),
                files: String(status.files),
                insertions: String(status.insertions),
                deletions: String(status.deletions),
              })
            : t("worktree.noCommits")}
        </span>
        {#if status.uncommitted === null}
          <span class="warn">{t("worktree.unknownChanges")}</span>
        {:else if uncommitted > 0}
          <span class="warn">⚠ {t("worktree.uncommitted", { n: String(uncommitted) })}</span>
        {/if}
      </div>

      {#if uncommitted > 0}
        {#if committing}
          <div class="commit">
            <input
              bind:value={message}
              aria-label={t("worktree.commitMessage")}
              placeholder={t("worktree.commitMessage")}
              spellcheck="false"
              onkeydown={(e) => e.key === "Enter" && commit()}
            />
            <button class="button primary" disabled={working || !message.trim()} onclick={commit}>{t("worktree.commit")}</button>
          </div>
        {:else}
          <button class="link" onclick={() => (committing = true)}>{t("worktree.commitPending")}</button>
        {/if}
      {/if}

      {#if mainOnOther}
        <p class="text warn">{t("worktree.mainOnOther", { current: status.mainBranch ?? "", base: status.base })}</p>
      {:else if status.ahead === 0}
        <p class="text dim">{t("worktree.mergeNeedsCommits")}</p>
      {/if}

      {#if error}
        <p class="text error" transition:fade={{ duration: 100 }}>{error}</p>
      {/if}
      {#if notice}
        <p class="text notice" transition:fade={{ duration: 100 }}>{notice}</p>
      {/if}

      {#if conflicted}
        <button class="button" disabled={working} title={t("worktree.resolveHint", { base: status.base })} onclick={resolveInWorktree}>
          {t("worktree.resolveWithAgent")}
        </button>
      {/if}

      {#if confirmingDiscard}
        <div class="confirm">
          <p class="text warn">
            {status.ahead > 0
              ? t("worktree.discardConfirm", { n: String(status.ahead) })
              : t("worktree.discardConfirmDirty")}
          </p>
          <div class="actions">
            <button class="button" onclick={() => (confirmingDiscard = false)}>{t("worktree.cancel")}</button>
            <button class="button danger" disabled={working} onclick={discard}>{t("worktree.discardYes")}</button>
          </div>
        </div>
      {:else}
        <div class="actions">
          <button class="button danger" disabled={working} title={t("worktree.discardHint")} onclick={discard}>
            {t("worktree.discard")}
          </button>
          <span class="spacer"></span>
          <button class="button" title={t("worktree.laterHint")} onclick={later}>{t("worktree.later")}</button>
          <button class="button" title={t("worktree.openPrHint")} onclick={openPr}>{t("worktree.openPr")}</button>
          <button
            class="button primary"
            disabled={!canMerge}
            title={t("worktree.mergeHint", { base: status.base })}
            onclick={merge}
          >
            {t("worktree.merge", { base: status.base })}
          </button>
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .dialog-backdrop {
    position: absolute;
    inset: 0;
    z-index: 399;
    background: rgba(0, 0, 0, 0.35);
  }

  .dialog-anchor {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    z-index: 400;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }

  .dialog {
    pointer-events: auto;
    width: min(560px, 92%);
    margin-top: 12vh;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 16px;
    background: var(--tabbar-active-bg, #1e1e1e);
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 8px;
    box-shadow: 0 8px 32px rgba(0, 0, 0, 0.45);
    color: var(--titlebar-fg, #d4d4d4);
    font-size: 12px;
  }

  .dialog:focus {
    outline: none;
  }

  .head {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
  }

  .title {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .branch {
    margin-left: auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 0.6;
  }

  .mono {
    font-family: var(--terminal-font, ui-monospace, monospace);
    font-size: 11px;
  }

  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
  }

  .text {
    margin: 0;
    line-height: 1.5;
  }

  .dim {
    opacity: 0.6;
  }

  .warn {
    color: #e5b567;
  }

  .error {
    color: #ff6b6b;
    white-space: pre-wrap;
  }

  .notice {
    color: #7fc8a9;
  }

  .commit {
    display: flex;
    gap: 8px;
  }

  .commit input {
    flex: 1;
    min-width: 0;
    padding: 5px 8px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.04);
    color: inherit;
    font: inherit;
    outline: none;
  }

  .commit input:focus {
    border-color: var(--pane-active-border, #3a6df0);
  }

  .link {
    align-self: flex-start;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--pane-active-border, #6b9bff);
    font: inherit;
    cursor: pointer;
  }

  .confirm {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }

  .spacer {
    flex: 1;
  }

  .button {
    padding: 6px 12px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  .button:hover:not(:disabled) {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
  }

  .button.primary {
    border-color: var(--pane-active-border, #3a6df0);
    background: var(--pane-active-border, #3a6df0);
    color: #fff;
  }

  .button.danger {
    color: #ff6b6b;
    border-color: rgba(255, 107, 107, 0.4);
  }

  .button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
