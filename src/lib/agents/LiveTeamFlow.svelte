<script lang="ts">
  import { t, type MessageKey } from "$lib/i18n/i18n.svelte";
  import { workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { stepDisplay } from "./team-display";
  import { followStep } from "./team-activity";
  import AgentMarkdown from "./AgentMarkdown.svelte";
  import TeamFlowGraph from "./TeamFlowGraph.svelte";
  import type { FlowSummary } from "./team-timeline";

  let {flow, name, control, sending}: {
    flow: FlowSummary;
    name: (id:string)=>string;
    control: (id:string, action:string, extra?:Record<string,unknown>)=>Promise<boolean>;
    sending: boolean;
  } = $props();

  const text = (key:string) => t(("agents.teams.dynamic."+key) as MessageKey);
  const label = (key:string) => t(("agents.teams.flow."+key) as MessageKey);
  let pinned = $state<number>();
  let collapsed = $state<boolean>();
  let instruction = $state("");
  let zoom = $state(.85);
  const expanded = $derived(!(collapsed ?? !!flow.ended));
  const signals = $derived(flow.steps.map(stepDisplay));
  const index = $derived(pinned ?? followStep(signals));
  const step=$derived(flow.steps[index]);
  const canControl=$derived(!flow.ended && !flow.cancelled);
  const activity = $derived(step?.state === "running" ? signals[index].detail : "");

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
  <TeamFlowGraph compact steps={flow.steps} {signals} {name} {index} {zoom} select={i => pinned = i}/>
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
      <div class="excerpt"><AgentMarkdown text={step.result==="interrupted"?label("interrupted"):step.result} /></div>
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
  .inspector {display:grid; gap:6px; font-size:.96em;}
  .excerpt {white-space:pre-wrap; user-select:text; max-height:10em; overflow:auto; padding:6px 10px; border-left:2px solid var(--line)}
  .flag {color:#d78a48}
</style>
