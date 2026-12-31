<script lang="ts">
  import { tick } from "svelte";
  import { t, type MessageKey } from "$lib/i18n/i18n.svelte";
  import { graph, visibleLinks } from "./team-plan";
  import type { Step } from "./team-activity";
  import type { Display } from "./team-display";
  import TeamNode from "./TeamNode.svelte";

  let { steps, signals, index, zoom, name, select, compact = false }: {
    steps: Step[];
    signals: Display[];
    index: number;
    zoom: number;
    name: (id: string) => string;
    select: (index: number) => void;
    compact?: boolean;
  } = $props();

  let pane: HTMLDivElement;
  const layout = $derived(graph(steps));
  const links = $derived(compact ? visibleLinks(steps) : steps.map(s => s.deps));
  const active = $derived(signals.map((s, i) => ({ ...s, i })).filter(s => s.tone === "working" || s.tone === "waiting"));
  const x = $derived(layout.points[index]?.x);
  const y = $derived(layout.points[index]?.y);
  const phase = (key: string) => t(("agents.teams.dynamic." + (key === "work" ? "workStage" : key)) as MessageKey);

  // Depend on coordinates, not the snapshot or tool messages. A refresh must
  // leave the viewport alone when the user has panned to another branch.
  $effect(() => {
    if (x == null || y == null) return;
    const left = (x + 92) * zoom;
    const top = (y + 36) * zoom;
    void tick().then(() => pane?.scrollTo({
      left: Math.max(0, left - pane.clientWidth / 2),
      top: Math.max(0, top - pane.clientHeight / 2),
    }));
  });

  let startX = 0, startY = 0;
  function pan(event: PointerEvent) {
    if (event.button !== 0 || (event.target as Element).closest("button")) return;
    startX = event.clientX + pane.scrollLeft;
    startY = event.clientY + pane.scrollTop;
    pane.setPointerCapture(event.pointerId);
  }
  function move(event: PointerEvent) {
    if (pane.hasPointerCapture(event.pointerId)) pane.scrollTo(startX - event.clientX, startY - event.clientY);
  }
</script>

<div class="pane" role="group" aria-label={t("agents.projects.review.graphLabel")}
  class:compact bind:this={pane} onpointerdown={pan} onpointermove={move}>
  <div class="bounds" style:width={layout.width * zoom + "px"} style:height={layout.height * zoom + "px"}>
    <div class="map" style:transform={"scale(" + zoom + ")"}>
      <svg width={layout.width} height={layout.height} aria-hidden="true">
        {#each steps as step, i}
          {@const b = layout.points[i]}
          {@const signal = signals[i]}
          {#each links[i] as d}
            {@const a = layout.points[d]}
            <path class="team-wire" class:focus={i === index || d === index}
              style:--signal={signal.color} data-tone={signal.tone}
              d={`M${a.x+184} ${a.y+36} C${a.x+206} ${a.y+36} ${b.x-25} ${b.y+36} ${b.x} ${b.y+36}`}/>
            <path class="team-wire head" class:focus={i === index || d === index}
              style:--signal={signal.color} data-tone={signal.tone}
              d={`M${b.x-7} ${b.y+32} l7 4 -7 4`}/>
          {/each}
        {/each}
      </svg>
      {#each steps as step, i}
        {@const signal = signals[i]}
        {@const caption = [step.phase && phase(step.phase), signal.activity && signal.status].filter(Boolean).join(" · ")}
        <TeamNode {...layout.points[i]} display={signal} name={i+1+" · "+name(step.agent)}
          {caption} task={step.task} selected={i === index} onclick={() => select(i)}/>
      {/each}
    </div>
  </div>
</div>
{#if active.length > 1 || (active.length === 1 && active[0].i !== index)}
  <div class="parallel">
    {#each active as signal (signal.i)}
      <button type="button" onclick={() => select(signal.i)} title={signal.detail} aria-pressed={signal.i === index}>
        <span style:--signal={signal.color}>{name(steps[signal.i].agent)}</span>
        <span>{signal.detail}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .pane {
    overflow: auto;
    max-height: 350px;
    min-width: 0;
    cursor: grab;
    touch-action: none;
    padding: 12px;
    border: 1px solid var(--tabbar-border, #444);
    border-radius: 9px;
    background: radial-gradient(var(--tabbar-border, #444) .7px, transparent 1px) 0 0/16px 16px;
  }
  .pane:active { cursor: grabbing; }
  .compact { max-height: 245px; }
  .bounds { position: relative; overflow: clip; overflow-clip-margin: 10px; margin: auto; }
  .map { position: absolute; transform-origin: top left; }
  path { stroke: currentColor; stroke-width: 1.5; opacity: .3; fill: none; }
  path.focus:not([data-tone=working], [data-tone=waiting]) { opacity: .68; stroke-width: 2; }
  .parallel { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(230px, 100%), 1fr)); gap: 4px 12px; }
  button {
    min-width: 0;
    padding: 4px;
    background: transparent;
    color: inherit;
    border: none;
    border-radius: 4px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    font: inherit;
    font-size: 12px;
  }
  button:hover { background: var(--titlebar-hover-bg, #8882); }
  span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  span:first-child { flex-shrink: 0; max-width: 48%; border-left: 3px solid var(--signal); padding-left: 6px; }
  span + span { opacity: .8; }
</style>
