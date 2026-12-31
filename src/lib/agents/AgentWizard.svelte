<script lang="ts">
  import { onMount, tick } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { t } from "$lib/i18n/i18n.svelte";
  import { gitStore } from "$lib/git/git-store.svelte";
  import { aiStatusStore } from "$lib/ai-mode/ai-status-store.svelte";
  import { defaultEngine, lastAgentEngine, rememberAgentEngine, identityFor, moveWorkDir, needsAccess, settingsSummary, taskSuggestions } from "./agent-creation";
  import { aiEngine } from "./ai-engine.svelte";
  import { uiState } from "$lib/core/ui-state.svelte";
  import {
    deleteAgent,
    draftAgent,
    agentsWebhook,
    forgetAgentSecrets,
    missingSecrets,
    setAgentSecret,
    onAgentRunEvent,
    agentModels,
    type AgentAutonomy,
    type AgentDraft,
    type AgentEngine,
    type McpServer,
    type ModelOption,
    type RunEvent,
  } from "$lib/core/agents-client";
  import AgentChoice from "./AgentChoice.svelte";
  import WorkingFolder from "./WorkingFolder.svelte";
  import FolderField from "./FolderField.svelte";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import IntegrationPicker from "./IntegrationPicker.svelte";
  import CustomConnectorForm from "./CustomConnectorForm.svelte";
  import GithubDeployPanel from "./GithubDeployPanel.svelte";
  import { AGENT_TEMPLATES, templateDraft, type AgentTemplate } from "./agent-templates";
  import { newTabOptions } from "$lib/layout/new-tab-options.svelte";
  import { listedTools } from "$lib/ai-mode/pattern-table";
  import { TOOL_DISPLAY_NAMES } from "$lib/ai-mode/tool-names";
  import { sessionFolder, workspaceStore } from "$lib/layout/workspace-store.svelte";
  import type { MessageKey } from "$lib/i18n/translate";
  import { agentsStore } from "./agents-store.svelte";
  import {
    AGENT_ICONS,
    AUTONOMY_TITLE_KEYS,
    applyDraft,
    secretsOf,
    newAgentSpec,
    outsideRisk,
    specProblems,
    stepProblems,
    strongerContacts,
    withoutEchoes,
  } from "./agent-spec";
  import AgentMarkdown from "./AgentMarkdown.svelte";
  import SettingDropdown from "$lib/preferences/SettingDropdown.svelte";
  import { modelChoices } from "./model-choices";


  const target = uiState.agentWizard!;
  const isNew = target.isNew;
  const spec = $state(target.spec ? structuredClone($state.snapshot(target.spec)) : newAgentSpec(crypto.randomUUID()));

  const problems = $derived(specProblems(spec));
  let showProblems = $state(false);
  let browsing = $state(false);
  let selectedTemplate = $state.raw<AgentTemplate | null>(null);
  let originalDraft: ReturnType<typeof captureDraft> | null = null;
  const shortcuts = $derived(taskSuggestions(spec.workDir, gitStore.root));
  let advanced = $state(false);
  let eventsOpen = $state(Boolean(spec.triggers.watch || spec.triggers.git || spec.triggers.webhook || spec.triggers.after));
  type Section = "tools" | "collaboration" | "git" | "limits";
  let panel = $state<Section | "github" | null>(target.github ? "github" : null);
  let writingGithub = $state(false);
  let engineOpen = $state(false);
  let instructionsOpen = $state(false);
  let testOpen = $state(false);
  let starting = $state(false);
  let autoName = !spec.name;
  let autoIcon = !spec.task;
  let manualEngine = $state(false);
  let requested = $state<AgentAutonomy>("read");
  let requestedWeb = $state(false);
  const schedule = $derived(spec.triggers.schedule);
  const triggerCount = $derived(Object.values(spec.triggers).filter(Boolean).length);
  const hasEvents = $derived(triggerCount > Number(Boolean(schedule)));
  const timing = $derived(triggerCount > 1 ? "multiple" : schedule?.kind ?? (eventsOpen ? "events" : "none"));
  const needsEvent = $derived(eventsOpen && triggerCount === 0);
  const proposedAccess = $derived(spec.gitRole === "fixer" && requested === "read" ? "edit" : requested);
  const offerAccess = $derived(needsAccess(spec.autonomy, proposedAccess));
  let saving = $state(false);
  let saveError = $state("");
  let dialogEl: HTMLDivElement | undefined = $state();

  // Optional live test.
  let testRunId = $state<string | null>(null);
  let testEvents = $state<RunEvent[]>([]);
  let testError = $state("");
  let testedOnce = false;
  const testRun = $derived(testRunId ? agentsStore.lastRun[spec.id] : null);
  const testRunning = $derived(testRun?.id === testRunId && testRun?.status === "running");

  /** The folder the focused console is in, offered as the working folder. */
  const active = workspaceStore.focusedSession;
  const hereFolder = active ? sessionFolder(active) ?? null : null;
  const fresh = isNew && !spec.task && !spec.name;
  if (fresh && !spec.workDir && hereFolder) spec.workDir = hereFolder;
  const terminalEngine = target.fromTerminal && active
    ? active.agent?.tool ?? aiStatusStore.byId[active.id]?.tool : null;
  const preferred = lastAgentEngine();

  $effect(() => {
    if (fresh && !manualEngine) {
      const engine = defaultEngine(aiEngine.installed, terminalEngine && installed(terminalEngine) ? terminalEngine : preferred);
      if (engine && spec.engine !== engine) chooseEngine(engine);
    }
  });

  const ENGINES: { id: AgentEngine; label: string; hint: MessageKey }[] = [
    { id: "claude", label: "Claude Code", hint: "agents.wizard.engine.claudeHint" },
    { id: "codex", label: "Codex", hint: "agents.wizard.engine.codexHint" },
    { id: "antigravity", label: "Antigravity CLI", hint: "agents.wizard.engine.antigravityHint" },
    { id: "copilot", label: "Copilot CLI", hint: "agents.wizard.engine.copilotHint" },
    { id: "grok", label: "Grok", hint: "agents.wizard.engine.grokHint" },
    { id: "opencode", label: "OpenCode", hint: "agents.wizard.engine.opencodeHint" },
    { id: "gemini", label: "Gemini CLI", hint: "agents.wizard.engine.geminiHint" },
  ];
  /** Gemini CLI only where it's installed, or for an agent that has it. */
  const engines = $derived(
    ENGINES.filter((engine) => listedTools(newTabOptions.agentClis).includes(engine.id) || spec.engine === engine.id),
  );

  const AUTONOMY: { id: AgentAutonomy; title: MessageKey; text: MessageKey }[] = [
    { id: "read", title: "agents.wizard.autonomy.readTitle", text: "agents.wizard.autonomy.readText" },
    { id: "edit", title: "agents.wizard.autonomy.editTitle", text: "agents.wizard.autonomy.editText" },
    { id: "run", title: "agents.wizard.autonomy.runTitle", text: "agents.wizard.autonomy.runText" },
  ];

  const WEEKDAY_KEYS: MessageKey[] = [
    "agents.wizard.triggers.days.sun",
    "agents.wizard.triggers.days.mon",
    "agents.wizard.triggers.days.tue",
    "agents.wizard.triggers.days.wed",
    "agents.wizard.triggers.days.thu",
    "agents.wizard.triggers.days.fri",
    "agents.wizard.triggers.days.sat",
  ];

  const installed = (engine: AgentEngine) => newTabOptions.agentClis?.[engine] !== false;

  /** The models each engine's CLI offers (loaded once; missing until then). */
  let models = $state<Partial<Record<AgentEngine, ModelOption[]>>>({});
  $effect(() => {
    const engine = spec.engine;
    if (!engineOpen || models[engine]) return;
    void agentModels(engine)
      .then((list) => (models[engine] = list))
      .catch(() => (models[engine] = []));
  });
  const engineModels = $derived(models[spec.engine] ?? []);
  const selectedModel = $derived(engineModels.find(model => model.id === spec.model)?.name ?? spec.model);

  /** A model belongs to its engine: switching engines drops one the other
   * doesn't have. */
  function chooseEngine(engine: AgentEngine) {
    if (spec.engine !== engine) spec.model = "";
    spec.engine = engine;
  }

  const GIT_ROLES = ["none", "reviewer", "fixer"] as const;

  function chooseGitRole(role: (typeof GIT_ROLES)[number]) {
    spec.gitRole = role;
  }

  /** Contacts and predecessors. In a team, only its own members; outside,
   * nobody who's in a team. */
  const teams = $derived(new Set(agentsStore.projects.filter((project) => project.isolated).map((project) => project.id)));
  const inTeam = $derived(teams.has(spec.projectId));
  /** Its team, when that is what opens it to consoles. */
  const sharedTeam = $derived(
    agentsStore.projects.find((project) =>
      project.id === spec.projectId && project.isolated && project.consoleMissions && !project.orchestrationId && !project.kanbanId),
  );
  const others = $derived(
    agentsStore.agents.filter(
      (other) =>
        other.id !== spec.id &&
        (inTeam || teams.has(other.projectId) ? other.projectId === spec.projectId : true),
    ),
  );
  const availableContacts = $derived(others.filter(other => !spec.collaboration.contacts.includes(other.id)));
  const stronger = $derived(strongerContacts(spec, others));
  function toggleContact(id: string, on: boolean) {
    const contacts = spec.collaboration.contacts.filter((contact) => contact !== id);
    spec.collaboration.contacts = on ? [...contacts, id] : contacts;
    if (!on && !stronger.length) spec.collaboration.allowEscalation = false;
  }

  const counts = $derived(settingsSummary(spec));
  const sections = $derived([
    {
      id: "tools",
      title: t("agents.wizard.toolsTitle"),
      value: spec.tools.mcp.some(server => secretsOf(server.name, missing).length)
        ? t("agents.wizard.needsKey") : enabledCount(counts.toolsCount),
    },
    { id: "collaboration", title: t("agents.wizard.collaboration"), value: enabledCount(counts.collaborationCount) },
    {
      id: "git",
      title: t("agents.wizard.gitTitle"),
      value: !spec.gitRole || spec.gitRole === "none" ? t("agents.wizard.none") : t(`agents.wizard.engine.gitRoles.${spec.gitRole}`),
    },
    { id: "limits", title: t("agents.wizard.limitsTitle"), value: (spec.limits.timeoutMin ?? "—") + " min" },
  ] as const);
  const panelTitle = $derived(panel === "github" ? "GitHub Actions" : sections.find(section => section.id === panel)?.title);

  function enabledCount(count: number) {
    return count ? t("agents.wizard.activeCount", { count: String(count) }) : t("agents.wizard.disabled");
  }

  function openSection(section: Section) {
    advanced = true;
    panel = section;
    void tick().then(() => dialogEl?.querySelector<HTMLButtonElement>(".settings .back")?.focus());
  }

  function backToEditor() {
    if (picking) {
      picking = null;
      return;
    }
    const previous = panel;
    panel = null;
    void tick().then(() => dialogEl?.querySelector<HTMLButtonElement>('[data-section="' + previous + '"]')?.focus());
  }

  // Optional AI draft.
  let drafting = $state(false);
  const busy = $derived(saving || drafting || starting || testRunning || writingGithub);
  let draftError = $state("");
  /** The AI's word on its choices, shown until the user moves on. */
  let draftNote = $state("");
  let suggestions = $state<AgentDraft["integrations"]>([]);
  /** The agent's secrets with no value on this machine (an imported agent),
   * and what's being typed for each. */
  let missing = $state<string[]>([]);
  let secretDrafts = $state<Record<string, string>>({});
  void missingSecrets(spec.id, $state.snapshot(spec.secrets)).then((names) => (missing = names)).catch(() => {});

  async function storeSecret(name: string) {
    const value = secretDrafts[name];
    if (!value) return;
    try {
      await setAgentSecret(spec.id, name, value);
      missing = missing.filter((other) => other !== name);
      delete secretDrafts[name];
    } catch (reason) {
      saveError = String(reason);
    }
  }

  /** The local webhook: its address and a ready-made call. */
  let webhookInfo = $state<{ port: number; listening: boolean } | null>(null);
  void agentsWebhook()
    .then((info) => (webhookInfo = info))
    .catch(() => {});
  let copiedCurl = $state(false);
  const curlExample = $derived(
    spec.triggers.webhook
      ? `curl -X POST -H "Authorization: Bearer ${spec.triggers.webhook.token}" -d "…" http://127.0.0.1:${webhookInfo?.port ?? 47821}/agents/${spec.id}/run`
      : "",
  );

  /** A webhook token: long and random, like a password. */
  function newToken(): string {
    return crypto.randomUUID().replaceAll("-", "") + crypto.randomUUID().replaceAll("-", "");
  }

  async function copyCurl() {
    await writeText(curlExample).catch(() => {});
    copiedCurl = true;
    setTimeout(() => (copiedCurl = false), 1500);
  }

  /** Text from outside reaching an agent that can act on it (see
   * agent-spec.ts `outsideRisk`). */
  const risk = $derived(outsideRisk(spec));

  /** Which way of adding an integration is open, if any. */
  let picking = $state<"registry" | "custom" | null>(null);

  /** Every secret stored while the wizard is open, kept or not. */
  const addedSecrets: string[] = [];

  function updateTask(task: string) {
    const previous = spec.task;
    spec.task = task;
    const identity = identityFor(task);
    if (autoName) spec.name = identity.name;
    if (autoIcon) spec.icon = identity.icon;
    if (fresh || spec.description === previous) spec.description = task.trim();
    if (!task.trim() && fresh) {
      autoName = autoIcon = true;
      requested = "read";
      requestedWeb = false;
      spec.name = "";
      spec.icon = AGENT_ICONS[0];
    }
    draftNote = "";
    draftError = "";
  }

  function propose(candidate: typeof spec) {
    requested = candidate.autonomy;
    requestedWeb = candidate.tools.web;
    if (autoName) spec.name = candidate.name;
    if (autoIcon) spec.icon = candidate.icon;
    spec.task = candidate.task;
    spec.instructions = candidate.instructions;
    if (fresh || candidate.triggers.schedule) spec.triggers.schedule = candidate.triggers.schedule;
    spec.description = candidate.description;
    autoName = autoIcon = false;
  }

  async function buildWithAi() {
    if (!spec.task.trim() || busy || !installed(spec.engine)) return;
    drafting = true;
    draftError = "";
    try {
      const draft = await draftAgent(spec.task.trim(), spec.workDir, spec.engine);
      const candidate = $state.snapshot(spec);
      candidate.description = spec.task.trim();
      applyDraft(candidate, draft);
      propose(candidate);
      suggestions = draft.integrations;
      draftNote = draft.explanation;
      instructionsOpen = Boolean(spec.instructions);
      if (suggestions.length) openSection("tools");
    } catch (reason) {
      draftError = String(reason);
    } finally {
      drafting = false;
    }
  }

  function captureDraft() {
    return {
      spec: $state.snapshot(spec), autoName, autoIcon, manualEngine, eventsOpen,
      requested, requestedWeb, draftNote, draftError, suggestions: $state.snapshot(suggestions),
      instructionsOpen, advanced,
    };
  }

  function showGallery(open: boolean) {
    browsing = open;
    void tick().then(() => {
      const selector = open ? (selectedTemplate ? ".template.selected" : ".template") : ".browse";
      dialogEl?.querySelector<HTMLElement>(selector)?.focus();
    });
  }

  function useTemplate(chosen: AgentTemplate) {
    if (chosen === selectedTemplate) {
      showGallery(false);
      return;
    }
    originalDraft ??= captureDraft();
    Object.assign(spec, templateDraft(originalDraft.spec, chosen, t, hereFolder));
    selectedTemplate = chosen;
    manualEngine = originalDraft.manualEngine;
    autoName = autoIcon = false;
    eventsOpen = Boolean(spec.triggers.watch);
    requested = chosen.autonomy;
    requestedWeb = chosen.web;
    draftNote = draftError = saveError = "";
    suggestions = [];
    instructionsOpen = advanced = testOpen = showProblems = false;
    browsing = false;
    void tick().then(() => dialogEl?.querySelector<HTMLTextAreaElement>("#agent-task")?.focus());
  }

  function removeTemplate() {
    if (!originalDraft) return;
    Object.assign(spec, originalDraft.spec);
    ({ autoName, autoIcon, manualEngine, eventsOpen, requested, requestedWeb,
      draftNote, draftError, suggestions, instructionsOpen, advanced } = originalDraft);
    originalDraft = null;
    selectedTemplate = null;
    testOpen = showProblems = false;
    saveError = "";
    void tick().then(() => dialogEl?.querySelector<HTMLTextAreaElement>("#agent-task")?.focus());
  }

  function frequency(template: AgentTemplate): string {
    if (template.watch) return t("agents.wizard.idea.watch");
    const plan = template.schedule;
    if (!plan) return t("agents.wizard.manual");
    if (plan.kind === "interval") return t("agents.wizard.idea.perMinutes", { minutes: String(plan.minutes) });
    const days = plan.weekdays.join() === "1,2,3,4,5"
      ? t("agents.wizard.idea.workdays")
      : plan.weekdays.map((day) => t(WEEKDAY_KEYS[day])).join(", ");
    return [days, plan.at].filter(Boolean).join(" ");
  }

  function addIntegration(server: McpServer, secrets: string[]) {
    spec.tools.mcp = [...spec.tools.mcp.filter((existing) => existing.name !== server.name), server];
    spec.secrets = [...new Set([...spec.secrets, ...secrets])];
    addedSecrets.push(...secrets);
    picking = null;
  }

  function removeIntegration(name: string) {
    spec.tools.mcp = spec.tools.mcp.filter((server) => server.name !== name);
    // Only dropped from the keychain once the agent is saved without it.
    const gone = secretsOf(name, spec.secrets);
    spec.secrets = spec.secrets.filter((secret) => !gone.includes(secret));
  }

  /** The secrets the agent had when the wizard opened. */
  const savedSecrets = [...(target.spec?.secrets ?? [])];

  onMount(() => {
    newTabOptions.refresh();
    void tick().then(() => dialogEl?.querySelector<HTMLElement>(target.github ? ".settings button" : "#agent-task")?.focus());
    let unlisten: (() => void) | null = null;
    let disposed = false;
    void onAgentRunEvent((stepEvent) => {
      if (stepEvent.agentId !== spec.id || stepEvent.runId !== testRunId) return;
      testEvents = [...testEvents, stepEvent.event];
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  function valid() {
    showProblems = true;
    if (stepProblems("engine", spec).length) openSection("limits");
    if (stepProblems("triggers", spec).length && hasEvents) eventsOpen = true;
    return !needsEvent && !problems.length;
  }

  async function close() {
    if (saving || starting || writingGithub) return;
    if (testRunning) await agentsStore.stop(spec.id);
    // A new agent that was only tried out leaves no trace.
    if (isNew && testedOnce && !agentsStore.agents.some((agent) => agent.id === spec.id)) {
      void deleteAgent(spec.id).catch(() => {});
    }
    // Secrets stored during this session that nothing saved refers to.
    const created = [...new Set([...spec.secrets, ...addedSecrets])].filter((name) => !savedSecrets.includes(name));
    void forgetAgentSecrets(spec.id, created).catch(() => {});
    uiState.closeAgentWizard();
  }

  async function save() {
    if (busy || (!target.github && !valid())) return;
    saving = true;
    saveError = "";
    try {
      spec.name = spec.name.trim();
      await agentsStore.save(spec);
      if (!target.github && installed(spec.engine)) rememberAgentEngine(spec.engine);
      const unused = [...new Set([...savedSecrets, ...addedSecrets])].filter((name) => !spec.secrets.includes(name));
      void forgetAgentSecrets(spec.id, unused).catch(() => {});
      agentsStore.showForProject(spec.projectId);
      uiState.closeAgentWizard();
    } catch (reason) {
      saveError = String(reason);
    } finally {
      saving = false;
    }
  }

  async function test() {
    if (busy || !valid()) return;
    testOpen = starting = true;
    testRunId = null;
    void tick().then(() => dialogEl?.querySelector(".test-log")?.scrollIntoView({ block: "nearest" }));
    testError = "";
    testEvents = [];
    try {
      const started = await agentsStore.run(spec, "test");
      testedOnce = true;
      testRunId = started.id;
    } catch (reason) {
      testError = String(reason);
    } finally {
      starting = false;
    }
  }

  function selectTiming(kind: string) {
    if (kind === "none") {
      spec.triggers = { schedule: null, watch: null, git: null, webhook: null, after: null };
      eventsOpen = false;
      return;
    }
    if (kind === "events") {
      eventsOpen = true;
      return;
    }
    if (!hasEvents) eventsOpen = false;
    if (kind === (spec.triggers.schedule?.kind ?? "none")) return;
    if (kind === "interval") spec.triggers.schedule = { kind: "interval", minutes: 60 };
    else spec.triggers.schedule = { kind: "daily", at: "09:00", weekdays: [] };
  }

  function toggleDay(day: number) {
    const schedule = spec.triggers.schedule;
    if (schedule?.kind !== "daily") return;
    schedule.weekdays = schedule.weekdays.includes(day)
      ? schedule.weekdays.filter((d) => d !== day)
      : [...schedule.weekdays, day].sort();
  }

  function onKeydown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      if (panel && panel !== "github") backToEditor();
      else if (browsing) showGallery(false);
      else void close();
    } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      if (panel && panel !== "github") return;
      if (!browsing) void save();
    }
  }
</script>

<!-- On the window rather than the dialog: a button that swaps out under the
     pointer (Try it → Stop) drops focus to <body>, and the keys still have
     to work then. -->
<svelte:window onkeydown={onKeydown} />

{#snippet info(text: string)}
  <details class="info">
    <summary>{t("agents.wizard.details")}</summary>
    <p class="hint">{text}</p>
  </details>
{/snippet}

{#snippet chevron()}
  <svg class="fold-chevron" viewBox="0 0 6 10" width="6" height="10" aria-hidden="true">
    <path d="M1 1l4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.2" />
  </svg>
{/snippet}

<div class="wizard-backdrop" transition:fade={{ duration: 140 }}></div>
<div class="wizard-anchor">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="wizard"
    class:browsing
    class:in-settings={!!panel}
    role="dialog"
    aria-modal="true"
    aria-label={panel ? panelTitle : browsing ? t("agents.wizard.idea.templates") : isNew ? t("agents.wizard.titleNew") : t("agents.wizard.titleEdit")}
    tabindex="-1"
    bind:this={dialogEl}
    transition:fly={{ y: -16, duration: 180, easing: cubicOut }}
    onpointerdown={(e) => e.stopPropagation()}
  >
    {#if browsing}
      <header class="wizard-header gallery">
        <button class="button" onclick={() => showGallery(false)}>← {t("agents.wizard.back")}</button>
        <span class="wizard-title">{t("agents.wizard.idea.templates")}</span>
        <span class="fold-count">{AGENT_TEMPLATES.length}</span>
      </header>
      <div class="editor gallery">
        <p class="gallery-intro">{t("agents.wizard.idea.choose")}</p>
        <div class="templates">
          {#each AGENT_TEMPLATES as template (template.id)}
            <button class="template" class:selected={template === selectedTemplate}
              aria-pressed={template === selectedTemplate} onclick={() => useTemplate(template)}>
              <span class="card-title"><span class="template-icon">{template.icon}</span>{t(template.name)}</span>
              <span class="card-text">{t(template.description)}</span>
              <span class="metadata">
                <span>{t(AUTONOMY_TITLE_KEYS[template.autonomy])}</span>
                <span>{frequency(template)}</span>
                {#if template.web}<span>{t("agents.wizard.tools.web")}</span>{/if}
              </span>
            </button>
          {/each}
        </div>
      </div>
    {/if}

    {#if panel}
      <header class="wizard-header settings">
        {#if panel !== "github"}
          <button class="button back" onclick={backToEditor}>← {t("agents.wizard.back")}</button>
        {/if}
        <span class="wizard-title">{panelTitle}{panel === "github" ? " · " + spec.name : ""}</span>
      </header>
      <div class="editor settings">
        {#if panel === "tools"}
          <section class="group">
            <div class="group-title">{t("agents.wizard.tools.internet")}</div>
            <div class="option" class:on={spec.tools.web}>
              <label class="toggle">
                <input type="checkbox" bind:checked={spec.tools.web} />
                <span>
                  <span class="toggle-title">{t("agents.wizard.tools.web")}</span>
                  <span class="hint">{t("agents.wizard.tools.webHint")}</span>
                </span>
              </label>
            </div>
          </section>

          <section class="group">
          <div class="group-title">{t("agents.wizard.tools.integrations")}</div>
          <p class="group-hint">{t("agents.wizard.tools.integrationsHint")}</p>
          {#each spec.tools.mcp as server (server.name)}
            <div class="integration">
              <span class="contact-name">🔌 {server.name}</span>
              <span class="hint">{t(secretsOf(server.name, missing).length ? "agents.wizard.needsKey" : "agents.wizard.configured")}</span>
              <button class="link" onclick={() => removeIntegration(server.name)}>{t("agents.integrations.remove")}</button>
            </div>
            {#each secretsOf(server.name, missing) as name (name)}
              <!-- An imported agent, or a keychain that lost the value: the
                   integration can't authenticate until it's entered here. -->
              <div class="missing-secret">
                <span class="hint">🔒 {t("agents.integrations.missingSecret", { name })}</span>
                <div class="row">
                  <input class="field" type="password" bind:value={secretDrafts[name]} />
                  <button class="button" disabled={!secretDrafts[name]} onclick={() => void storeSecret(name)}>
                    {t("agents.integrations.saveSecret")}
                  </button>
                </div>
              </div>
            {/each}
          {/each}
          {#if picking === "registry"}
            <IntegrationPicker agentId={spec.id} {suggestions} onadd={addIntegration} oncancel={() => (picking = null)} />
          {:else if picking === "custom"}
            <CustomConnectorForm agentId={spec.id} onadd={addIntegration} oncancel={() => (picking = null)} />
          {:else}
            <div class="row">
              <button class="button" onclick={() => (picking = "registry")}>+ {t("agents.integrations.addOne")}</button>
              <button class="button" onclick={() => (picking = "custom")}>+ {t("agents.custom.addOwn")}</button>
            </div>
            {#if suggestions.length > 0}
              <p class="hint note">✨ {t("agents.integrations.aiSuggests", { list: suggestions.map((s) => s.query).join(", ") })}</p>
            {/if}
          {/if}
          </section>
        {:else if panel === "collaboration"}
          <section class="group">
            <div class="group-title">{t("agents.wizard.tools.you")}</div>
            <div class="option" class:on={spec.collaboration.askUser ?? false}>
              <label class="toggle">
                <input
                  type="checkbox"
                  checked={spec.collaboration.askUser ?? false}
                  onchange={(e) => (spec.collaboration.askUser = e.currentTarget.checked)}
                />
                <span>
                  <span class="toggle-title">{t("agents.wizard.tools.askUser")}</span>
                  <span class="hint">{t("agents.wizard.askNote")}</span>
                </span>
              </label>
              {@render info(t("agents.wizard.tools.askUserHint"))}
            </div>
          </section>

          <section class="group">
            <div class="group-title">{t("agents.wizard.tools.consoles")}</div>
            <div class="option" class:on={!!sharedTeam || (spec.collaboration.fromConsoles ?? false)}>
              <label class="toggle">
                <input
                  type="checkbox"
                  checked={!!sharedTeam || (spec.collaboration.fromConsoles ?? false)}
                  disabled={!!sharedTeam}
                  onchange={(e) => (spec.collaboration.fromConsoles = e.currentTarget.checked)}
                />
                <span>
                  <span class="toggle-title">{t("agents.wizard.tools.fromConsoles")}</span>
                  <span class="hint">
                    {sharedTeam ? t("agents.wizard.tools.fromTeam", { team: sharedTeam.name }) : t("agents.wizard.consoleNote")}
                  </span>
                </span>
              </label>
              {@render info(t("agents.wizard.tools.fromConsolesHint"))}
              {#if !sharedTeam && spec.collaboration.fromConsoles && spec.autonomy === "run"}
                <div class="option-body">
                  <label class="toggle warn">
                    <input
                      type="checkbox"
                      checked={spec.collaboration.consolesMayRun ?? false}
                      onchange={(e) => (spec.collaboration.consolesMayRun = e.currentTarget.checked)}
                    />
                    <span>
                      <span class="toggle-title">{t("agents.wizard.tools.consolesMayRun")}</span>
                      <span class="hint">{t("agents.wizard.tools.consolesMayRunHint")}</span>
                    </span>
                  </label>
                </div>
              {/if}
            </div>
          </section>
          <section class="group">
            <div class="group-title">{t("agents.wizard.tools.team")}</div>
            {#if inTeam}<p class="hint">{t("agents.wizard.tools.teamOnly")}</p>{/if}
            <div class="option" class:on={spec.collaboration.board}>
              <label class="toggle">
                <input type="checkbox" bind:checked={spec.collaboration.board} />
                <span>
                  <span class="toggle-title">{t("agents.wizard.tools.board")}</span>
                  <span class="hint">{t("agents.wizard.tools.boardHint")}</span>
                </span>
              </label>
            </div>
            <div class="row contacts">
              <label for="add-contact" class="group-title">{t("agents.wizard.allowed")}</label>
              <SettingDropdown
                id="add-contact"
                grow
                disabled={!availableContacts.length}
                value=""
                placeholder={"+ " + t("agents.wizard.addContact")}
                options={availableContacts.map((other) => ({
                  value: other.id,
                  label: `${other.icon} ${other.name} · ${t(AUTONOMY_TITLE_KEYS[other.autonomy])}`,
                }))}
                onpick={(id) => toggleContact(id, true)}
              />
            </div>
            {#each spec.collaboration.contacts as id (id)}
              {@const other = others.find(agent => agent.id === id)}
              <div class="integration contact">
                <span class="contact-name">{other?.icon || "🤖"} {other?.name || id}</span>
                {#if other}
                  <span class="hint contact-level">{t(AUTONOMY_TITLE_KEYS[other.autonomy])}{#if !other.enabled} · {t("agents.wizard.tools.paused")}{/if}</span>
                {/if}
                <button class="link" onclick={() => toggleContact(id, false)}>{t("agents.integrations.remove")}</button>
              </div>
            {/each}
            {#if !others.length}<p class="hint">{t("agents.wizard.tools.noOthers")}</p>{/if}
            {#if stronger.length > 0}
              <div class="option" class:on={spec.collaboration.allowEscalation}>
                <label class="toggle">
                  <input type="checkbox" bind:checked={spec.collaboration.allowEscalation} />
                  <span>
                    <span class="toggle-title">{t("agents.wizard.tools.escalation")}</span>
                    <span class="hint">
                      {t("agents.wizard.tools.escalationHint", { names: stronger.map((agent) => agent.name).join(", ") })}
                    </span>
                  </span>
                </label>
              </div>
            {/if}
            {@render info(t("agents.wizard.tools.teamHint"))}
          </section>
        {:else if panel === "git"}
        <section class="group">
          <div class="group-title">{t("agents.wizard.engine.gitRole")}</div>
          <p class="group-hint">{t("agents.wizard.engine.gitRoleHint")}</p>
          <div class="chips">
            {#each GIT_ROLES as role (role)}
              <button class="chip" class:selected={(spec.gitRole ?? "none") === role} onclick={() => chooseGitRole(role)}>
                {t(`agents.wizard.engine.gitRoles.${role}`)}
              </button>
            {/each}
          </div>
          {#if spec.gitRole === "reviewer"}
            <p class="group-hint">{t("agents.wizard.engine.gitRoleReviewer")}</p>
          {:else if spec.gitRole === "fixer"}
            <p class="group-hint">{t("agents.wizard.engine.gitRoleFixer")}</p>
            {#if spec.autonomy === "read"}
              <p class="warning">⚠ {t("agents.wizard.engine.gitRoleFixerNeedsEdit")}</p>
            {/if}
          {/if}
        </section>
        {:else if panel === "limits"}
          <div class="row">
            <label class="label inline" for="agent-timeout">{t("agents.wizard.engine.timeout")}</label>
            <input id="agent-timeout" class="field narrow" type="number" min="1" bind:value={spec.limits.timeoutMin} />
            <span class="hint">{t("agents.wizard.engine.minutes")}</span>
          </div>
          {#if stepProblems("engine", spec).length}
            <p class="error" role="alert">{t("agents.wizard.problems.timeout")}</p>
          {/if}
        {:else if panel === "github"}
          <GithubDeployPanel {spec} bind:writing={writingGithub} />
        {/if}
        {#if saveError}<p class="error" role="alert">{saveError}</p>{/if}
      </div>
      <footer class="wizard-footer settings">
        {#if panel === "github"}
          <button class="button" disabled={busy} onclick={() => void close()}>{t("agents.wizard.cancel")}</button>
          <button class="button primary" disabled={busy} onclick={() => void save()}>{t("agents.wizard.save")}</button>
        {:else}
          <button class="button primary" disabled={!!picking || (panel === "limits" && !!stepProblems("engine", spec).length)}
            onclick={backToEditor}>{t("agents.wizard.done")}</button>
        {/if}
      </footer>
    {/if}
    <header class="wizard-header">
      <AgentChoice icon title={t("agents.wizard.idea.icon")} text={spec.icon} disabled={busy}>
        {#snippet children(dismiss)}
          <div class="icons">
            {#each AGENT_ICONS as icon (icon)}
              <button class="icon-choice" class:selected={spec.icon === icon} aria-pressed={spec.icon === icon}
                onclick={() => { autoIcon = false; spec.icon = icon; dismiss(); }}>{icon}</button>
            {/each}
          </div>
        {/snippet}
      </AgentChoice>
      <div class="wizard-heading">
        <span class="wizard-title">{isNew ? t("agents.wizard.titleNew") : t("agents.wizard.titleEdit")}</span>
        {#if spec.name}<span class="wizard-sub">{spec.name}</span>{/if}
      </div>
      <button class="close-button" aria-label={t("agents.wizard.cancel")} onclick={() => void close()}>
        <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1 1l8 8M9 1L1 9" stroke="currentColor" stroke-width="1.1" /></svg>
      </button>
    </header>

    <div class="editor">
      <fieldset disabled={busy}>
        <h2><label for="agent-task">{t("agents.wizard.idea.title")}</label></h2>
        <div class="composer">
          <textarea id="agent-task" class="field big" rows="4" placeholder={t("agents.wizard.idea.placeholder")}
            value={spec.task} oninput={(e) => updateTask(e.currentTarget.value)}></textarea>
          <div class="chips">
            <WorkingFolder bind:value={() => spec.workDir, (path) => moveWorkDir(spec, path)} here={hereFolder}
              project={agentsStore.projects.find(project => project.id === spec.projectId)?.workDir} />
            <AgentChoice title={t("agents.wizard.engine.engine")} bind:opened={engineOpen}
              text={[TOOL_DISPLAY_NAMES[spec.engine], selectedModel].filter(Boolean).join(" · ")}>
              {#snippet children(dismiss)}
                <div class="engine-list">
                  {#each engines as engine}
                    <button class="engine-item" disabled={!installed(engine.id)} aria-pressed={spec.engine === engine.id}
                      title={t(installed(engine.id) ? engine.hint : "agents.wizard.engine.notInstalled")}
                      onclick={() => { manualEngine = true; chooseEngine(engine.id); }}>
                      <span>{spec.engine === engine.id ? "✓" : ""}</span>{engine.label}{engine.id === "gemini" ? ` ${t("agents.wizard.engine.legacy")}` : ""}
                    </button>
                  {/each}
                </div>
                <div class="row">
                  <label class="label inline" for="agent-model">{t("agents.wizard.engine.model")}</label>
                  <SettingDropdown id="agent-model" grow value={spec.model}
                    options={modelChoices(engineModels, spec.model, t)} onpick={(model) => (spec.model = model)} />
                </div>
                {#if models[spec.engine] && engineModels.length === 0}
                  <p class="hint">{t("agents.wizard.engine.modelsMissing", { engine: TOOL_DISPLAY_NAMES[spec.engine] })}</p>
                {/if}
                <div class="row end">
                  <button class="button" onclick={dismiss}>{t("agents.wizard.done")}</button>
                </div>
              {/snippet}
            </AgentChoice>
            <SettingDropdown pill width="auto" label={t("agents.wizard.engine.autonomy")} value={spec.autonomy}
              options={AUTONOMY.map((level) => ({ value: level.id, label: t(level.title), title: t(level.text) }))}
              onpick={(level) => {
                spec.autonomy = level;
                requested = "read";
              }} />
            <button class="button ai" disabled={!spec.task.trim() || !installed(spec.engine)} onclick={() => void buildWithAi()}>
              ✨ {t("agents.wizard.idea.buildWithAi")}
            </button>
          </div>
        </div>
        {#if spec.engine === "gemini"}
          <p class="warning">
            {t("agents.wizard.engine.geminiReplaced")}
            {#if installed("antigravity")}
              <button class="link" onclick={() => { manualEngine = true; chooseEngine("antigravity"); }}>{t("agents.wizard.engine.moveToAntigravity")}</button>
            {:else}
              {t("agents.wizard.engine.antigravityMissing")}
            {/if}
          </p>
        {:else if !installed(spec.engine)}
          <p class="warning">{t("agents.wizard.engine.notInstalled")}</p>
        {/if}
        {#if drafting}<p class="hint working" role="status">{t("agents.wizard.idea.thinking")}</p>{/if}
        {#if draftError}<p class="error">{draftError}</p>{/if}
        {#if fresh && !spec.task.trim() && !selectedTemplate}
          <div class="chips examples">
            {#each shortcuts as shortcut}
              <button class="chip" title={t(shortcut.task)} onclick={() => {
                updateTask(t(shortcut.task));
                dialogEl?.querySelector<HTMLTextAreaElement>("#agent-task")?.focus();
              }}>{shortcut.icon} {t(shortcut.label)}</button>
            {/each}
          </div>
        {/if}
        {#if fresh}
          <div class="template-bar">
            {#if selectedTemplate}
              <span>{selectedTemplate.icon} {t(selectedTemplate.name)}</span>
              <button class="browse" onclick={() => showGallery(true)}>{t("agents.wizard.idea.change")}</button>
              <button class="link" title={t("agents.wizard.idea.restore")} onclick={removeTemplate}>{t("agents.wizard.idea.remove")}</button>
            {:else}
              <button class="browse" onclick={() => showGallery(true)}>⊞ {t("agents.wizard.idea.templates")} →</button>
            {/if}
          </div>
        {/if}
        {#if !fresh || spec.task.trim() || selectedTemplate}
          <div class="row">
            <label class="label inline" for="agent-name">{t("agents.wizard.logic.name")}</label>
            <input id="agent-name" class="field" bind:value={spec.name} oninput={() => (autoName = false)} />
          </div>
        {/if}
        {#if draftNote}
          <div class="ai-note">
            <span class="ai-note-title">✨ {t("agents.wizard.idea.drafted")}</span>
            {draftNote}
          </div>
        {/if}
        {#if offerAccess || (requestedWeb && !spec.tools.web)}
          <div class="warning" role="status">
            <p>{t("agents.wizard.suggested")}</p>
            {#if offerAccess}
              <button class="button" onclick={() => (spec.autonomy = proposedAccess)}>{t("agents.wizard.allow")} {t(AUTONOMY_TITLE_KEYS[proposedAccess])}</button>
            {/if}
            {#if requestedWeb && !spec.tools.web}
              <button class="button" onclick={() => (spec.tools.web = true)}>{t("agents.wizard.allow")} {t("agents.wizard.tools.web")}</button>
            {/if}
          </div>
        {/if}
        {#if spec.autonomy !== "read"}<p class="hint">{t(spec.autonomy === "run" ? "agents.wizard.autonomy.runText" : "agents.wizard.autonomy.editText")}</p>{/if}
        {#if spec.tools.web || spec.tools.mcp.length}
          <p class="hint">{[...(spec.tools.web ? [t("agents.wizard.tools.web")] : []), ...spec.tools.mcp.map(server => server.name)].join(" · ")}</p>
        {/if}
        {#if risk}
          <p class="warning">
            ⚠ {t(risk === "run" ? "agents.wizard.untrustedWarning" : "agents.wizard.leakWarning")}
          </p>
        {/if}
        {#if agentsStore.projects.length > 0}
          <section class="row timing">
            <label class="group-title" for="agent-project">{t("agents.wizard.engine.project")}</label>
            <SettingDropdown id="agent-project" pill width="auto" value={spec.projectId}
              options={[
                { value: "", label: t("agents.projects.loose") },
                ...agentsStore.projects.map((project) => ({ value: project.id, label: `${project.icon} ${project.name}` })),
              ]}
              onpick={(id) => (spec.projectId = id)} />
          </section>
        {/if}
        <div class="row timing">
          <label class="group-title" for="schedule">{t("agents.wizard.steps.triggers")}</label>
          <SettingDropdown id="schedule" pill width="auto" value={timing}
            options={[
              ...(triggerCount > 1
                ? [{ value: "multiple", label: t("agents.wizard.activeTriggers", { count: String(triggerCount) }), disabled: true }]
                : []),
              { value: "none", label: t("agents.wizard.manual") },
              { value: "daily", label: t("agents.wizard.triggers.daily") },
              { value: "interval", label: t("agents.wizard.triggers.interval") },
              { value: "events", label: t("agents.wizard.triggers.eventsGroup") },
            ]}
            onpick={selectTiming} />
        </div>
        {#if schedule?.kind === "interval"}
          <div class="row">
            <span class="label inline">{t("agents.wizard.triggers.every")}</span>
            <input class="field narrow" type="number" min="1" aria-label={t("agents.wizard.engine.minutes")} bind:value={schedule.minutes} />
            <span class="hint">{t("agents.wizard.engine.minutes")}</span>
          </div>
        {:else if schedule?.kind === "daily"}
          <div class="row">
            <span class="label inline">{t("agents.wizard.triggers.at")}</span>
            <input class="field narrow" type="time" aria-label={t("agents.wizard.triggers.at")} bind:value={schedule.at} />
          </div>
          <div class="chips">
            {#each WEEKDAY_KEYS as key, day (key)}
              <button class="chip" class:selected={schedule.weekdays.includes(day)} aria-pressed={schedule.weekdays.includes(day)} onclick={() => toggleDay(day)}>{t(key)}</button>
            {/each}
          </div>
          <p class="hint">{t("agents.wizard.triggers.daysHint")}</p>
        {/if}
        {#if eventsOpen}
          {#if schedule}
            <button class="link" onclick={() => (spec.triggers.schedule = null)}>{t("agents.wizard.removeSchedule")}</button>
          {/if}
          <div class="row timing">
            <span class="group-title">{t("agents.wizard.triggers.eventsGroup")}</span>
            {#if schedule && !hasEvents}
              <button class="link" onclick={() => (eventsOpen = false)}>{t("agents.wizard.cancel")}</button>
            {/if}
          </div>
          <p class="group-hint">{t("agents.wizard.triggers.eventsGroupHint")}</p>

          <div class="option" class:on={spec.triggers.watch !== null}>
            <label class="toggle">
              <input
                type="checkbox"
                checked={spec.triggers.watch !== null}
                onchange={(e) => (spec.triggers.watch = e.currentTarget.checked ? { path: spec.workDir || hereFolder || "" } : null)}
              />
              <span>
                <span class="toggle-title">📁 {t("agents.wizard.triggers.watch")}</span>
                <span class="hint">{t("agents.wizard.triggers.watchHint")}</span>
              </span>
            </label>
            {#if spec.triggers.watch}
              <div class="option-body">
                <FolderField placeholder={t("agents.wizard.triggers.watchPlaceholder")} bind:value={spec.triggers.watch.path} />
              </div>
            {/if}
          </div>

          <div class="option" class:on={spec.triggers.git !== null}>
            <label class="toggle">
              <input
                type="checkbox"
                checked={spec.triggers.git !== null}
                onchange={(e) =>
                  (spec.triggers.git = e.currentTarget.checked
                    ? { repoPath: spec.workDir || hereFolder || "", event: "commit" }
                    : null)}
              />
              <span>
                <span class="toggle-title">🌿 {t("agents.wizard.triggers.git")}</span>
                <span class="hint">{t("agents.wizard.triggers.gitHint")}</span>
              </span>
            </label>
            {#if spec.triggers.git}
              <div class="option-body">
                <div class="row">
                  <FolderField placeholder={t("agents.wizard.triggers.gitPlaceholder")} bind:value={spec.triggers.git.repoPath} />
                  <SettingDropdown width="170px" label={t("agents.wizard.triggers.gitEvent")} value={spec.triggers.git.event}
                    options={[
                      { value: "commit", label: t("agents.wizard.triggers.gitCommit") },
                      { value: "push", label: t("agents.wizard.triggers.gitPush") },
                    ]}
                    onpick={(event) => (spec.triggers.git!.event = event)} />
                </div>
              </div>
            {/if}
          </div>

          <div class="option" class:on={spec.triggers.webhook !== null}>
            <label class="toggle">
              <input
                type="checkbox"
                checked={spec.triggers.webhook !== null}
                onchange={(e) => (spec.triggers.webhook = e.currentTarget.checked ? { token: newToken() } : null)}
              />
              <span>
                <span class="toggle-title">🔗 {t("agents.wizard.triggers.webhook")}</span>
                <span class="hint">{t("agents.wizard.triggers.webhookHint")}</span>
              </span>
            </label>
            {#if spec.triggers.webhook}
              <div class="option-body webhook">
                {#if webhookInfo && !webhookInfo.listening}
                  <p class="error">{t("agents.wizard.triggers.webhookDown", { port: String(webhookInfo.port) })}</p>
                {/if}
                <div class="command">
                  <code>{curlExample}</code>
                  <button class="button small" onclick={() => void copyCurl()}>
                    {copiedCurl ? t("agents.github.copied") : t("agents.github.copy")}
                  </button>
                </div>
                <p class="hint">
                  {t("agents.wizard.triggers.webhookBody")}
                  <button class="link" onclick={() => spec.triggers.webhook && (spec.triggers.webhook.token = newToken())}>
                    {t("agents.wizard.triggers.webhookNewToken")}
                  </button>
                </p>
              </div>
            {/if}
          </div>

          <div class="option" class:on={spec.triggers.after !== null}>
            <label class="toggle">
              <input
                type="checkbox"
                checked={spec.triggers.after !== null}
                disabled={others.length === 0 && !spec.triggers.after}
                onchange={(e) =>
                  (spec.triggers.after = e.currentTarget.checked
                    ? { agentId: others.length === 1 ? others[0].id : "", on: "success" }
                    : null)}
              />
              <span>
                <span class="toggle-title">🤖 {t("agents.wizard.triggers.after")}</span>
                <span class="hint">
                  {others.length === 0 ? t("agents.wizard.triggers.afterNone") : t("agents.wizard.triggers.afterHint")}
                </span>
              </span>
            </label>
            {#if spec.triggers.after}
              <div class="option-body">
                <div class="row">
                  <SettingDropdown grow label={t("agents.wizard.triggers.afterAgent")} value={spec.triggers.after.agentId}
                    placeholder={t("agents.wizard.triggers.afterPick")}
                    options={others.map((other) => ({ value: other.id, label: `${other.icon || "🤖"} ${other.name}` }))}
                    onpick={(id) => (spec.triggers.after!.agentId = id)} />
                  <SettingDropdown width="170px" label={t("agents.wizard.triggers.afterOn")} value={spec.triggers.after.on}
                    options={[
                      { value: "success", label: t("agents.wizard.triggers.afterSuccess") },
                      { value: "failure", label: t("agents.wizard.triggers.afterFailure") },
                      { value: "any", label: t("agents.wizard.triggers.afterAny") },
                    ]}
                    onpick={(on) => (spec.triggers.after!.on = on)} />
                </div>
              </div>
            {/if}
          </div>
          {#if needsEvent && showProblems}<p class="error" role="alert">{t("agents.wizard.pickEvent")}</p>{/if}
        {/if}
        {#if schedule || hasEvents}<p class="hint">{t("agents.wizard.triggers.onlyOpen")}</p>{/if}
        {#if schedule || hasEvents || !spec.enabled}
          <div class="option" class:on={spec.enabled}>
            <label class="toggle">
              <input type="checkbox" bind:checked={spec.enabled} />
              <span>
                <span class="toggle-title">{t("agents.wizard.autoEnabled")}</span>
                <span class="hint">{t("agents.wizard.deploy.enabledHint")}</span>
              </span>
            </label>
          </div>
        {/if}

        <details class="group fold" bind:open={instructionsOpen}>
          <summary>{@render chevron()} <span class="group-title">{t("agents.wizard.logic.instructions")}</span></summary>
          <p class="group-hint">{t("agents.wizard.logic.instructionsHint")}</p>
          <textarea
            aria-label={t("agents.wizard.logic.instructions")}
            id="agent-logic"
            class="field mono"
            rows="7"
            placeholder={t("agents.wizard.logic.instructionsPlaceholder")}
            bind:value={spec.instructions}
          ></textarea>
        </details>
        <details class="group fold" bind:open={advanced}>
          <summary>
            {@render chevron()}
            <span class="group-title">{t("agents.wizard.advanced")}</span>
            {#if counts.customized}
              <span class="customized">{t("agents.wizard.customized", { count: String(counts.customized) })}</span>
            {/if}
          </summary>
          {#each sections as section (section.id)}
            <button class="setting-row" data-section={section.id} onclick={() => openSection(section.id)}>
              <span>{section.title}</span>
              <span class="setting-value">{section.value}</span>
              {@render chevron()}
            </button>
          {/each}
        </details>
      </fieldset>
      {#if testOpen}
        {#if testRunning}<p class="hint working">{testRun?.activity || t("agents.run.working")}</p>{/if}
        {#if testError}<p class="error">{testError}</p>{/if}
        <div class="test-log">
          {#each withoutEchoes(testEvents) as event, index (index)}
            {#if event.kind === "tool"}
              <div class="test-step mono"><b>{event.tool}</b> {event.text}</div>
            {:else if event.kind === "text" || event.kind === "result"}
              <div class="test-step" class:result={event.kind === "result"}><AgentMarkdown text={event.text} /></div>
            {/if}
          {:else}
            <p class="hint">{t("agents.wizard.test.empty")}</p>
          {/each}
          {#if testRun && testRun.id === testRunId && testRun.status !== "running" && testRun.status !== "success"}
            <p class="error">{testRun.summary}</p>
          {/if}
        </div>
      {/if}
    </div>
    {#if showProblems && problems.length}
      <ul class="problems" role="alert">
        {#each problems as problem}<li>{t(problem)}</li>{/each}
      </ul>
    {/if}
    {#if saveError}<p class="error" role="alert">{saveError}</p>{/if}
    <footer class="wizard-footer">
      <button class="button" disabled={saving || starting} onclick={() => void close()}>{t("agents.wizard.cancel")}</button>
      <span class="footer-hint">{t("agents.wizard.keysHint")}</span>
      {#if testRunning}
        <button class="button" onclick={() => void agentsStore.stop(spec.id)}>{t("agents.actions.stop")}</button>
      {:else}
        <button class="button" disabled={busy || !spec.task.trim() || !installed(spec.engine)} title={t("agents.wizard.test.explain")} onclick={() => void test()}>
          {t(testRunId ? "agents.wizard.test.again" : "agents.wizard.steps.test")}
        </button>
      {/if}
      <button class="button primary" disabled={busy || !spec.task.trim()} onclick={() => void save()}>
        {isNew ? t("agents.wizard.create") : t("agents.wizard.save")}
      </button>
    </footer>
  </div>
</div>

<style>
  .wizard-backdrop {
    position: absolute;
    inset: 0;
    z-index: 399;
    background: rgba(0, 0, 0, 0.55);
  }

  .wizard-anchor {
    position: absolute;
    inset: 0;
    z-index: 400;
    display: flex;
    justify-content: center;
    align-items: center;
    pointer-events: none;
  }

  .wizard {
    pointer-events: auto;
    display: flex;
    flex-direction: column;
    width: min(690px, 94%);
    max-height: 90%;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 10px;
    background: var(--tabbar-active-bg-solid, #1e1e1e);
    color: var(--titlebar-fg, #d4d4d4);
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.5);
    font-size: 12.5px;
    outline: none;
    overflow: hidden;
  }

  .wizard-header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px 10px 18px;
  }



  .wizard-heading {
    flex: 1;
    display: flex;
    flex-direction: column;
  }

  .wizard-title {
    font-weight: 600;
    font-size: 14px;
  }

  .wizard-sub {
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

  .editor { overflow-y: auto; padding: 18px 22px; scrollbar-width: thin; }
  fieldset { min-width: 0; padding: 0; border: 0; margin: 0; }
  .warning p { margin: 0 0 6px; }
  .composer {
    margin-top: 12px;
    padding: 10px;
    background: var(--terminal-bg, rgba(0,0,0,.25));
    border: 1px solid var(--tabbar-border, #414141);
    border-radius: 10px;
  }
  .composer:focus-within { border-color: var(--pane-active-border, #3a6df0); }
  .composer textarea.field { border: 0; padding: 3px; min-height: 72px; }
  .composer .chips, .examples { margin-top: 10px; }
  .composer .chips { align-items: center; }
  .composer .button.ai { margin-left: auto; border-color: transparent; background: transparent; }
  .timing { justify-content: space-between; flex-wrap: wrap; }
  .timing .group-title { margin: 0; }
  .wizard.in-settings > :not(.settings), .wizard.browsing > :not(.gallery) { display: none; }
  .settings > .group:first-child { margin-top: 0; padding-top: 0; border: 0; }
  .settings .row { flex-wrap: wrap; }
  .wizard-footer.settings, .row.end { justify-content: flex-end; }
  .info { margin: 6px 0 0 22px; }
  .info summary { cursor: pointer; font-size: 11.5px; opacity: .75; }
  .info p { margin: 6px 0; line-height: 1.5; }
  .setting-row, .engine-item {
    display: flex; align-items: center; gap: 10px; border: 0; width: 100%;
    color: inherit; background: transparent; font: inherit; text-align: left;
    cursor: pointer; border-radius: 6px; padding: 10px;
  }
  .setting-row:hover, .engine-item:hover:enabled, .engine-item[aria-pressed="true"] {
    background: var(--titlebar-hover-bg, rgba(255,255,255,.08));
  }
  .setting-value, .customized { margin-left: auto; opacity: .72; font-size: 12px; text-align: right; }
  .engine-list { display: grid; grid-template-columns: 1fr 1fr; gap: 3px; }
  .engine-item { padding: 8px 5px; gap: 5px; }
  .engine-item span { min-width: 13px; }
  .engine-item:disabled { cursor: default; opacity: .42; }
  .template-bar { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; margin: 12px 0; }
  .template-bar span { flex: 1; font-weight: 600; }
  .browse { background: none; border: 0; color: inherit; cursor: pointer; padding: 3px 0; font: inherit; }
  .browse:hover { text-decoration: underline; }
  .gallery-intro { margin: 0 0 14px; opacity: .8; line-height: 1.5; }
  .metadata { margin-top: auto; display: flex; gap: 4px; flex-wrap: wrap; font-size: 11px; }
  .metadata span { padding: 3px 6px; border-radius: 5px; background: var(--titlebar-hover-bg, #ffffff12); }
  .template.selected, .template:focus-visible { border-color: var(--pane-active-border, #3a6df0); }
  .wizard > .error, .wizard > .problems { margin: 6px 20px; max-height: 16vh; overflow: auto; }
  .wizard-header, .wizard-footer { flex-shrink: 0; }
  .wizard-footer { flex-wrap: wrap; }
  @media (max-width: 560px) {
    .wizard .footer-hint { font-size: 0; }
    .editor { padding: 14px; }
    .row { flex-wrap: wrap; }
  }

  h2 {
    margin: 0 0 4px;
    font-size: 16px;
    font-weight: 600;
  }

  .group {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--tabbar-border, #2a2a2a);
  }

  .group-title {
    display: block;
    margin-bottom: 4px;
    font-size: 13px;
    font-weight: 600;
  }

  .group-hint {
    margin: 0 0 10px;
    font-size: 11.5px;
    line-height: 1.5;
    opacity: 0.6;
  }

  .group > .group-title:not(:has(+ .group-hint)) {
    margin-bottom: 10px;
  }

  /* A group that opens on demand. */
  .fold summary {
    display: flex;
    align-items: center;
    gap: 8px;
    list-style: none;
    cursor: pointer;
  }

  .fold summary::-webkit-details-marker {
    display: none;
  }

  .fold summary .group-title {
    margin: 0;
  }

  .fold summary:hover .group-title {
    color: var(--pane-active-border, #3a6df0);
  }

  .fold-chevron {
    flex-shrink: 0;
    opacity: 0.7;
    transition: transform 120ms ease;
  }

  .fold[open] > summary .fold-chevron {
    transform: rotate(90deg);
  }

  .fold-count {
    padding: 0 7px;
    border-radius: 999px;
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.1));
    font-size: 10.5px;
    line-height: 16px;
  }

  .fold[open] > summary {
    margin-bottom: 12px;
  }

  /* Something that's on or off, with its settings underneath when on. */
  .option {
    padding: 10px 12px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 8px;
  }

  .option + .option,
  .integration + .option {
    margin-top: 8px;
  }

  .option.on {
    border-color: var(--pane-active-border, #3a6df0);
    background: var(--tab-focus-bg, rgba(58, 109, 240, 0.08));
  }

  .option-body {
    margin: 10px 0 0 22px;
    padding-top: 10px;
    border-top: 1px solid var(--tabbar-border, #2a2a2a);
  }

  .option-body > .row:first-child {
    margin-top: 0;
  }

  .label {
    display: block;
    margin: 14px 0 5px;
    font-weight: 600;
  }

  .label.inline {
    margin: 0;
  }

  .hint {
    margin: 0 0 6px;
    font-size: 11.5px;
    line-height: 1.5;
    opacity: 0.6;
  }

  .hint.note {
    margin-top: 16px;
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

  .field.narrow {
    width: 90px;
  }

  .mono,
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

  .row .field:not(.narrow) {
    flex: 1;
  }

  .icons,
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 6px;
  }

  .icons {
    margin-top: 0;
  }

  .icon-choice {
    width: 34px;
    height: 34px;
    padding: 0;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 8px;
    background: transparent;
    font-size: 18px;
    cursor: pointer;
  }

  .icon-choice.selected,
  .chip.selected {
    border-color: var(--pane-active-border, #3a6df0);
    background: var(--tab-focus-bg, rgba(58, 109, 240, 0.2));
  }

  .chip {
    padding: 4px 10px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 999px;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 11.5px;
    cursor: pointer;
  }

  .card-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
  }

  .card-text {
    font-size: 11.5px;
    line-height: 1.45;
    opacity: 0.7;
  }

  .toggle {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    cursor: pointer;
  }

  .toggle .hint {
    margin: 0;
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

  .templates {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(250px, 100%), 1fr));
    gap: 8px;
  }

  .template {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 9px 11px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 8px;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .template:hover:not(:disabled) {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.05));
  }

  .template-icon {
    font-size: 18px;
  }


  .ai-note {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 14px;
    padding: 10px 12px;
    border-left: 3px solid var(--pane-active-border, #3a6df0);
    border-radius: 6px;
    background: var(--tab-focus-bg, rgba(58, 109, 240, 0.12));
    line-height: 1.5;
  }

  .ai-note-title {
    font-weight: 600;
  }

  .webhook {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .webhook p {
    margin: 0;
  }

  .command {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .command code {
    flex: 1;
    min-width: 0;
    padding: 6px 8px;
    border-radius: 5px;
    background: var(--terminal-bg, rgba(0, 0, 0, 0.3));
    font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
    font-size: 11px;
    overflow-wrap: anywhere;
  }

  .button.small {
    flex-shrink: 0;
    padding: 3px 10px;
    font-size: 11.5px;
  }

  .warning {
    margin: 12px 0 0;
    padding: 8px 10px;
    border-left: 3px solid var(--warning-fg, #d7ba7d);
    border-radius: 5px;
    background: rgba(215, 186, 125, 0.1);
    font-size: 11.5px;
    line-height: 1.5;
  }

  .missing-secret {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: -2px 0 8px 12px;
  }

  .integration {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 10px;
    margin-bottom: 6px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 6px;
  }

  .contact {
    justify-content: flex-start;
    gap: 9px;
    cursor: pointer;
  }

  .contact-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .contact-level {
    margin: 0;
    white-space: nowrap;
  }

  .link {
    border: none;
    background: transparent;
    color: var(--error-fg, #f48771);
    font: inherit;
    font-size: 11.5px;
    cursor: pointer;
  }

  .button:disabled {
    opacity: 0.5;
    cursor: default;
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

  .button:hover:not(:disabled) {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
  }

  .button.primary {
    border-color: var(--pane-active-border, #3a6df0);
    background: var(--pane-active-border, #3a6df0);
    color: #fff;
  }

  .test-log {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-top: 12px;
    padding: 10px 12px;
    min-height: 120px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 8px;
    background: var(--terminal-bg, rgba(0, 0, 0, 0.25));
  }

  .test-step {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.45;
  }

  .test-step.mono {
    font-size: 11.5px;
    opacity: 0.8;
  }

  .test-step.result {
    padding-left: 8px;
    border-left: 3px solid var(--pane-active-border, #3a6df0);
  }

  .problems {
    margin: 14px 0 0;
    padding: 8px 12px 8px 26px;
    border-radius: 6px;
    background: rgba(244, 135, 113, 0.12);
    color: var(--error-fg, #f48771);
  }

  .error {
    color: var(--error-fg, #f48771);
    overflow-wrap: anywhere;
  }

  .wizard-footer {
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

  .toggle.warn .toggle-title {
    color: var(--error-fg, #f48771);
  }
</style>
