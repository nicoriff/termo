<script lang="ts">
  import { tick } from "svelte";
  import type { SidePanelId } from "./side-panel-layout";
  import { t } from "$lib/i18n/i18n.svelte";
  import { appConfigStore } from "$lib/core/app-config.svelte";
  import { formatKeybindingLabel, type ShortcutAction } from "$lib/core/shortcuts";
  import { isMac } from "$lib/core/platform";
  import { agentsStore } from "$lib/agents/agents-store.svelte";
  import { orchestrationStore } from "$lib/agents/orchestration-store.svelte";
  import { explorerStore } from "$lib/explorer/explorer-store.svelte";
  import { gitStore } from "$lib/git/git-store.svelte";
  import { harnessStore } from "$lib/harness/harness-store.svelte";
  import { tabGroupsStore } from "$lib/tab-groups/tab-groups-store.svelte";
  import { kanbanStore } from "$lib/kanban/kanban-store.svelte";
  import { sidePanelStore } from "./side-panel-store.svelte";
  import { startSectionDrag } from "./side-panel-drag";
  import { SIDE_PANEL_SECTIONS } from "./side-panel-sections";

  async function activate(id: SidePanelId, section?: "local" | "orchestration") {
    if (section) agentsStore.setSection(section);
    sidePanelStore.show(id);
    await tick();
    document.getElementById("side-tab-" + id)?.focus({ preventScroll: true });
  }

  /** What's working right now, shown on each button so it's noticed with the
   * panel closed: the agents' runs, and the orchestrations running. */
  const running = $derived(Object.values(agentsStore.lastRun).filter((run) => run.status === "running" && !agentsStore.teamMemberIds.has(run.agentId)).length);
  const orchestrating = $derived(orchestrationStore.all.filter((item) => item.status === "running").length);
  /** Questions from agents waiting on the user: they win the badge, on the
   * button of the section where they're answered (a run's, or a plan's). */
  const asked = $derived(orchestrationStore.waitingQuestions);
  const runAsked = $derived(agentsStore.questions.length - agentsStore.teamQuestions);
  const keys = (action: ShortcutAction) => formatKeybindingLabel(appConfigStore.getEffectiveShortcut(action), isMac);
  const localHint = $derived(`${t("agents.sections.local")} (${keys("toggleAgents")})`);
  const orchestrationHint = $derived(`${t("agents.sections.orchestration")} (${keys("toggleOrchestration")})`);
  const teamsHint = $derived(`${t("agents.teams.title")} (${keys("toggleTeams")})`);
  const explorerHint = $derived(`${t("explorer.toggle")} (${keys("toggleExplorer")})`);
  const gitHint = $derived(`${t("git.title")} (${keys("toggleGit")})`);
  const harnessHint = $derived(`${t("harness.title")} (${keys("toggleHarness")})`);
  const tabGroupsHint = $derived(`${t("tabGroups.title")} (${keys("toggleTabGroups")})`);
  const kanbanHint = $derived(`${t("kanban.title")} (${keys("toggleKanban")})`);
  const withDragHint = (hint: string) => `${hint}
${t("sidePanel.dragHint")}`;
  /** Files with anything to commit, in the repository of the tab in focus. */
  const changed = $derived(gitStore.counts.total);
</script>

