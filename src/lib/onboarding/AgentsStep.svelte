<script lang="ts">
  import { onMount } from "svelte";
  import ConsoleIcon from "$lib/agent-launch/ConsoleIcon.svelte";
  import type { AgentHooksStatus } from "$lib/core/agent-hooks-client";
  import { listedTools, type ToolId } from "$lib/ai-mode/pattern-table";
  import { TOOL_DISPLAY_NAMES } from "$lib/ai-mode/tool-names";
  import { newTabOptions } from "$lib/layout/new-tab-options.svelte";
  import { t, type MessageKey } from "$lib/i18n/i18n.svelte";
  import { themeStore } from "$lib/theme/theme-store.svelte";
  import { openPreferencesWindow } from "$lib/core/window-client";

  let {
    status,
    choice,
    busy,
    error,
    ontoggle,
    oninstall,
  }: {
    /** What's installed right now; null until the first check answers. */
    status: AgentHooksStatus | null;
    /** What the user wants once this step is applied. */
    choice: Record<ToolId, boolean>;
    busy: boolean;
    error: string | null;
    ontoggle: (tool: ToolId) => void;
    /** Asked for an agent whose CLI isn't on this computer. */
    oninstall: (tool: ToolId) => void;
  } = $props();

  const SIGNAL_MS = 1800;
  /** The diagram's width over its height, and the circle's radius in percent
   * of the height. */
  const ASPECT = 5 / 4;
  const RADIUS = 39;
  /** Each one's own color, as in ConsoleIcon. */
  const COLORS: Record<ToolId, string> = {
    claude: "#d97757",
    codex: "#10a37f",
    gemini: "#4796e3",
    copilot: "#8957e5",
    // Black and white, like its mark: whatever the text is.
    grok: "currentColor",
    opencode: "#f4a261",
    antigravity: "#5bb8ff",
  };
  /** What a hook reports, in the order a turn goes through them. */
  const REPORTS = ["running", "awaiting", "finished"] as const;

  const tools = $derived(listedTools(newTabOptions.agentClis));
  /** Where each agent sits, in percent of the diagram: evenly around Termo,
   * however many there are. Two at the bottom, leaving room between them for
   * what Termo shows under its icon. */
  const spots = $derived(
    tools.map((_, i) => {
      const angle = Math.PI / 2 + ((2 * i + 1) * Math.PI) / tools.length;
      return { x: 50 + (RADIUS / ASPECT) * Math.cos(angle), y: 50 + RADIUS * Math.sin(angle) };
    }),
  );
  const connected = $derived(tools.filter((tool) => choice[tool]));

  // One connected agent at a time sends a signal down its line, and Termo
  // shows what it said.
  let beat = $state(0);
  onMount(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const timer = setInterval(() => beat++, SIGNAL_MS);
    return () => clearInterval(timer);
  });
  const speaker = $derived(connected.length > 0 ? connected[beat % connected.length] : null);
  const report = $derived(REPORTS[beat % REPORTS.length]);
  const reportColor = $derived(
    { running: themeStore.current.colors.blue, awaiting: themeStore.current.colors.yellow, finished: themeStore.current.colors.green }[
      report
    ],
  );

  /** Hooks for a CLI that isn't there are for nothing: it's installed first.
   * Ones already in place can still be taken out. */
  const missing = (tool: ToolId) => newTabOptions.agentClis?.[tool] === false && !status?.[tool];

  function stateKey(tool: ToolId): MessageKey {
    const installed = status?.[tool] ?? false;
    if (choice[tool]) return installed ? "onboarding.agents.hooksOn" : "onboarding.agents.willInstall";
    if (installed) return "onboarding.agents.willRemove";
    return newTabOptions.agentClis?.[tool] === false ? "onboarding.agents.cliMissing" : "onboarding.agents.off";
  }
</script>

