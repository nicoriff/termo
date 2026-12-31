<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { t } from "$lib/i18n/i18n.svelte";
  import { uiState } from "$lib/core/ui-state.svelte";
  import { type AgentEngine, draftProject, type AgentSpec, type GeneratedProject, type Project } from "$lib/core/agents-client";
  import { aiEngine } from "./ai-engine.svelte";
  import AiEnginePicker from "./AiEnginePicker.svelte";
  import DailyLimit from "./DailyLimit.svelte";
  import { newTabOptions } from "$lib/layout/new-tab-options.svelte";
  import { sessionFolder, workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { collectTiles } from "$lib/layout/split-tree";
  import { agentsStore } from "./agents-store.svelte";
  import { AUTONOMY_TITLE_KEYS } from "./agent-spec";
  import { PROJECT_ICONS, estimatedRunsPerDay, memberConsoleAccess, newProject, projectWarnings } from "./project-spec";
  import { PROJECT_TEMPLATES, buildFromTemplate, templateDescription, templateName, type ProjectTemplate } from "./project-templates";
  import { ENGINE_NAMES } from "./orchestration-spec";
  import { engineModels } from "./engine-models.svelte";
  import SettingDropdown from "$lib/preferences/SettingDropdown.svelte";
  import { modelChoices } from "./model-choices";
  import { PEERS, inferSeats, modelFor, suggestFor, teamEngines, type Seat } from "./team-models";
  import ProjectGraph from "./ProjectGraph.svelte";
  import FolderField from "./FolderField.svelte";

  const editing = uiState.projectDialog?.project ?? null;

  const creatingTeam = uiState.projectDialog?.team ?? false;
  const newTitle = $derived(creatingTeam ? t("agents.teams.new") : t("agents.projects.dialog.titleNew"));

  function blankProject() {
    const value = newProject(crypto.randomUUID());
    if (creatingTeam) {
      value.isolated = true;
      value.icon = "🤝";
    }
    return value;
  }

  type Mode = "empty" | "template" | "ai";
  let mode = $state<Mode>(creatingTeam ? "template" : "empty");
  /** What's being set up: the project, and (from a template or AI) its team. */
  let project = $state<Project>(editing ? structuredClone($state.snapshot(editing)) : blankProject());
  let draft = $state<GeneratedProject | null>(null);
  let selected = $state<string | null>(null);
  let description = $state("");
  let generating = $state(false);
  let error = $state("");
  let saving = $state(false);
  let dialogEl: HTMLDivElement | undefined = $state();

  /** The folder the focused console is in, offered as the working folder. */
  const hereFolder = $derived.by(() => {
    const root = workspaceStore.root;
    if (!root) return null;
    const tile = collectTiles(root).find((candidate) => candidate.id === workspaceStore.focusedTileId);
    const active = tile?.sessions.find((session) => session.id === tile.activeSessionId);
    return active ? (sessionFolder(active) ?? null) : null;
  });

  /** Whose CLI drafts the team; null with no agent CLI installed. */
  const engine = $derived(aiEngine.value);
  const projectAgents = $derived(editing ? agentsStore.agentsOf(editing.id) : []);
  const reviewAgents = $derived(draft?.agents ?? []);
  const warnings = $derived(draft ? projectWarnings(project, reviewAgents) : []);
  const selectedAgent = $derived(reviewAgents.find((agent) => agent.id === selected) ?? null);

  onMount(() => {
    newTabOptions.refresh();
    // Here already by the time a template is picked: some take seconds.
    if (!editing) for (const id of PEERS) if (aiEngine.installed.includes(id)) engineModels.load(id);
    void tick().then(() => dialogEl?.querySelector<HTMLElement>("input, textarea")?.focus());
  });

  function close() {
    uiState.closeProjectDialog();
  }

  let search = $state("");
  const matches = $derived(PROJECT_TEMPLATES.filter((item) =>
    [t(templateName(item)), t(templateDescription(item))].join(" ").toLocaleLowerCase().includes(search.trim().toLocaleLowerCase()),
  ));
  const engines = Object.keys(ENGINE_NAMES) as AgentEngine[];

  /** What each member's place in the team asks for, and the members whose
   * engine or model the user already picked. */
  let seats = $state.raw(new Map<string, Seat>());
  let picked = new Set<string>();
  const spread = $derived(teamEngines(engine, aiEngine.installed, engineModels.lists));

  function propose(from: Map<string, Seat>) {
    picked = new Set();
    seats = from;
  }

  // Again when a CLI answers with its models, for the ones still untouched.
  $effect(() => {
    const suggested = [...seats].map(([id, seat]) => ({ id, to: suggestFor(seat, spread, engineModels.lists) }));
    untrack(() => {
      for (const { id, to } of suggested) {
        const member = draft?.agents.find((agent) => agent.id === id);
        if (!member || !to || picked.has(id)) continue;
        member.engine = to.engine;
        member.model = to.model;
      }
    });
  });

  // The lists of the engines in the team, whoever chose them.
  $effect(() => {
    for (const member of reviewAgents) engineModels.load(member.engine);
  });

  function chooseEngine(member: AgentSpec, to: AgentEngine) {
    picked.add(member.id);
    member.engine = to;
    member.model = modelFor(to, seats.get(member.id)?.weight ?? "balanced", engineModels.lists[to]);
  }

  function useTemplate(template: ProjectTemplate) {
    const built = buildFromTemplate(template, (key) => t(key), project.workDir || hereFolder || "", () =>
      crypto.randomUUID(),
    );
    for (const member of built.agents) member.engine = engine ?? member.engine;
    draft = { project: built.project, agents: built.agents, integrations: [], explanation: "" };
    project = built.project;
    propose(built.seats);
    selected = null;
  }

  async function generate() {
    if (!description.trim() || generating || !engine) return;
    generating = true;
    error = "";
    try {
      const generated = await draftProject(description.trim(), project.workDir, engine);
      draft = generated;
      project = generated.project;
      if (creatingTeam) project.isolated = true;
      propose(inferSeats(generated.agents, generated.project.entryAgentId));
      selected = null;
    } catch (reason) {
      error = String(reason);
    } finally {
      generating = false;
    }
  }

  function nameOf(agentId: string): string {
    return reviewAgents.find((agent) => agent.id === agentId)?.name ?? "";
  }

  async function save() {
    if (!project.name.trim()) {
      error = t("agents.projects.dialog.nameMissing");
      return;
    }
    saving = true;
    error = "";
    try {
      project.name = project.name.trim();
      if (draft) {
        const agents: AgentSpec[] = draft.agents.map((agent) => ({ ...agent, projectId: project.id }));
        await agentsStore.createProject(project, agents);
      } else {
        await agentsStore.saveProject(project);
      }
      agentsStore.showForProject(project.id);
      if (!editing) workspaceStore.openProject(project.id, project.name);
      close();
    } catch (reason) {
      error = String(reason);
    } finally {
      saving = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      close();
    } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      void save();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet settings(showTeam: boolean)}
  <label class="label" for="project-name">{t("agents.projects.dialog.name")}</label>
  <input id="project-name" class="field" placeholder={t("agents.projects.dialog.namePlaceholder")} bind:value={project.name} />
  <div class="label">{t("agents.projects.dialog.icon")}</div>
  <div class="icons">
    {#each PROJECT_ICONS as icon (icon)}
      <button class="icon-choice" class:selected={project.icon === icon} onclick={() => (project.icon = icon)}>{icon}</button>
    {/each}
  </div>
  <label class="label" for="project-goal">{t("agents.projects.dialog.goal")}</label>
  <textarea id="project-goal" class="field" rows="2" placeholder={t("agents.projects.dialog.goalPlaceholder")} bind:value={project.goal}
  ></textarea>
  <label class="label" for="project-folder">{t("agents.projects.dialog.workDir")}</label>
  <p class="hint">{t("agents.projects.dialog.workDirHint")}</p>
  <div class="row">
    <FolderField id="project-folder" placeholder={t("agents.projects.dialog.workDirPlaceholder")} bind:value={project.workDir} />
    {#if hereFolder}
      <button class="button small" title={hereFolder} onclick={() => (project.workDir = hereFolder!)}>
        {t("agents.wizard.engine.useHere")}
      </button>
    {/if}
  </div>
  {#if showTeam}
    <label class="toggle">
      <input type="checkbox" disabled={creatingTeam} bind:checked={project.isolated} />
      <span>
        <span class="toggle-title">{t("agents.projects.dialog.team")}</span>
        <span class="hint">{t("agents.projects.dialog.teamHint")}</span>
      </span>
    </label>
    {#if editing && project.isolated}
      <label class="toggle">
        <input type="checkbox" bind:checked={project.consoleMissions} />
        <span>
          <span class="toggle-title">{t("agents.teams.console")}</span>
          <span class="hint">{t("agents.teams.consoleHint")}</span>
        </span>
      </label>
      {#if project.consoleMissions}
        {#if projectAgents.some((member) => member.autonomy === "run")}
          <label class="toggle">
            <input type="checkbox" bind:checked={project.consolesMayRun} />
            <span>
              <span class="toggle-title">{t("agents.teams.consoleRun")}</span>
              <span class="hint">{t("agents.teams.consoleRunHint")}</span>
            </span>
          </label>
        {/if}
        {#each projectAgents as member (member.id)}
          {@const access = memberConsoleAccess(project, member)}
          <div class="hint">{access === "available" ? "✓" : "–"} {member.name} · {t(`agents.teams.access.${access}`)}</div>
        {/each}
      {/if}
    {/if}
    {#if editing}
      <label class="label" for="project-entry">{t("agents.projects.dialog.entry")}</label>
      <p class="hint">{t("agents.projects.dialog.entryHint")}</p>
      <SettingDropdown
        id="project-entry"
        width="100%"
        value={project.entryAgentId}
        options={[
          { value: "", label: t("agents.projects.dialog.entryNone") },
          ...projectAgents.map((agent) => ({ value: agent.id, label: `${agent.icon || "🤖"} ${agent.name}` })),
        ]}
        onpick={(id) => (project.entryAgentId = id)}
      />
    {/if}
    <DailyLimit bind:value={project.limits.maxRunsPerDay} />
  {/if}
{/snippet}

<div class="dialog-backdrop" transition:fade={{ duration: 140 }}></div>
<div class="dialog-anchor">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label={editing ? t("agents.projects.dialog.titleEdit") : newTitle}
    tabindex="-1"
    bind:this={dialogEl}
    transition:fly={{ y: -16, duration: 180, easing: cubicOut }}
    onpointerdown={(e) => e.stopPropagation()}
  >
    <header class="dialog-header">
      <span class="dialog-icon">{project.icon}</span>
      <div class="dialog-heading">
        <span class="dialog-title">
          {editing ? t("agents.projects.dialog.titleEdit") : draft ? t("agents.projects.review.title") : newTitle}
        </span>
        {#if project.name}<span class="dialog-sub">{project.name}</span>{/if}
      </div>
      <button class="close-button" aria-label={t("agents.wizard.cancel")} onclick={close}>
        <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1 1l8 8M9 1L1 9" stroke="currentColor" stroke-width="1.1" /></svg>
      </button>
    </header>

    <div class="dialog-body">
      {#if editing}
        {@render settings(true)}
      {:else if draft}
        <p class="explain">{t("agents.projects.review.explain")}</p>
        {#if draft.explanation}
          <div class="ai-note">
            <span class="ai-note-title">✨ {t("agents.projects.review.aiSays")}</span>
            {draft.explanation}
          </div>
        {/if}
        <div class="row">
          <input class="field" aria-label={t("agents.projects.dialog.name")} bind:value={project.name} />
        </div>
        <DailyLimit bind:value={project.limits.maxRunsPerDay} />
        <div class="label">{t("agents.teams.engines")}</div>
        <p class="hint">{t("agents.teams.enginesHint")}</p>
        {#each reviewAgents as member (member.id)}
          <div class="member-engine">
            <button class="member-name" class:chosen={selected === member.id} onclick={() => (selected = member.id)}>
              {member.icon} {member.name}
            </button>
            <SettingDropdown
              width="100%"
              label={member.name + " · " + t("agents.wizard.engine.engine")}
              value={member.engine}
              options={engines.map((id) => ({
                value: id,
                label: ENGINE_NAMES[id] + (aiEngine.installed.includes(id) ? "" : " · " + t("agents.wizard.engine.notInstalled")),
                disabled: !aiEngine.installed.includes(id),
              }))}
              onpick={(id) => chooseEngine(member, id)}
            />
            <SettingDropdown
              width="100%"
              label={member.name + " · " + t("agents.wizard.engine.model")}
              value={member.model}
              options={modelChoices(engineModels.lists[member.engine], member.model, t)}
              onpick={(model) => {
                picked.add(member.id);
                member.model = model;
              }}
            />
          </div>
        {/each}
        <ProjectGraph agents={reviewAgents} entryId={project.entryAgentId} {selected} onselect={(id) => (selected = selected === id ? null : id)} />
        {#each draft.agents as agent (agent.id)}
          {#if agent.id === selected}
          <div class="agent-detail">
            <div class="row">
              <input class="field" aria-label={t("agents.wizard.logic.name")} bind:value={agent.name} />
              <SettingDropdown
                width="150px"
                label={t("agents.wizard.engine.autonomy")}
                value={agent.autonomy}
                options={(["read", "edit", "run"] as const).map((level) => ({ value: level, label: t(AUTONOMY_TITLE_KEYS[level]) }))}
                onpick={(level) => (agent.autonomy = level)}
              />
              <label class="entry-choice">
                <input type="radio" name="entry" checked={project.entryAgentId === agent.id} onchange={() => (project.entryAgentId = agent.id)} />
                {t("agents.projects.review.makeEntry")}
              </label>
            </div>
            <label class="label" for="review-task">{t("agents.wizard.logic.task")}</label>
            <textarea id="review-task" class="field" rows="2" bind:value={agent.task}></textarea>
            <label class="label" for="review-logic">{t("agents.wizard.logic.instructions")}</label>
            <textarea id="review-logic" class="field mono" rows="6" bind:value={agent.instructions}></textarea>
            {#if agent.triggers.after}
              <p class="hint">⛓ {t("agents.next.after", { name: nameOf(agent.triggers.after.agentId) })}</p>
            {/if}
            {#if agent.collaboration.contacts.length > 0}
              <p class="hint">🤝 {agent.collaboration.contacts.map(nameOf).join(", ")}</p>
            {/if}
          </div>
          {/if}
        {/each}
        {#if !selectedAgent}
          <p class="hint">{t("agents.projects.review.clickNode")}</p>
        {/if}

        <div class="label">{t("agents.projects.review.warnings")}</div>
        {#each warnings as warning (warning.key + JSON.stringify(warning.params ?? {}))}
          <p class={warning.serious ? "warning" : "note"}>{warning.serious ? "⚠" : "ℹ"} {t(warning.key, warning.params)}</p>
        {:else}
          <p class="hint">{t("agents.projects.review.noWarnings")}</p>
        {/each}
        <p class="hint">{t("agents.projects.review.runsPerDay", { n: String(estimatedRunsPerDay(reviewAgents)) })}</p>
        {#if draft.integrations.length > 0}
          <div class="label">{t("agents.projects.review.integrations")}</div>
          <p class="hint">{t("agents.projects.review.integrationsHint")}</p>
          <ul class="integrations">
            {#each draft.integrations as integration (integration.agentId + integration.query)}
              <li><b>{nameOf(integration.agentId)}</b>: {integration.query} — {integration.why}</li>
            {/each}
          </ul>
        {/if}
      {:else}
        <div class="cards three">
          <button class="card" class:selected={mode === "empty"} onclick={() => (mode = "empty")}>
            <span class="card-title">📁 {t("agents.projects.dialog.empty")}</span>
            <span class="card-text">{t("agents.projects.dialog.emptyText")}</span>
          </button>
          <button class="card" class:selected={mode === "template"} onclick={() => (mode = "template")}>
            <span class="card-title">🧩 {t("agents.projects.dialog.template")}</span>
            <span class="card-text">{t("agents.projects.dialog.templateText")}</span>
          </button>
          <button class="card" class:selected={mode === "ai"} onclick={() => (mode = "ai")}>
            <span class="card-title">✨ {t("agents.projects.dialog.ai")}</span>
            <span class="card-text">{t("agents.projects.dialog.aiText")}</span>
          </button>
        </div>

        {#if mode === "empty"}
          {@render settings(true)}
        {:else if mode === "template"}
          <label class="label" for="template-folder">{t("agents.projects.dialog.workDir")}</label>
          <div class="row">
            <FolderField id="template-folder" placeholder={t("agents.projects.dialog.workDirPlaceholder")} bind:value={project.workDir} />
            {#if hereFolder}
              <button class="button small" title={hereFolder} onclick={() => (project.workDir = hereFolder!)}>
                {t("agents.wizard.engine.useHere")}
              </button>
            {/if}
          </div>
          <input type="search" class="field search" placeholder={t("agents.teams.search")}
            aria-label={t("agents.teams.search")} bind:value={search} />
          <div class="templates">
            {#each matches as template (template.id)}
              <button class="template" onclick={() => useTemplate(template)}>
                <span class="template-icon">{template.icon}</span>
                <span class="template-text">
                  <span class="card-title">{t(templateName(template))}</span>
                  <span class="card-text">{t(templateDescription(template))}</span>
                  <span class="template-meta">{t("agents.teams.members", { n: String(template.members.length) })}
                    · {[...new Set(template.members.map((member) => t(AUTONOMY_TITLE_KEYS[member.autonomy])))].join(" / ")}</span>
                </span>
              </button>
            {:else}
              <span class="hint">{t("agents.teams.noMatches")}</span>
            {/each}
          </div>
        {:else}
          <label class="label" for="project-ai">{t("agents.projects.dialog.aiDescribe")}</label>
          <textarea
            id="project-ai"
            class="field big"
            rows="5"
            placeholder={t("agents.projects.dialog.aiPlaceholder")}
            bind:value={description}
            disabled={generating}
          ></textarea>
          <label class="label" for="ai-folder">{t("agents.projects.dialog.workDir")}</label>
          <div class="row">
            <FolderField
              id="ai-folder"
              placeholder={t("agents.projects.dialog.workDirPlaceholder")}
              bind:value={project.workDir}
              disabled={generating}
            />
            {#if hereFolder}
              <button class="button small" title={hereFolder} disabled={generating} onclick={() => (project.workDir = hereFolder!)}>
                {t("agents.wizard.engine.useHere")}
              </button>
            {/if}
          </div>
          <AiEnginePicker id="project-engine" disabled={generating} />
          <div class="row">
            <button class="button primary" disabled={generating || !description.trim() || !engine} onclick={() => void generate()}>
              ✨ {t("agents.projects.dialog.generate")}
            </button>
            <span class="hint" class:working={generating}>
              {generating
                ? t("agents.projects.dialog.generating")
                : engine
                  ? t("agents.projects.dialog.aiHint")
                  : t("agents.aiEngine.none")}
            </span>
          </div>
        {/if}
      {/if}
    </div>

    <footer class="dialog-footer">
      {#if error}<span class="error">{error}</span>{:else}<span class="footer-hint">{t("agents.wizard.keysHint")}</span>{/if}
      {#if draft && !editing}
        <button class="button" onclick={() => ((draft = null), (project = blankProject()))}>
          {t("agents.wizard.back")}
        </button>
      {/if}
      <button class="button" onclick={close}>{t("agents.wizard.cancel")}</button>
      {#if editing || draft || mode === "empty"}
        <button class="button primary" disabled={saving} onclick={() => void save()}>
          {editing ? t("agents.wizard.save") : creatingTeam ? t("agents.teams.create") : t("agents.projects.dialog.create")}
        </button>
      {/if}
    </footer>
  </div>
</div>

<style>
  .dialog-backdrop {
    position: absolute;
    inset: 0;
    z-index: 399;
    background: rgba(0, 0, 0, 0.55);
  }

  .dialog-anchor {
    position: absolute;
    inset: 0;
    z-index: 400;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    pointer-events: none;
  }

  .dialog {
    pointer-events: auto;
    display: flex;
    flex-direction: column;
    width: min(860px, 94%);
    max-height: 88%;
    margin-top: 5vh;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 10px;
    background: var(--tabbar-active-bg-solid, #1e1e1e);
    color: var(--titlebar-fg, #d4d4d4);
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.5);
    font-size: 12.5px;
    outline: none;
    overflow: hidden;
  }

  .dialog-header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px 10px 18px;
    border-bottom: 1px solid var(--tabbar-border, #2a2a2a);
  }

  .dialog-icon {
    font-size: 22px;
  }

  .dialog-heading {
    flex: 1;
    display: flex;
    flex-direction: column;
  }

  .dialog-title {
    font-weight: 600;
    font-size: 14px;
  }

  .dialog-sub {
    font-size: 11.5px;
    opacity: 0.6;
  }

  .close-button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: inherit;
    opacity: 0.7;
    cursor: pointer;
  }

  .close-button svg {
    width: 11px;
    height: 11px;
  }

  .close-button:hover {
    opacity: 1;
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
  }

  .dialog-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px 22px 20px;
    scrollbar-width: thin;
  }

  .explain {
    margin: 0 0 12px;
    line-height: 1.55;
    opacity: 0.75;
  }

  .label {
    display: block;
    margin: 14px 0 5px;
    font-weight: 600;
  }

  .hint {
    margin: 0 0 6px;
    font-size: 11.5px;
    line-height: 1.5;
    opacity: 0.6;
  }

  .hint.working {
    margin: 0;
    animation: pulse 1.4s ease-in-out infinite;
  }

  .field {
    box-sizing: border-box;
    width: 100%;
    padding: 7px 9px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 6px;
    background: var(--terminal-bg, rgba(0, 0, 0, 0.25));
    color: inherit;
    font: inherit;
    resize: vertical;
    outline: none;
  }

  .field:focus {
    border-color: var(--pane-active-border, #3a6df0);
  }

  .field.big {
    font-size: 13.5px;
    line-height: 1.5;
  }

  .field.mono {
    font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
    font-size: 12px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 10px;
  }

  .row .field {
    flex: 1;
  }

  .icons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .icon-choice {
    width: 34px;
    height: 34px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 8px;
    background: transparent;
    font-size: 17px;
    cursor: pointer;
  }

  .icon-choice.selected,
  .card.selected {
    border-color: var(--pane-active-border, #3a6df0);
    background: var(--tab-focus-bg, rgba(58, 109, 240, 0.2));
  }

  .cards {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 8px;
    margin-bottom: 6px;
  }

  .card,
  .template {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 8px;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .card:hover,
  .template:hover {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.05));
  }

  .card-title {
    font-weight: 600;
  }

  .card-text {
    font-size: 11.5px;
    line-height: 1.45;
    opacity: 0.7;
  }

  .search { margin-top: 12px; }
  .template-meta { font-size: 11px; opacity: 0.75; margin-top: 4px; }
  .member-engine {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 6px;
    align-items: center;
    margin-bottom: 5px;
  }
  .member-engine > * { min-width: 0; }
  .member-name {
    text-align: left;
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow: hidden;
    font: inherit;
    color: inherit;
    border: none;
    cursor: pointer;
    background: transparent;
  }
  .member-name:hover, .member-name.chosen { text-decoration: underline; }

  .templates {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 14px;
  }

  .template {
    flex-direction: row;
    align-items: flex-start;
    gap: 10px;
  }

  .template-icon {
    font-size: 18px;
  }

  .template-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .toggle {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    margin-top: 14px;
    cursor: pointer;
  }

  .toggle input {
    margin-top: 2px;
  }

  .toggle > span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .toggle-title {
    font-weight: 600;
  }

  .ai-note {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 12px;
    padding: 10px 12px;
    border-left: 3px solid var(--pane-active-border, #3a6df0);
    border-radius: 6px;
    background: var(--tab-focus-bg, rgba(58, 109, 240, 0.12));
    line-height: 1.5;
  }

  .ai-note-title {
    font-weight: 600;
  }

  .agent-detail {
    margin-top: 10px;
    padding: 4px 12px 12px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 8px;
  }

  .entry-choice {
    display: flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
    font-size: 11.5px;
    cursor: pointer;
  }

  .warning,
  .note {
    margin: 6px 0 0;
    padding: 7px 10px;
    border-radius: 5px;
    font-size: 11.5px;
    line-height: 1.5;
  }

  .warning {
    border-left: 3px solid var(--warning-fg, #d7ba7d);
    background: rgba(215, 186, 125, 0.1);
  }

  .note {
    border-left: 3px solid var(--tabbar-border, #3a3a3a);
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.04));
  }

  .integrations {
    margin: 4px 0 0;
    padding-left: 18px;
    line-height: 1.6;
    font-size: 11.5px;
  }

  .button {
    padding: 6px 14px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .button.small {
    flex-shrink: 0;
    padding: 5px 10px;
    font-size: 11.5px;
  }

  .button:hover:not(:disabled) {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
  }

  .button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .button.primary {
    border-color: var(--pane-active-border, #3a6df0);
    background: var(--pane-active-border, #3a6df0);
    color: #fff;
  }

  .error {
    flex: 1;
    color: var(--error-fg, #f48771);
    overflow-wrap: anywhere;
  }

  .dialog-footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-top: 1px solid var(--tabbar-border, #2a2a2a);
  }

  .footer-hint {
    flex: 1;
    font-size: 11px;
    opacity: 0.45;
  }

  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
</style>
