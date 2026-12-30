<script lang="ts">
  import { tick } from "svelte";
  import { t, type MessageKey } from "$lib/i18n/i18n.svelte";
  import { workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { agentsStore } from "./agents-store.svelte";
  import { graph, visibleLinks } from "./team-plan";
  import type { FlowSummary } from "./team-timeline";

  let {flow, name, control, sending}: {
    flow: FlowSummary;
    name: (id:string)=>string;
    control: (id:string, action:string, extra?:Record<string,unknown>)=>Promise<boolean>;
    sending: boolean;
  } = $props();

  const text = (key:string) => t(("agents.teams.dynamic."+key) as MessageKey);
  const label = (key:string) => t(("agents.teams.flow."+key) as MessageKey);
  const phase = (key:string) => text(key==="work"?"workStage":key);
  let pane = $state<HTMLDivElement>();
  let pinned = $state<number>();
  let collapsed = $state<boolean>();
  let instruction = $state("");
  let zoom = $state(.85);
  const expanded = $derived(!(collapsed ?? !!flow.ended));
  const layout = $derived(graph(flow.steps));
  const links = $derived(visibleLinks(flow.steps));
  const current = $derived.by(()=>{
    for (const state of ["failed","running","held","queued"]) {
      const n=flow.steps.findIndex(s=>s.state===state);
      if (n>=0) return n;
    }
    return flow.steps.length-1;
  });
  const index=$derived(pinned ?? current);
  const step=$derived(flow.steps[index]);
  const canControl=$derived(!flow.ended && !flow.cancelled);
  const live=$derived(step && agentsStore.lastRun[step.agent]);
  const activity=$derived(step?.state==="running" && live && live.id===step.run ? live.activity : "");
  const point=$derived(layout.points[index]);
  const x=$derived(point?.x);
  const y=$derived(point?.y);

  $effect(()=>{
    const el=pane;
    if (!el || x==null || y==null || !expanded) return;
    const left=(x+92)*zoom;
    const top=(y+36)*zoom;
    void tick().then(()=>el.scrollTo({
      left:Math.max(0,left-el.clientWidth/2), top:Math.max(0,top-el.clientHeight/2),
    }));
  });

  async function guide(){
    if (instruction.trim() && await control(flow.id,"guide",{message:instruction.trim()})) instruction="";
  }
</script>

<div class="toolbar">
  <button aria-expanded={expanded} onclick={()=>collapsed=expanded}>{text(expanded?"hide":"graph")}</button>
  {#if expanded}
    <button aria-pressed={pinned===undefined} onclick={()=>pinned=undefined}>{text("follow")}</button>
    <input type="range" min=".45" max="1.15" step=".05" bind:value={zoom} aria-label={label("zoom")}/>
  {/if}
</div>
{#if expanded && step}
  <div class="pane" bind:this={pane}>
    <div class="bounds" style:width={layout.width*zoom+"px"} style:height={layout.height*zoom+"px"}>
      <div class="map" style:transform={"scale("+zoom+")"}>
        <svg width={layout.width} height={layout.height} aria-hidden="true">
          {#each flow.steps as s,i}
            {@const b=layout.points[i]}
            {#each links[i] as d}
              {@const a=layout.points[d]}
              <path class:focus={i===index || d===index} class:live={s.state==="running"}
                d={`M${a.x+184} ${a.y+36} C${a.x+206} ${a.y+36} ${b.x-25} ${b.y+36} ${b.x} ${b.y+36} m-7 -4 l7 4 -7 4`}/>
            {/each}
          {/each}
        </svg>
        {#each flow.steps as s,i}
          {@const pos=layout.points[i]}
          <button class="node" aria-pressed={i===index} style:left={pos.x+"px"} style:top={pos.y+"px"}
            data-state={s.state} onclick={()=>pinned=i} title={s.task}>
            <span>{i+1} · {name(s.agent)}</span>
            <small>{s.phase ? phase(s.phase)+" · ":""}{label(s.state)}</small>
          </button>
        {/each}
      </div>
    </div>
  </div>
  <div class="inspector">
    <div class="toolbar">
      <span>#{index+1} · {name(step.agent)}</span>
      {#if step.read}<small>{label("read")}</small>{/if}
      {#if step.attempts}<small>{label("attempts")} {step.attempts}</small>{/if}
      {#if step.run}<button onclick={()=>workspaceStore.openAgentRun(step.agent,step.run,name(step.agent))}>{label("details")} ↗</button>{/if}
      {#if canControl && ["failed","held","running"].includes(step.state)}
        {@const action=step.state==="failed"?"retry":step.state==="held"?"approve":"stop"}
        <button disabled={sending} onclick={()=>control(flow.id,action,{index,run:step.run})}>{label(action)}</button>
      {/if}
    </div>
    <div>{step.task}</div>
    {#if step.verdict}<div class:flag={step.verdict!=="approve"}>{text(step.verdict)}</div>{/if}
    {#if step.state==="queued" && step.retryAt}<small>{text("retrying")}</small>{/if}
    {#if activity}<div>{activity}</div>{/if}
    {#if step.result && index!== (flow.ended?flow.steps.length-1:-1)}
      <div class="excerpt">{step.result==="interrupted"?label("interrupted"):step.result}</div>
    {/if}
    {#if flow.paused && flow.steps[0]?.phase==="planning" && flow.steps[0].state==="done" && !flow.steps.slice(1).some(s=>s.run)}
      <span>{text("planReady")}</span>
    {/if}
  </div>
{/if}
{#if flow.guidance?.length}
  <details><summary>{text("sent")} · {flow.guidance.length}</summary>
    {#each flow.guidance as message}<div class="excerpt">{message}</div>{/each}
  </details>
{/if}
{#if canControl && flow.steps.some(s=>["queued","held","failed"].includes(s.state) || (s.state==="running" && ["planning","quality","security"].includes(s.phase??"")))}
  <details>
    <summary>{text("guide")}</summary>
    <label>{text("guidance")}<textarea rows="2" maxlength="2000" bind:value={instruction} disabled={sending}></textarea></label>
    <button disabled={sending || !instruction.trim()} onclick={guide}>{t("agents.teams.send")}</button>
  </details>
{/if}
{#if flow.lesson}<small>{text("learned")} · {flow.lesson}</small>{/if}

<style>
  .toolbar { display:flex; align-items:center; gap:6px; flex-wrap:wrap; }
  button,textarea { color:inherit; background:var(--terminal-bg,#222); border:1px solid var(--line); padding:5px 9px; border-radius:6px; font:inherit }
  button,summary { cursor:pointer }
  button:hover,button[aria-pressed=true] { border-color:var(--accent); }
  button:disabled { opacity:.55; cursor:default; }
  textarea { width:100%; display:block; margin:6px 0; box-sizing:border-box; resize:vertical }
  .pane { overflow:auto; max-height:245px; min-width:0; padding:10px; border:1px solid var(--line); border-radius:8px; background:radial-gradient(var(--line) .7px,transparent 1px) 0 0/15px 15px; }
  .bounds { position:relative; overflow:clip; overflow-clip-margin:5px; margin:auto }
  .map { position:absolute; transform-origin:top left }
  .node { position:absolute; width:184px; height:72px; text-align:left; border-left:4px solid var(--line); }
  .node span,.node small { display:block; white-space:nowrap; text-overflow:ellipsis; overflow:hidden; }
  small {opacity:.78}
  .node[aria-pressed=true] { outline:2px solid var(--accent); outline-offset:2px; }
  [data-state=running] {border-left-color:var(--accent)}
  [data-state=failed] {border-left-color:#d67458}
  [data-state=done] {border-left-color:#4aa87b}
  [data-state=held] {border-left-color:#ca9a53}
  path { stroke:currentColor; stroke-width:1.5; opacity:.26; fill:none; }
  path.focus,path.live { stroke:var(--accent); opacity:1; stroke-width:2; }
  path.live {stroke-dasharray:7 5; animation:move .8s linear infinite}
  @keyframes move { to {stroke-dashoffset:-24} }
  @media(prefers-reduced-motion:reduce){path.live{animation:none}}
  .inspector {display:grid; gap:6px; font-size:.96em;}
  .excerpt {white-space:pre-wrap; user-select:text; max-height:10em; overflow:auto; padding:6px 10px; border-left:2px solid var(--line)}
  .flag {color:#d78a48}
</style>