<!-- Activity buttons always reveal their tool. -->
<nav class="activity-bar" aria-label={t("activityBar.label")}>
  <button
    class="activity-item"
    class:active={explorerStore.open}
    class:folded={!explorerStore.open && sidePanelStore.has("explorer")}
    title={withDragHint(explorerHint)}
    aria-label={explorerHint}
    aria-pressed={explorerStore.open}
    onclick={() => activate("explorer")}
      onpointerdown={(e) => startSectionDrag(e, "explorer", t(SIDE_PANEL_SECTIONS.explorer.title))}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path
        d="M3.5 18.5v-13h6l2 2.5h9v10.5z"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linejoin="round"
      />
      <path d="M7.5 12h9M7.5 15h6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
    </svg>
  </button>
  {#if appConfigStore.gitEnabled && appConfigStore.gitInActivityBar}
    <button
      class="activity-item"
      class:active={gitStore.open}
    class:folded={!gitStore.open && sidePanelStore.has("git")}
      title={withDragHint(gitHint)}
      aria-label={gitHint}
      aria-pressed={gitStore.open}
      onclick={() => activate("git")}
      onpointerdown={(e) => startSectionDrag(e, "git", t(SIDE_PANEL_SECTIONS.git.title))}
    >
      <!-- A branch leaving the trunk. -->
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M7.5 7.2v9.6M7.5 12.6c6.2 0 9-1.2 9-5.2" fill="none" stroke="currentColor" stroke-width="1.6" />
        <circle cx="7.5" cy="5.2" r="2.1" fill="none" stroke="currentColor" stroke-width="1.6" />
        <circle cx="7.5" cy="18.8" r="2.1" fill="none" stroke="currentColor" stroke-width="1.6" />
        <circle cx="16.5" cy="5.6" r="2.1" fill="none" stroke="currentColor" stroke-width="1.6" />
      </svg>
      {#if gitStore.running}
        <span class="activity-badge">…</span>
      {:else if changed > 0}
        <span class="activity-badge" title={t("git.changes.badge", { n: String(changed) })}>{changed > 99 ? "99+" : changed}</span>
      {/if}
    </button>
  {/if}
  <button
    class="activity-item"
    class:active={harnessStore.open}
    class:folded={!harnessStore.open && sidePanelStore.has("harness")}
    title={withDragHint(harnessHint)}
    aria-label={harnessHint}
    aria-pressed={harnessStore.open}
    onclick={() => activate("harness")}
      onpointerdown={(e) => startSectionDrag(e, "harness", t(SIDE_PANEL_SECTIONS.harness.title))}
  >
    <!-- Guardrails: the agent moves ahead, between the rules it works under. -->
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M3.5 20.5L8.5 3.5M20.5 20.5L15.5 3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
      <path d="M12 19V8.5M9.4 11.1L12 8.5l2.6 2.6" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    {#if harnessStore.status === "pending" || harnessStore.status === "draft"}
      <span class="activity-badge pending" title={t("harness.badge")}>!</span>
    {/if}
  </button>
  <button
    class="activity-item"
    class:active={tabGroupsStore.open}
    class:folded={!tabGroupsStore.open && sidePanelStore.has("tabGroups")}
    title={withDragHint(tabGroupsHint)}
    aria-label={tabGroupsHint}
    aria-pressed={tabGroupsStore.open}
    onclick={() => activate("tabGroups")}
      onpointerdown={(e) => startSectionDrag(e, "tabGroups", t(SIDE_PANEL_SECTIONS.tabGroups.title))}
  >
    <!-- A folder tab over a card: tabs kept together. -->
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="3" y="7" width="18" height="13" rx="2" fill="none" stroke="currentColor" stroke-width="1.6" />
      <path d="M3 10.5h18M7 7V4.5h6V7" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" />
    </svg>
    {#if tabGroupsStore.groups.length > 0}
      <span class="activity-badge">{tabGroupsStore.groups.length}</span>
    {/if}
  </button>
  {#if appConfigStore.aiModeEnabled}
    <button
      class="activity-item"
      class:active={kanbanStore.open}
    class:folded={!kanbanStore.open && sidePanelStore.has("kanban")}
      title={withDragHint(kanbanHint)}
      aria-label={kanbanHint}
      aria-pressed={kanbanStore.open}
      onclick={() => activate("kanban")}
      onpointerdown={(e) => startSectionDrag(e, "kanban", t(SIDE_PANEL_SECTIONS.kanban.title))}
    >
      <!-- A board split in columns, with its cards: fewer as they move along. -->
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <rect x="3" y="3.5" width="18" height="17" rx="2.4" fill="none" stroke="currentColor" stroke-width="1.6" />
        <path d="M9 3.5v17M15 3.5v17" stroke="currentColor" stroke-width="1.2" />
        <rect x="4.9" y="6.2" width="2.2" height="2.6" rx="0.6" fill="currentColor" />
        <rect x="4.9" y="10.2" width="2.2" height="2.6" rx="0.6" fill="currentColor" />
        <rect x="4.9" y="14.2" width="2.2" height="2.6" rx="0.6" fill="currentColor" />
        <rect x="10.9" y="6.2" width="2.2" height="2.6" rx="0.6" fill="currentColor" />
        <rect x="10.9" y="10.2" width="2.2" height="2.6" rx="0.6" fill="currentColor" />
        <rect x="16.9" y="6.2" width="2.2" height="2.6" rx="0.6" fill="currentColor" />
      </svg>
      {#if kanbanStore.needingYou > 0}
        <span class="activity-badge asking" title={kanbanStore.needingYou === 1 ? t("kanban.row.needsYouOne") : t("kanban.row.needsYou", { n: String(kanbanStore.needingYou) })}>!</span>
      {:else if kanbanStore.running > 0}
        <span class="activity-badge">{kanbanStore.running}</span>
      {/if}
    </button>
  {/if}
  {#if appConfigStore.aiModeEnabled && appConfigStore.agentsInActivityBar}
    <button
      class="activity-item"
      class:active={agentsStore.open && agentsStore.section === "local"}
      class:folded={!agentsStore.open && sidePanelStore.has("agents") && agentsStore.section === "local"}
      title={withDragHint(localHint)}
      aria-label={localHint}
      aria-pressed={agentsStore.open && agentsStore.section === "local"}
      onclick={() => activate("agents", "local")}
      onpointerdown={(e) => startSectionDrag(e, "agents", t(SIDE_PANEL_SECTIONS.agents.title))}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <rect x="4" y="7.5" width="16" height="12" rx="3.2" fill="none" stroke="currentColor" stroke-width="1.6" />
        <path d="M12 7.5V4.2" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
        <circle cx="12" cy="3.6" r="1.2" fill="currentColor" />
        <circle cx="9" cy="13" r="1.4" fill="currentColor" />
        <circle cx="15" cy="13" r="1.4" fill="currentColor" />
        <path d="M9.5 16.6h5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
      </svg>
      {#if runAsked > 0}
        <span class="activity-badge asking" title={t("agents.orchestration.questions.badge", { n: String(runAsked) })}>?</span>
      {:else if running > 0}
        <span class="activity-badge">{running}</span>
      {/if}
    </button>
    <button
      class="activity-item"
      class:active={agentsStore.teamsOpen}
      class:folded={!agentsStore.teamsOpen && sidePanelStore.has("teams")}
      title={withDragHint(teamsHint)}
      aria-label={teamsHint}
      aria-pressed={agentsStore.teamsOpen}
      onclick={() => activate("teams")}
      onpointerdown={(e) => startSectionDrag(e, "teams", t("agents.teams.title"))}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <g stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round">
        <circle cx="9" cy="8" r="3.5" />
        <path d="M2.5 20v-1.5a5 5 0 0 1 5-5h3a5 5 0 0 1 5 5V20M15.5 5a3.5 3.5 0 0 1 0 6.6M17.5 14a5 5 0 0 1 4 4.9V20" />
      </g>
      </svg>
      {#if agentsStore.teamQuestions}
        <span class="activity-badge asking" title={t("agents.orchestration.questions.badge", { n: String(agentsStore.teamQuestions) })}>?</span>
      {:else if agentsStore.teamRunning}
        <span class="activity-badge">{agentsStore.teamRunning}</span>
      {/if}
    </button>
    <button
      class="activity-item"
      class:active={agentsStore.open && agentsStore.section === "orchestration"}
      class:folded={!agentsStore.open && sidePanelStore.has("agents") && agentsStore.section === "orchestration"}
      title={withDragHint(orchestrationHint)}
      aria-label={orchestrationHint}
      aria-pressed={agentsStore.open && agentsStore.section === "orchestration"}
      onclick={() => activate("agents", "orchestration")}
      onpointerdown={(e) => startSectionDrag(e, "agents", t(SIDE_PANEL_SECTIONS.agents.title))}
    >
      <!-- An org chart: the orchestrator over its team. -->
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <rect x="8.5" y="2.8" width="7" height="5.4" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.6" />
        <rect x="2.6" y="15.8" width="6.2" height="5.4" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.6" />
        <rect x="15.2" y="15.8" width="6.2" height="5.4" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.6" />
        <path d="M12 8.2v3.8M5.7 15.8v-3.8h12.6v3.8" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" />
      </svg>
      {#if asked > 0}
        <span class="activity-badge asking" title={t("agents.orchestration.questions.badge", { n: String(asked) })}>?</span>
      {:else if orchestrating > 0}
        <span class="activity-badge">{orchestrating}</span>
      {/if}
    </button>
  {/if}
</nav>

<style>
  .activity-bar {
    flex-shrink: 0;
    width: 40px;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    padding-top: 4px;
    background: var(--tabbar-bg, #1e1e1e);
    border-right: 1px solid var(--tabbar-border, #2a2a2a);
  }

  .activity-item {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 40px;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--titlebar-fg, #d4d4d4);
    opacity: 0.55;
    cursor: pointer;
  }

  .activity-item svg {
    width: 21px;
    height: 21px;
  }

  .activity-item:hover {
    opacity: 0.9;
  }

  /* The open panel's button: full strength, with the accent on its edge. */
  .activity-item.active {
    opacity: 1;
  }

  /* In the side panel, folded or with the panel hidden: a fainter mark. */
  .activity-item.folded::before {
    content: "";
    position: absolute;
    top: 14px;
    bottom: 14px;
    left: 0;
    width: 2px;
    border-radius: 0 2px 2px 0;
    background: var(--pane-active-border, #3a6df0);
    opacity: 0.45;
  }

  .activity-item.active::before {
    content: "";
    position: absolute;
    top: 6px;
    bottom: 6px;
    left: 0;
    width: 2px;
    border-radius: 0 2px 2px 0;
    background: var(--pane-active-border, #3a6df0);
  }

  .activity-item:focus-visible {
    outline: 1px solid var(--pane-active-border, #3a6df0);
    outline-offset: -3px;
  }

  .activity-badge.pending {
    background: #d7a72a;
    color: #1e1e1e;
  }

  .activity-badge.asking {
    background: #d7a72a;
    color: #1e1e1e;
  }

  .activity-badge {
    position: absolute;
    right: 5px;
    bottom: 6px;
    min-width: 14px;
    height: 14px;
    padding: 0 3px;
    box-sizing: border-box;
    border-radius: 7px;
    background: var(--pane-active-border, #3a6df0);
    color: #fff;
    font-size: 9px;
    font-weight: 700;
    line-height: 14px;
    text-align: center;
  }
</style>