<div class="onb-stage">
  <div class="diagram" style="aspect-ratio:{ASPECT}" role="group" aria-label={t("onboarding.agents.diagramLabel")}>
    <svg class="wires" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      {#each tools as tool, i (tool)}
        <line
          class="wire"
          class:on={choice[tool]}
          x1={spots[i].x}
          y1={spots[i].y}
          x2="50"
          y2="50"
          stroke={choice[tool] ? COLORS[tool] : "currentColor"}
        />
        {#if speaker === tool}
          {#key beat}
            <line
              class="signal"
              pathLength="100"
              x1={spots[i].x}
              y1={spots[i].y}
              x2="50"
              y2="50"
              stroke={COLORS[tool]}
            />
          {/key}
        {/if}
      {/each}
    </svg>

    <div class="hub">
      <img src="/app-icon.png" alt="" />
      {#if speaker}
        {#key beat}
          <span class="hub-report" style="--report:{reportColor}">
            <ConsoleIcon kind={speaker} size={11} />
            {t(`aiMode.status.${report}`)}
          </span>
        {/key}
      {/if}
    </div>

    {#each tools as tool, i (tool)}
      <button
        class="node"
        class:on={choice[tool]}
        class:above={spots[i].y < 45}
        style="left:{spots[i].x}%; top:{spots[i].y}%; --agent:{COLORS[tool]}"
        aria-pressed={choice[tool]}
        disabled={busy || status === null || missing(tool)}
        onclick={() => ontoggle(tool)}
      >
        <span class="node-logo"><ConsoleIcon kind={tool} size={26} /></span>
        <span class="node-name">{TOOL_DISPLAY_NAMES[tool]}</span>
      </button>
    {/each}
  </div>
</div>

<div class="onb-panel">
  <h2>{t("onboarding.agents.title")}</h2>
  <p class="onb-intro">{t("onboarding.agents.intro")}</p>

  <ul class="agents">
    {#each tools as tool (tool)}
      <li>
        <label class="agent-row">
          <ConsoleIcon kind={tool} size={18} />
          <span class="agent-text">
            {TOOL_DISPLAY_NAMES[tool]}
            <small>{t(stateKey(tool))}</small>
          </span>
          {#if missing(tool)}
            <button class="install" disabled={busy} onclick={() => oninstall(tool)}>{t("agentInstall.install")}</button>
          {:else}
            <input
              class="onb-check"
              type="checkbox"
              checked={choice[tool]}
              disabled={busy || status === null}
              onchange={() => ontoggle(tool)}
            />
          {/if}
        </label>
      </li>
    {/each}
  </ul>

  {#if error}
    <p class="onb-error" role="alert">{t("onboarding.agents.failed", { error })}</p>
  {/if}
  <p class="onb-hint">{t("onboarding.agents.hint")}</p>
  <p class="onb-hint">
    {t("onboarding.agents.local")}
    <button class="local-link" onclick={() => void openPreferencesWindow("local-models")}>
      {t("onboarding.agents.localLink")}
    </button>
  </p>
</div>

<style>
  .local-link {
    border: none;
    background: none;
    padding: 0;
    font: inherit;
    color: var(--pane-active-border, #3a6df0);
    cursor: pointer;
  }

  .diagram {
    position: relative;
    width: min(100%, 380px);
  }

  .wires {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }

  .wire {
    stroke-width: 1.5;
    stroke-dasharray: 3 5;
    opacity: 0.25;
    vector-effect: non-scaling-stroke;
    transition: opacity 200ms ease;
  }

  .wire.on {
    stroke-dasharray: none;
    opacity: 0.55;
  }

  /* A short bright stretch that runs from the agent to Termo. */
  .signal {
    stroke-width: 3.5;
    stroke-linecap: round;
    stroke-dasharray: 12 100;
    stroke-dashoffset: 12;
    vector-effect: non-scaling-stroke;
    animation: travel 900ms ease-in forwards;
  }

  @keyframes travel {
    to {
      stroke-dashoffset: -100;
    }
  }

  .hub {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 72px;
    padding: 8px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 16px;
    background: var(--tabbar-active-bg-solid, #1e1e1e);
  }

  .hub img {
    width: 52px;
    height: 52px;
  }

  .hub-report {
    position: absolute;
    top: 100%;
    margin-top: 6px;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 3px 8px;
    border: 1px solid var(--report);
    border-radius: 10px;
    background: var(--tabbar-active-bg-solid, #1e1e1e);
    font-size: 10px;
    white-space: nowrap;
    /* Lands when the signal does. */
    animation: report 300ms ease-out 700ms backwards;
  }

  @keyframes report {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }

  .node {
    position: absolute;
    transform: translate(-50%, -50%);
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    font: inherit;
    font-size: 10px;
    cursor: pointer;
  }

  .node:disabled {
    cursor: default;
  }

  .node-logo {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 48px;
    height: 48px;
    border: 1.5px dashed var(--tabbar-border, #2a2a2a);
    border-radius: 50%;
    background: var(--tabbar-active-bg-solid, #1e1e1e);
    filter: grayscale(1);
    opacity: 0.55;
    transition:
      border-color 200ms ease,
      opacity 200ms ease,
      filter 200ms ease;
  }

  .node.on .node-logo {
    border: 1.5px solid var(--agent);
    filter: none;
    opacity: 1;
  }

  .node:hover:not(:disabled) .node-logo {
    opacity: 1;
  }

  .node:focus-visible {
    outline: none;
  }

  .node:focus-visible .node-logo {
    outline: 2px solid var(--pane-active-border, #3a6df0);
    outline-offset: 2px;
  }

  /* On the side away from Termo, where no line crosses it. */
  .node-name {
    position: absolute;
    top: calc(100% + 4px);
    left: 50%;
    transform: translateX(-50%);
    opacity: 0.8;
    white-space: nowrap;
  }

  .node.above .node-name {
    top: auto;
    bottom: calc(100% + 4px);
  }

  .agents {
    list-style: none;
    margin: 14px 0 0;
    padding: 0;
  }

  .agents li + li {
    border-top: 1px solid var(--tabbar-border, #2a2a2a);
  }

  .agent-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 2px;
    font-size: 12px;
    cursor: pointer;
  }

  .agent-text {
    flex: 1;
    min-width: 0;
  }

  .install {
    flex-shrink: 0;
    padding: 4px 10px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 4px;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 11px;
    cursor: pointer;
  }

  .install:hover:not(:disabled) {
    border-color: var(--pane-active-border, #3a6df0);
  }

  .install:focus-visible {
    outline: 2px solid var(--pane-active-border, #3a6df0);
    outline-offset: 2px;
  }

  .agent-text small {
    display: block;
    margin-top: 1px;
    font-size: 10px;
    opacity: 0.6;
  }

  @media (prefers-reduced-motion: reduce) {
    .signal {
      display: none;
    }

    .hub-report {
      animation: none;
    }
  }
</style>
