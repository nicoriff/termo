<script lang="ts">
  import { appConfigStore } from "$lib/core/app-config.svelte";
  import { openPreferencesWindow } from "$lib/core/window-client";
  import { codexBypassTabs } from "$lib/ai-mode/codex-bypass.svelte";
  import { tabAgentSessions } from "$lib/ai-mode/tab-sessions.svelte";
  import { t } from "$lib/i18n/i18n.svelte";
  import { activeConsole } from "./active.svelte";

  /** The console in focus runs Codex with no approvals and no sandbox. Not
   * an item of the layout: a warning nobody should be able to arrange out
   * of the bar. */
  const tabId = $derived(activeConsole.console?.id ?? null);
  /** Codex is what runs there: the tab was opened as Codex, or its hooks say
   * so (Modo IA's status, or with Modo IA off, the conversation they
   * reported). */
  const runsCodex = $derived.by(() => {
    if (!tabId) return false;
    if (activeConsole.console?.agent?.tool === "codex" || activeConsole.tool === "codex") return true;
    return !appConfigStore.aiModeEnabled && tabAgentSessions.byTab[tabId]?.tool === "codex";
  });
  const shown = $derived(tabId !== null && runsCodex && codexBypassTabs.has(tabId));
</script>

{#if shown}
  <button
    class="status-item codex-bypass"
    title={t("statusBar.codexBypassHint")}
    onclick={() => void openPreferencesWindow("ai-tool-codex")}
  >
    <svg viewBox="0 0 16 16" width="11" height="11" aria-hidden="true">
      <path d="M8 1.5 15 14H1z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" />
      <path d="M8 6v3.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
      <circle cx="8" cy="11.8" r="0.95" fill="currentColor" />
    </svg>
    {t("statusBar.codexBypass")}
  </button>
{/if}

<style>
  :global(.status-bar) button.codex-bypass {
    flex-shrink: 0;
    padding: 1px 7px;
    border-radius: 3px;
    background: #c93c37;
    color: #fff;
    font-weight: 600;
    opacity: 1;
  }

  :global(.status-bar) button.codex-bypass:hover {
    background: #b3302c;
    text-decoration: none;
  }
</style>
