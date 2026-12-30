<script lang="ts">
  import { swarmTasks, type SwarmTask, agentConversation, projectRuns, type AgentSpec, type RunRecord } from "$lib/core/agents-client";
  import { workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { t } from "$lib/i18n/i18n.svelte";
  import { themeStore } from "$lib/theme/theme-store.svelte";
  import { agentsStore } from "./agents-store.svelte";
  import { TRIGGER_KEYS, formatDuration } from "./agent-spec";
  import { missionTree, type MissionNode } from "./mission-tree";

  let { swarm, projectId, agents, signature, missionId = $bindable(), reuse }: {
    swarm: boolean;
    projectId: string;
    agents: AgentSpec[];
    signature: string;
    missionId: string;
    reuse: (text: string) => void;
  } = $props();

  let roots = $state<RunRecord[] | null>(null);
  let history = $state<RunRecord[]>([]);
  let listError = $state("");
  let flowError = $state("");
  const selected = $derived(roots?.find((run) => run.id === missionId) ?? roots?.[0]);
  const live = $derived(agents.map((agent) => agentsStore.lastRun[agent.id]).filter(Boolean));
  const flow = $derived(missionTree(selected, history, live));
  let tasks = $state<SwarmTask[]>([]);
  let taskError = $state("");
  $effect(() => {
    const mission = selected;
    const running = flow?.active;
    if (!mission || !swarm) return;
    let current = true;
    let timer: ReturnType<typeof setTimeout>;
    async function refresh(agentId: string, runId: string) {
      try {
        const items = await swarmTasks(agentId, runId);
        if (current) {
          tasks = items;
          taskError = "";
        }
      } catch (reason) {
        if (current) taskError = String(reason);
      }
      if (current && running) timer = setTimeout(() => void refresh(agentId, runId), 2000);
    }
    void refresh(mission.agentId, mission.id);
    return () => { current = false; clearTimeout(timer); };
  });
  const colors = $derived(themeStore.current.colors);
  const statuses = {
    running: "agents.run.status.running", success: "agents.run.status.success",
    error: "agents.run.status.error", stopped: "agents.run.status.stopped", timedOut: "agents.run.status.timedOut",
  } as const;

  $effect(() => {
    void signature;
    let current = true;
    const id = projectId;
    void projectRuns(id, 300).then((runs) => {
      if (!current) return;
      listError = "";
      roots = runs.filter((run) => run.mission?.teamId === id);
    }).catch((error) => { if (current) listError = String(error); });
    return () => { current = false; };
  });

  $effect(() => {
    void signature;
    const id = selected?.id;
    if (!id) return;
    let current = true;
    flowError = "";
    void agentConversation(id).then((runs) => {
      if (current) history = runs;
    }).catch((error) => { if (current) flowError = String(error); });
    return () => { current = false; };
  });
</script>

{#snippet branch(node: MissionNode)}
  {@const run = node.run}
  {@const member = agents.find((agent) => agent.id === run.agentId)}
  {@const pending = agentsStore.questionOf(run.agentId)?.runId === run.id}
  {@const active = run.status === "running"}
  {@const color = pending ? colors.yellow : active ? colors.blue : run.status === "success" ? colors.green : run.status === "stopped" ? colors.brightBlack : colors.red}
  <li class:active style:--tone={color}>
    <button onclick={() => workspaceStore.openAgentRun(run.agentId, run.id, member?.name ?? "")}>
      <span class="line">
        <strong>{member?.icon} {member?.name ?? t("agents.run.deleted")}</strong>
        <span class="state">{pending ? t("agents.teams.attention") : t(statuses[run.status])}</span>
      </span>
      <span class="meta">
        {run.mission ? t("agents.teams.label") : t(TRIGGER_KEYS[run.trigger])}
        · {new Date(run.startedAt).toLocaleTimeString()}
        · {formatDuration((run.endedAt ?? agentsStore.now) - run.startedAt)}
        {#if run.costUsd != null} · US$ {run.costUsd.toFixed(2)}{/if}
      </span>
      {#if active ? run.activity : run.summary}
        <span class="summary">{active ? run.activity : run.summary}</span>
      {/if}
    </button>
    {#if node.children.length}
      <ul>
        {#each node.children as child (child.run.id)}
          {@render branch(child)}
        {/each}
      </ul>
    {/if}
  </li>
{/snippet}

{#if listError || flowError}<p role="alert">{listError || flowError}</p>{/if}
{#if selected?.mission && flow}
  <div class="picker">
    <select aria-label={t("agents.teams.select")} value={selected.id} onchange={(event) => (missionId = event.currentTarget.value)}>
      {#each roots ?? [] as root (root.id)}
        <option value={root.id}>{new Date(root.startedAt).toLocaleString()} · {root.mission?.objective.slice(0, 90)}</option>
      {/each}
    </select>
    <button onclick={() => reuse(selected?.mission?.objective ?? "")}>{t("agents.teams.reuse")}</button>
  </div>
  <p class="goal">{selected.mission.objective}</p>
  <p class="meta">{t("agents.teams.counts", { n: String(flow.count), active: String(flow.active) })}</p>
  {#if taskError}<p role="alert">{taskError}</p>{/if}
  {#if swarm && tasks.length}
    <section class="queue">
      <strong>{t("agents.teams.queue", { done: String(tasks.filter((task) => task.result).length), total: String(tasks.length) })}</strong>
      {#each tasks as task}
        <details>
          <summary>
            <span class="meta">{task.result ? "✓" : task.agentId ? "◉" : "○"}
              {task.agentId ? agents.find((agent) => agent.id === task.agentId)?.name ?? t("agents.run.deleted") : t("agents.teams.unassigned")}
            </span>
            {task.title}
          </summary>
          <p class="goal">{task.result ?? (task.agentId ? t("agents.teams.working") : t("agents.teams.unassigned"))}</p>
        </details>
      {/each}
    </section>
  {/if}
  <ul class="tree">{@render branch(flow.root)}</ul>
{:else if !listError}
  <p class="meta">{roots ? t("agents.teams.none") : t("agents.teams.loading")}</p>
{/if}

<style>
  .queue { border: 1px solid var(--tabbar-border, #444); padding: 12px; border-radius: 8px; }
  details { margin-top: 8px; overflow-wrap: anywhere; }
  summary { cursor: pointer; }
  summary .meta { margin-right: 8px; }
  .picker, .line { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .picker select { flex: 1; min-width: 140px; background: var(--terminal-bg, #232323); }
  button, select {
    background: transparent;
    color: inherit;
    font: inherit;
    border-radius: 6px;
    border: 1px solid var(--tabbar-border, #444);
    padding: 7px 10px;
    cursor: pointer;
  }
  .goal { white-space: pre-wrap; overflow-wrap: anywhere; }
  .meta { font-size: 11px; opacity: 0.72; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { position: relative; padding-top: 10px; }
  li ul { margin-left: 14px; padding-left: 20px; }
  li li::before {
    content: "";
    position: absolute;
    left: -20px;
    top: 0;
    height: 100%;
    border-left: 1px solid currentColor;
    opacity: 0.35;
  }
  li li:last-child::before { height: 32px; }
  li li::after {
    content: "";
    position: absolute;
    width: 20px;
    left: -20px;
    top: 32px;
    border-top: 1px solid currentColor;
    opacity: 0.35;
  }
  li.active::after { color: var(--tone); opacity: 1; border-top-width: 2px; }
  li button {
    display: grid;
    gap: 5px;
    text-align: left;
    width: 100%;
    border-left: 3px solid var(--tone);
    overflow-wrap: anywhere;
  }
  button:hover { background: var(--titlebar-hover-bg, #8882); }
  .tree strong { font-weight: 500; }
  .state { margin-left: auto; color: var(--tone); font-size: 11px; }
  .summary { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
</style>
