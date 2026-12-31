<script lang="ts">
  import type { AgentSpec, RunRecord } from "$lib/core/agents-client";
  import { t } from "$lib/i18n/i18n.svelte";
  import { AUTONOMY_TITLE_KEYS } from "./agent-spec";
  import TeamNode from "./TeamNode.svelte";
  import { activeEdge } from "./team-activity";
  import { memberDisplay, runDisplay } from "./team-display";
  import { GRAPH, layoutGraph } from "./project-spec";

  let {
    agents,
    entryId,
    selected = null,
    runs,
    onselect,
  }: {
    agents: AgentSpec[];
    entryId: string;
    selected?: string | null;
    /** Omitted in the team creation preview. */
    runs?: Record<string, RunRecord>;
    onselect?: (agentId: string) => void;
  } = $props();

  const PAD = 14;
  /** Room above the first row for the entry agent's label. */
  const TOP = 14;
  const uid = crypto.randomUUID().slice(0, 8);
  const size = $derived(runs ? { ...GRAPH, nodeWidth: 184, nodeHeight: 72 } : GRAPH);
  const layout = $derived(layoutGraph(agents, entryId, size));
  const positions = $derived(new Map(layout.nodes.map((node) => [node.agent.id, node])));

  /** From the right edge of one node to the left edge of the other; a
   * connection going back (or down the same column) bows out to the side so
   * it doesn't run through the nodes. */
  function edgePath(fromId: string, toId: string): string {
    const from = positions.get(fromId)!;
    const to = positions.get(toId)!;
    const y1 = from.y + size.nodeHeight / 2 + TOP;
    const y2 = to.y + size.nodeHeight / 2 + TOP;
    if (to.x > from.x) {
      const x1 = from.x + size.nodeWidth;
      const x2 = to.x - 4;
      const bend = (x2 - x1) / 2;
      return `M${x1},${y1} C${x1 + bend},${y1} ${x2 - bend},${y2} ${x2},${y2}`;
    }
    const x1 = from.x + size.nodeWidth;
    const x2 = to.x + size.nodeWidth + 4;
    const out = 34;
    return `M${x1},${y1} C${x1 + out},${y1} ${x2 + out},${y2} ${x2},${y2}`;
  }
</script>

<div class="graph" role="group" aria-label={t("agents.projects.review.graphLabel")}>
  <div class="canvas" style:width={layout.width + PAD * 2 + 40 + "px"}>
  <svg
    width={layout.width + PAD * 2 + 40}
    height={layout.height + PAD * 2 + TOP}
    viewBox="{-PAD} {-PAD} {layout.width + PAD * 2 + 40} {layout.height + PAD * 2 + TOP}"
    aria-hidden="true"
  >
    <defs>
      <marker id="arrow-{uid}" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto">
        <path d="M0,0 L8,4 L0,8 z" fill="currentColor" style="fill: context-stroke" />
      </marker>
    </defs>
    {#each layout.edges as edge (`${edge.from}-${edge.to}-${edge.kind}`)}
      {@const run = runs?.[edge.to]}
      {@const link = activeEdge(edge, run) ? runDisplay(run) : undefined}
      <path
        class="edge {edge.kind} team-wire"
        data-tone={link?.tone}
        style:--signal={link?.color}
        d={edgePath(edge.from, edge.to)}
        fill="none"
        stroke="currentColor"
        marker-end="url(#arrow-{uid})"
      />
    {/each}
    {#if layout.looseTop !== null}
      <text class="loose" x="2" y={layout.looseTop + TOP - 8}>{t("agents.projects.review.loose")}</text>
    {/if}
  </svg>
  {#each layout.nodes as node (node.agent.id)}
    {@const agent = node.agent}
    {@const x = node.x + PAD}
    {@const y = node.y + TOP + PAD}
    {@const level = t(AUTONOMY_TITLE_KEYS[agent.autonomy])}
    {@const name = (agent.icon || "🤖") + " " + (agent.name || "…")}
    {#if agent.id === entryId}
      <span class="entry" style:left={x+"px"} style:top={y-20+"px"}>▶ {t("agents.projects.review.entryBadge")}</span>
    {/if}
    {#if runs}
      <TeamNode {x} {y} {name} caption={level} display={memberDisplay(agent, runs[agent.id])}
        onclick={() => onselect?.(agent.id)}/>
    {:else}
      <button class="preview" type="button" aria-pressed={selected === agent.id} disabled={!onselect}
        class:paused={!agent.enabled} title={agent.name} style:left={x+"px"} style:top={y+"px"}
        style:width={size.nodeWidth+"px"} style:height={size.nodeHeight+"px"} onclick={() => onselect?.(agent.id)}>
        <span>{name}</span><small>{level}</small>
      </button>
    {/if}
  {/each}
  </div>
  <div class="legend">
    <span><svg width="26" height="8" aria-hidden="true"><path d="M1,4 H25" stroke="currentColor" /></svg>
      {t("agents.projects.review.legendAfter")}</span
    >
    <span><svg width="26" height="8" aria-hidden="true"><path d="M1,4 H25" stroke="currentColor" stroke-dasharray="4 3" /></svg>
      {t("agents.projects.review.legendAsks")}</span
    >
  </div>
</div>

<style>
  .graph {
    overflow: auto;
    padding: 4px 0;
  }

  svg {
    display: block;
    color: inherit;
    overflow: visible;
  }

  .edge:not([data-tone]) {
    stroke-width: 1.3;
    opacity: 0.55;
  }

  .edge.asks:not([data-tone]) {
    stroke-dasharray: 5 4;
  }

  .canvas { position: relative; }
  .preview {
    position: absolute;
    border-radius: 7px;
    color: var(--tabbar-active-fg, #fafafa);
    font: inherit;
    text-align: left;
    font-size: 12px;
    cursor: pointer;
    background: color-mix(in srgb, currentColor 11%, var(--tabbar-active-bg-solid, #282a36));
    border: 1px solid color-mix(in srgb, currentColor 30%, var(--tabbar-border, #444));
    padding: 4px 10px;
  }
  .preview[aria-pressed=true], .preview:hover { outline: 2px solid var(--pane-active-border, #3a6df0); }
  .preview span, .preview small { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .preview small, .loose, .entry { font-size: 10px; opacity: .75; }
  .entry { position: absolute; }
  .loose { fill: currentColor; }
  .paused { opacity: .75; }

  .legend {
    display: flex;
    gap: 16px;
    margin-top: 6px;
    font-size: 11px;
    opacity: 0.6;
  }

  .legend span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .legend svg {
    opacity: 0.8;
  }
</style>
