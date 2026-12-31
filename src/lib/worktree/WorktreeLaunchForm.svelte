<script lang="ts">
  import SettingDropdown from "$lib/preferences/SettingDropdown.svelte";
  import { untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { t } from "$lib/i18n/i18n.svelte";
  import {
    createWorktree,
    prepareWorktree,
    removeWorktree,
    type CreatedWorktree,
    type WorktreeRepo,
  } from "$lib/core/worktree-client";
  import { parseCopyList, taskSlug, WORKTREE_BRANCH_PREFIX } from "./worktree-model";

  interface Props {
    /** The folder the agent would have opened in; its repository gets the worktree. */
    here: string;
    repo: WorktreeRepo;
    tool: string;
    onBack: () => void;
    /** The worktree is ready: open the agent there, and `command` (when
     * there's one) in a console beside it. */
    onReady: (created: CreatedWorktree, command: string) => void;
  }

  let { here, repo, tool, onBack, onReady }: Props = $props();

  /** What the fields start from: the repository as it was when the form opened. */
  const initial = untrack(() => repo);
  let task = $state("");
  let base = $state(initial.current ?? initial.branches[0] ?? "");
  let copyText = $state(initial.setup.copy.join(", "));
  let command = $state(initial.setup.command);
  let remember = $state(false);
  let setupOpen = $state(!initial.setupSaved && (initial.setup.copy.length > 0 || initial.setup.command !== ""));

  let phase = $state<"form" | "creating" | "preparing" | "failed">("form");
  let error = $state<string | null>(null);
  let output = $state<string | null>(null);
  let created = $state<CreatedWorktree | null>(null);
  let elapsed = $state(0);
  let taskEl: HTMLInputElement | undefined = $state();

  const slug = $derived(taskSlug(task));
  const branch = $derived(slug ? `${WORKTREE_BRANCH_PREFIX}${slug}` : "");
  const separator = $derived(repo.dir.includes("\\") ? "\\" : "/");
  const folder = $derived(slug ? `${repo.dir}${separator}${slug}` : repo.dir);
  const setupChanged = $derived(
    copyText.trim() !== repo.setup.copy.join(", ") || command.trim() !== repo.setup.command.trim(),
  );
  const busy = $derived(phase === "creating" || phase === "preparing");

  $effect(() => {
    taskEl?.focus();
  });

  $effect(() => {
    if (!busy) return;
    elapsed = 0;
    const started = Date.now();
    const timer = setInterval(() => (elapsed = Math.floor((Date.now() - started) / 1000)), 1000);
    return () => clearInterval(timer);
  });

  async function submit() {
    if (busy || !slug) return;
    error = null;
    output = null;
    phase = "creating";
    try {
      created = await createWorktree(here, slug, base, task.trim(), tool);
    } catch (reason) {
      error = String(reason);
      phase = "form";
      return;
    }
    phase = "preparing";
    try {
      await prepareWorktree(created.path, { copy: parseCopyList(copyText), command: command.trim() }, remember);
      onReady(created, command.trim());
    } catch (reason) {
      output = String(reason);
      phase = "failed";
    }
  }

  async function discard() {
    const made = created;
    created = null;
    phase = "form";
    output = null;
    if (made) await removeWorktree(made.path, true).catch(() => {});
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      if (!busy && phase !== "failed") onBack();
    } else if (
      event.key === "Enter" &&
      phase === "form" &&
      event.target instanceof HTMLInputElement &&
      event.target.type !== "checkbox"
    ) {
      event.preventDefault();
      void submit();
    }
  }

  function seconds(total: number): string {
    const m = Math.floor(total / 60);
    const s = total % 60;
    return m > 0 ? `${m}:${String(s).padStart(2, "0")}` : `${s}s`;
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="wt-form" onkeydown={onKeydown}>
  {#if phase === "form"}
    <label class="field">
      <span class="label">{t("worktree.task")}</span>
      <input
        bind:this={taskEl}
        bind:value={task}
        placeholder={t("worktree.taskPlaceholder")}
        aria-label={t("worktree.task")}
        spellcheck="false"
        maxlength="80"
      />
    </label>

    <div class="row">
      <div class="field grow">
        <span class="label">{t("worktree.base")}</span>
        <SettingDropdown
          width="100%"
          label={t("worktree.base")}
          value={base}
          options={repo.branches.map((name) => ({ value: name, label: name }))}
          onpick={(name) => (base = name)}
        />
      </div>
      <div class="field grow">
        <span class="label">{t("worktree.branch")}</span>
        <span class="preview mono" title={branch}>{branch || "—"}</span>
      </div>
    </div>

    <div class="field">
      <span class="label">{t("worktree.folder")}</span>
      <span class="preview mono" title={folder}>{folder}</span>
    </div>

    <section class="setup">
      <button class="setup-head" aria-expanded={setupOpen} onclick={() => (setupOpen = !setupOpen)}>
        <svg class="chevron" class:open={setupOpen} viewBox="0 0 6 10" aria-hidden="true">
          <path d="M1 1l4 4-4 4" fill="none" stroke="currentColor" />
        </svg>
        <span>{t("worktree.setup")}</span>
        <span class="setup-summary">
          {#if repo.setupSaved && !setupChanged}
            {t("worktree.savedNote")}
          {:else}
            {t("worktree.setupHint")}
          {/if}
        </span>
      </button>
      {#if setupOpen}
        <label class="field">
          <span class="label">{t("worktree.copy")}</span>
          <input bind:value={copyText} placeholder={t("worktree.copyPlaceholder")} aria-label={t("worktree.copy")} spellcheck="false" />
        </label>
        <label class="field">
          <span class="label">{t("worktree.command")}</span>
          <input
            class="mono"
            bind:value={command}
            placeholder={t("worktree.commandPlaceholder")}
            aria-label={t("worktree.command")}
            spellcheck="false"
          />
          <span class="hint">{t("worktree.commandHint")}</span>
        </label>
        {#if !repo.setupSaved || setupChanged}
          <label class="check">
            <input type="checkbox" bind:checked={remember} />
            <span>{t("worktree.remember")}</span>
          </label>
        {/if}
      {/if}
    </section>

    {#if error}
      <p class="error" transition:fade={{ duration: 100 }}>{error}</p>
    {/if}

    <div class="actions">
      <button class="button" onclick={onBack}>{t("worktree.back")}</button>
      <button class="button primary" disabled={!slug} onclick={() => void submit()}>{t("worktree.create")}</button>
    </div>
  {:else if busy}
    <div class="progress" aria-live="polite">
      <span class="spinner" aria-hidden="true"></span>
      <span class="progress-text">
        {phase === "creating" ? t("worktree.creating") : t("worktree.preparing")}
      </span>
      <span class="elapsed">{seconds(elapsed)}</span>
    </div>
  {:else}
    <p class="error">{t("worktree.setupFailed")}</p>
    <pre class="output">{output}</pre>
    <div class="actions">
      <button class="button danger" onclick={() => void discard()}>{t("worktree.discard")}</button>
      <button class="button primary" onclick={() => created && onReady(created, command.trim())}>{t("worktree.openAnyway")}</button>
    </div>
  {/if}
</div>

<style>
  .wt-form {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px 14px;
    font-size: 12px;
  }

  .row {
    display: flex;
    gap: 10px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .grow {
    flex: 1;
  }

  .label {
    font-size: 11px;
    opacity: 0.65;
  }

  .hint {
    font-size: 11px;
    opacity: 0.5;
  }

  input:not([type="checkbox"]) {
    box-sizing: border-box;
    width: 100%;
    padding: 6px 8px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.04);
    color: inherit;
    font: inherit;
    font-size: 12px;
    outline: none;
  }

  input:focus {
    border-color: var(--pane-active-border, #3a6df0);
  }

  .preview {
    padding: 6px 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 0.8;
  }

  .mono {
    font-family: var(--terminal-font, ui-monospace, monospace);
    font-size: 11px;
  }

  .setup {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 10px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 6px;
  }

  .setup-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0;
    border: none;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }

  .setup-summary {
    margin-left: auto;
    font-size: 11px;
    opacity: 0.5;
  }

  .chevron {
    width: 6px;
    height: 10px;
    transition: transform 120ms ease;
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    opacity: 0.85;
    cursor: pointer;
  }

  .error {
    margin: 0;
    color: #ff6b6b;
    font-size: 11px;
    white-space: pre-wrap;
  }

  .output {
    max-height: 220px;
    margin: 0;
    padding: 8px;
    overflow: auto;
    border-radius: 5px;
    background: rgba(0, 0, 0, 0.3);
    font-family: var(--terminal-font, ui-monospace, monospace);
    font-size: 11px;
    white-space: pre-wrap;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .button {
    padding: 5px 12px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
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

  .progress {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 18px 4px;
  }

  .progress-text {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .elapsed {
    font-variant-numeric: tabular-nums;
    opacity: 0.6;
  }

  .spinner {
    width: 14px;
    height: 14px;
    border: 2px solid rgba(255, 255, 255, 0.2);
    border-top-color: var(--pane-active-border, #3a6df0);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
