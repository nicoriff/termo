<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n/i18n.svelte";
  import type { MessageKey } from "$lib/i18n/translate";
  import { startTeamMission, type AgentSpec } from "$lib/core/agents-client";
  import { workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { kanbanStore } from "$lib/kanban/kanban-store.svelte";
  import { agentsStore } from "./agents-store.svelte";
  import { buildStages, graph, stage, strategies, suggest, type Desk, type Strategy, type Plan } from "./team-plan";

  let { projectId, agents, entryId, initialGoal, initialPlan, initialId, onStarted }: {projectId:string; agents:AgentSpec[]; entryId:string; initialGoal:string;initialPlan?:Plan;initialId?:string;onStarted?:(id:string)=>void} = $props();
  const label = (key:string) => key==="adaptive" ? t("agents.teams.dynamic.adaptive") : t(("agents.teams.flow."+key) as MessageKey);
  const message = (e:unknown) => ["invalid","templateName","busy","repo","stale","member","off","team","interrupted"].includes(String(e)) ? label(String(e)) : String(e);
  const members = $derived([...agents].sort((a,b)=>Number(b.id===entryId)-Number(a.id===entryId)));
  const cards = $derived(kanbanStore.boards.flatMap(b=>b.tasks.map(task=>({key:b.id+"/"+task.id,b,task}))));
  let desk = $state<Desk>({templates:{},flows:[],notes:"",repeat:null});
  let selected = $state("");
  let draft = $state<Plan>({strategy:"auto",goal:"",stages:[],budget:0,isolated:false,card:""});
  let templateName = $state("");
  let strategy = $state<Strategy>("auto");
  let index = $state(0);
  let zoom = $state(1);
  let rounds = $state(2);
  let generatedRounds = $state(2);
  let at = $state("09:00");
  let notes = $state("");
  let memoryOpen = $state(false);
  let error = $state("");
  let notice = $state("");
  let busy = $state(false);
  let revision = 0;
  let loaded = $state(false);
  let target = $state("");
  let reviewer = $state("");
  let assigned = $state("");
  let model = $state("");
  let goal = $state("");
  let budget = $state(0);
  let policy = $state("");
  let contacts = $state<string[]>([]);
  const flow = $derived(desk.flows.find(f=>f.id===selected));
  const active = $derived(flow && !flow.ended && !flow.cancelled);
  const plan = $derived(flow?.plan ?? draft);
  const current = $derived(plan.stages[index]);
  const layout = $derived(graph(plan.stages));
  const source = $derived(agents.find(a=>a.id===policy));
  const name = (id:string)=> agents.find(a=>a.id===id)?.name ?? id;
  const chosen = $derived(strategy==="auto"?suggest(draft.goal):strategy);
  const card = $derived(cards.find(c=>c.key===plan.card));

  function generate(){
    draft.strategy=chosen;
    generatedRounds=rounds;
    draft.stages=buildStages(chosen,members.map(a=>a.id),label,rounds);
    index=0;
  }
  function focus(i:number){
    index=i;
    const s=plan.stages[i];
    assigned=s?.agent??"";
    model=s?.model??"";
    target="";
  }
  function select(id:string){
    selected=id;
    goal=plan.goal;
    budget=plan.budget;
    focus(Math.max(0,plan.stages.findIndex(s=>s.state!=="done")));
    notice="";
  }
  function reuse(p:Plan){
    strategy=p.strategy;
    draft={...p,stages:p.stages.map(({agent,task,deps,read,model,gate})=>({...stage(agent,task,[...deps],read),model,gate}))};
    select("");
  }
  function remove(){
    draft.stages.splice(index,1);
    for(const s of draft.stages)s.deps=s.deps.filter(d=>d!==index).map(d=>d>index?d-1:d);
    focus(Math.max(0,index-1));
  }
  async function call(action:string,extra:Record<string,unknown>={}){
    if(busy)return;
    const version=++revision;
    if(action!=="read")busy=true;
    if(action!=="read"){error="";notice="";}
    try{
      const result=await invoke<Desk>("team_flow",{request:{team:projectId,action,flow:selected,index,run:current?.run??"",...extra}});
      if(version!==revision)return;
      if (loaded && notes === desk.notes) notes=result.notes;
      desk=result;
      if(!loaded){
        notes=desk.notes;
        draft.goal=initialGoal;
        generate();
        if(initialPlan) reuse(initialPlan);
        else if(initialId && desk.flows.some(f=>f.id===initialId)) select(initialId);
        else if(!initialGoal && desk.flows.length)select(desk.flows[0].id);
        loaded=true;
      }
      if(action==="start"){
        select(desk.flows[0].id);
        onStarted?.(desk.flows[0].id);
      }
      if(action==="template"){templateName="";notice=label("saved")}
      if(action==="notes" || action==="schedule" || action==="assign" || action==="update")notice=label("saved");
    }catch(e){if(version===revision)error=message(e)}
    finally{if(action!=="read")busy=false}
  }
  async function external(fn:()=>Promise<unknown>){
    busy=true;error="";notice="";
    try{await fn();notice=label("saved")}catch(e){error=String(e)}finally{busy=false}
  }
  function pan(node: HTMLDivElement){
    let x=0,y=0;
    function down(event:PointerEvent){
      if(event.button!==0 || (event.target as Element).closest("button"))return;
      x=event.clientX+node.scrollLeft;y=event.clientY+node.scrollTop;
      node.setPointerCapture(event.pointerId);
    }
    function move(event:PointerEvent){
      if(!node.hasPointerCapture(event.pointerId))return;
      node.scrollTo(x-event.clientX,y-event.clientY);
    }
    node.addEventListener("pointerdown",down);
    node.addEventListener("pointermove",move);
    return {destroy(){
      node.removeEventListener("pointerdown",down);
      node.removeEventListener("pointermove",move);
    }};
  }
  onMount(()=>{
    void kanbanStore.init();
    void call("read");
    const timer=setInterval(()=>{if(!loaded || desk.repeat || desk.flows.some(f=>!f.ended))void call("read")},2500);
    return ()=>clearInterval(timer);
  });
</script>

{#snippet options()}
  {#each members as a}<option value={a.id}>{a.name} · {a.engine}</option>{/each}
{/snippet}

<div class="desk">
  <div class="row">
    <select aria-label={label("history")} value={selected} onchange={e=>select(e.currentTarget.value)}>
      <option value="">{label("new")}</option>
      {#each desk.flows as f}<option value={f.id}>{new Date(f.started).toLocaleString()} · {f.plan.goal.slice(0,60)}</option>{/each}
    </select>
    {#if flow && !flow.plan.adaptive}<button onclick={()=>reuse(flow!.plan)}>{label("repeat")}</button>{/if}
    {#if desk.repeat}
      <button title={desk.repeat.plan.goal} onclick={()=>reuse(desk.repeat!.plan)}>↻ {new Date(desk.repeat.next).toLocaleString()}</button>
      <button onclick={()=>call("unschedule")}>{label("unschedule")}</button>
    {/if}
  </div>
  {#if error}<div role="alert">{error}</div>{/if}
  {#if notice}<small role="status">{notice}</small>{/if}
  {#if !flow}
    <small>{label("intro")}</small>
    {#if Object.keys(desk.templates).length}
      <details>
        <summary>{label("custom")}</summary>
        {#each Object.entries(desk.templates) as [name,p]}
          <div class="row">
            <button onclick={()=>reuse({...p,goal:draft.goal,card:draft.card})}>{name} ? {p.stages.length}</button>
            <button aria-label={label("deleteTemplate")+" "+name} onclick={()=>call("deleteTemplate",{name})}>?</button>
          </div>
        {/each}
      </details>
    {/if}
    {#if cards.length}
      <select aria-label={label("card")} value={draft.card} onchange={e=>{
        draft.card=e.currentTarget.value;
        if(card) draft.goal=[card.task.title,card.task.spec,card.task.successCriteria].filter(Boolean).join("\n");
      }}>
        <option value="">{label("card")}</option>
        {#each cards as c}<option value={c.key}>{c.b.name} · #{c.task.number} {c.task.title}</option>{/each}
      </select>
    {/if}
    <textarea rows="3" aria-label={label("goal")} placeholder={label("goal")} bind:value={draft.goal}></textarea>
    <div class="row">
      <select aria-label={label("strategy")} bind:value={strategy}>
        {#each strategies as k}<option value={k}>{label(k)}{k==="auto"?" · "+label(chosen):""}</option>{/each}
      </select>
      {#if chosen==="debate"}<label>{label("rounds")} <select bind:value={rounds}>{#each [2,3,4] as n}<option value={n}>{n}</option>{/each}</select></label>{/if}
      <button class:primary={chosen!==draft.strategy || (chosen==="debate" && rounds!==generatedRounds)} onclick={generate}>{label("replace")}</button>
      <button disabled={!members.length || draft.stages.length>=32} onclick={()=>{
        draft.stages.push(stage(members[0].id,label("work"),current?[index]:[]));focus(draft.stages.length-1);
      }}>+ {label("add")}</button>
    </div>
  {:else}
    <strong>{flow.plan.goal}</strong>
    {#if flow.console}
      <small>{t("agents.teams.fromConsole")} / {t("agents.teams.consolePrivate")}</small>
    {/if}
    <div class="row">
      <span>{label(flow.cancelled?"cancelled":flow.ended?"done":flow.paused?"paused":"active")}</span>
      <span>{plan.stages.filter(s=>s.state==="done").length}/{plan.stages.length} · USD {flow.spent.toFixed(4)}{plan.budget?" / "+plan.budget:""}</span>
      {#if active}
        <button onclick={()=>call(flow?.paused?"resume":"pause")}>{label(flow.paused?"resume":"pause")}</button>
        <button onclick={()=>call("cancel")}>{label("cancel")}</button>
      {/if}
    </div>
    {#if flow.folder}<code>{flow.folder}</code>{/if}
    {#if flow.memory}<details><summary>{label("notes")}</summary><pre>{flow.memory}</pre></details>{/if}
    {#if active}
      <details open={!!plan.budget && flow.spent>=plan.budget}>
        <summary>{label("edit")}</summary>
        <textarea aria-label={label("goal")} bind:value={goal}></textarea>
        <div class="row">
          <label>{label("budget")} <input type="number" min="0" step="0.1" bind:value={budget}/></label>
          <button onclick={()=>call("update",{goal,budget})}>{label("save")}</button>
        </div>
        <small>{label("limit")}</small>
      </details>
      {#if !flow.plan.adaptive}
      <div class="row">
        <select aria-label={label("reviewer")} bind:value={reviewer}><option value="">—</option>{@render options()}</select>
        <button disabled={!reviewer} onclick={()=>call("review",{agent:reviewer,task:label("review")})}>+ {label("reviewer")}</button>
      </div>
      {/if}
    {/if}
  {/if}
  <div class="row">
    <span>{label(plan.strategy)} · {plan.stages.length}/32</span>
    <input type="range" min="0.45" max="1.5" step="0.05" bind:value={zoom} aria-label={label("zoom")}/>
    <button onclick={()=>zoom=1}>{Math.round(zoom*100)}%</button>
  </div>
  <div class="viewport" use:pan>
    <div style:width={layout.width*zoom+"px"} style:height={layout.height*zoom+"px"} class="bounds">
      <div class="canvas" style:transform={"scale("+zoom+")"} style:width={layout.width+"px"} style:height={layout.height+"px"}>
        <svg width={layout.width} height={layout.height} aria-hidden="true">
          {#each plan.stages as s,i}
            {@const b=layout.points[i]}
            {#each s.deps as d}
              {@const a=layout.points[d]}
              <path class:live={s.state==="running"} class:lit={i===index || d===index}
                d={`M${a.x+184} ${a.y+36} C${a.x+212} ${a.y+36} ${b.x-24} ${b.y+36} ${b.x} ${b.y+36} m-7 -4 l7 4 -7 4`}/>
            {/each}
          {/each}
        </svg>
        {#each plan.stages as s,i}
          {@const p=layout.points[i]}
          {@const live=agentsStore.lastRun[s.agent]}
          {@const activity=s.state==="running" && live?.id===s.run ? live.activity : ""}
          <button class="node" class:selected={i===index} data-status={s.state} style:left={p.x+"px"} style:top={p.y+"px"} onclick={()=>focus(i)} title={activity || s.task}>
            <span>{i+1} · {name(s.agent)}</span>
            <small>{activity || (s.state?label(s.state):s.task)}</small>
          </button>
        {/each}
      </div>
    </div>
  </div>

  {#if current}
    <section>
      <div class="row"><span>#{index+1} · {name(current.agent)}</span>
        {#if !flow}
          <button onclick={remove}>{label("remove")}</button>
        {:else if current.run}
          <button onclick={()=>workspaceStore.openAgentRun(current.agent,current.run!,name(current.agent))}>{label("details")}</button>
          <small>{label("attempts")} {current.attempts} · USD {current.cost?.toFixed(4)??"—"}</small>
        {/if}
      </div>
      {#if !flow}
        <div class="row">
          <select aria-label={label("agent")} bind:value={current.agent} onchange={()=>current.model=""}>{@render options()}</select>
          <input aria-label={label("model")} placeholder={label("model")} bind:value={current.model}/>
          <label><input type="checkbox" bind:checked={current.read}/> {label("read")}</label>
          <label><input type="checkbox" bind:checked={current.gate}/> {label("gate")}</label>
        </div>
        <textarea rows="2" aria-label={label("task")} bind:value={current.task}></textarea>
        {#if index}
          <div class="row">
            <small>{label("deps")}</small>
            {#each draft.stages.slice(0,index) as prior,i}
              <button class:selected={current.deps.includes(i)} aria-pressed={current.deps.includes(i)}
                onclick={()=>current.deps=current.deps.includes(i)?current.deps.filter(d=>d!==i):[...current.deps,i]}>
                {i+1} · {name(prior.agent)}
              </button>
            {/each}
          </div>
        {/if}
      {:else}
        <small>{current.task} · {current.read?label("read"):agents.find(a=>a.id===current.agent)?.autonomy} {current.model}</small>
        {#if active}
          <div class="row">
            {#if current.state==="running"}
              <button onclick={()=>call("stop")}>{label("stop")}</button>
            {:else if current.state!=="done"}
              {#if !plan.adaptive}
              <select aria-label={label("agent")} bind:value={assigned} onchange={()=>model=""}>{@render options()}</select>
              <input placeholder={label("model")} aria-label={label("model")} bind:value={model}/>
              <button onclick={()=>call("assign",{agent:assigned,model})}>{label("assign")}</button>
              {/if}
              {@const action=current.state==="failed"?"retry":current.state==="held"?"approve":"hold"}
              <button onclick={()=>call(action)}>{label(action)}</button>
            {/if}
          </div>
        {/if}
        {#if current.state==="running" && agentsStore.lastRun[current.agent]?.id===current.run}
          <small>{agentsStore.lastRun[current.agent]?.activity}</small>
        {/if}
        {#if current.verdict}<small>{t(("agents.teams.dynamic."+current.verdict) as MessageKey)}</small>{/if}
        {#if current.retryAt && current.state==="queued"}<small>{t("agents.teams.dynamic.retrying")}</small>{/if}
        {#if current.result}
          <pre>{message(current.result)}</pre>
          <div class="row">
            <button onclick={()=>{notes=[notes,current.result].filter(Boolean).join("\n");memoryOpen=true}}>{label("pin")}</button>
            {#if card}<button disabled={busy} onclick={()=>external(()=>kanbanStore.noteTask(card!.b.id,card!.task.id,current.result!))}>{label("publish")}</button>{/if}
          </div>
          {#if current.state==="done"}
            <div class="row">
              <select aria-label={label("handoff")} bind:value={target}>
                <option value="">{label("handoff")}</option>
                {#each agentsStore.teams.filter(a=>a.id!==projectId && a.entryAgentId) as team}
                  <option value={team.id}>{team.name}</option>
                {/each}
              </select>
              <button disabled={!target || busy} onclick={()=>external(async()=>{
                const run=await startTeamMission(target,label("review")+"\n\n"+current.result);
                workspaceStore.openAgentRun(run.agentId,run.id,agentsStore.agents.find(a=>a.id===run.agentId)?.name??"");
              })}>{label("send")}</button>
            </div>
          {/if}
        {/if}
      {/if}
    </section>
  {/if}
  {#if !flow}
    {@const blocked=chosen!==draft.strategy || (chosen==="debate" && rounds!==generatedRounds) || !loaded || !!desk.flows.find(f=>!f.ended) || !draft.goal.trim() || !draft.stages.length || draft.stages.length>32 || draft.stages.some(s=>!s.task.trim())}
    <div class="row">
      <label>{label("budget")} <input type="number" min="0" step="0.1" bind:value={draft.budget}/></label>
      <label><input type="checkbox" bind:checked={draft.isolated}/> {label("isolated")}</label>
    </div>
    <small>{label("limit")}</small>
    <div class="row">
      <input placeholder={label("custom")} aria-label={label("custom")} bind:value={templateName}/>
      <button disabled={busy || !templateName.trim() || !draft.stages.length} onclick={()=>call("template",{name:templateName,plan:draft})}>{label("saveTemplate")}</button>
    </div>
    {#if desk.flows.some(f=>!f.ended)}<small>{label("busy")}</small>{/if}
    <div class="row">
      <button class="primary" disabled={blocked || busy} onclick={()=>call("start",{plan:draft})}>▶ {label("start")}</button>
      <input type="time" aria-label={label("daily")} bind:value={at}/>
      <button disabled={blocked || draft.stages.some(s=>!agents.find(a=>a.id===s.agent)?.enabled) || !at || draft.isolated || draft.stages.some(s=>!s.read) || busy} onclick={()=>call("schedule",{plan:draft,at})}>{label("daily")}</button>
    </div>
  {/if}
  <details bind:open={memoryOpen}>
    <summary>{label("notes")}</summary>
    <small>{label("hint")}</small>
    <textarea rows="5" aria-label={label("notes")} bind:value={notes}></textarea>
    <button disabled={!loaded || busy} onclick={()=>call("notes",{notes})}>{label("save")}</button>
  </details>
  <details>
    <summary>{label("contacts")}</summary>
    <div class="row">
      <select aria-label={label("agent")} value={policy} onchange={e=>{
        policy=e.currentTarget.value; contacts=[...(source?.collaboration.contacts??[])];
      }}><option value="">—</option>{@render options()}</select>
      {#if source}
        <small>{label("policy")}</small>
        {#each members.filter(a=>a.id!==policy) as a}
          <label><input type="checkbox" value={a.id} bind:group={contacts}/> {a.name}</label>
        {/each}
        <button disabled={busy} onclick={()=>external(()=>agentsStore.save({...source!,collaboration:{...source!.collaboration,contacts}}))}>{label("save")}</button>
      {/if}
    </div>
  </details>
</div>

<style>
  .desk,section {display:flex;flex-direction:column;gap:12px;min-width:0;overflow-wrap:anywhere;--edge:var(--tabbar-border,#555);--accent:var(--pane-active-border,#3a6df0)}
  .row,label {display:flex;align-items:center;gap:8px;flex-wrap:wrap}
  section,details,.viewport {border:1px solid var(--edge);border-radius:9px;padding:12px}
  summary,button,select {cursor:pointer}
  summary {padding:3px 0}
  details[open] summary {margin-bottom:10px}
  textarea,select,input,button {box-sizing:border-box;max-width:100%;font:inherit;color:inherit;background:var(--terminal-bg,#222);border:1px solid var(--edge);border-radius:6px;padding:6px 9px}
  input[type=number]{width:85px}
  textarea {width:100%;resize:vertical;display:block;margin:5px 0}
  .primary {background:var(--accent);color:white}
  button:hover:not(:disabled),button.selected {outline:2px solid var(--accent);outline-offset:1px}
  button:disabled {opacity:.48;cursor:default}
  small {opacity:.78;font-size:.94em}
  pre {white-space:pre-wrap;overflow:auto;max-height:18em;font:inherit;user-select:text}
  [role=alert],.node[data-status=failed]{color:#e06b62}
  .viewport {cursor:grab;touch-action:none;overflow:auto;max-height:350px;background:radial-gradient(var(--edge) .7px,transparent 1px) 0 0/16px 16px}
  .bounds {position:relative;margin:auto;overflow:clip;overflow-clip-margin:6px}
  .canvas {transform-origin:top left;position:absolute}
  path {stroke:currentColor;opacity:.35;stroke-width:1.5;fill:none}
  path.lit,path.live {stroke:var(--accent);opacity:1;stroke-width:2}
  path.live {stroke-dasharray:6 4;animation:run .75s linear infinite}
  @keyframes run {to{stroke-dashoffset:-20}}
  @media(prefers-reduced-motion:reduce){path.live{animation:none}}
  .node {position:absolute;width:184px;height:72px;text-align:left;border-left:4px solid var(--edge)}
  .node span,.node small {display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;padding:3px 0}
  .node[data-status=running]{border-color:var(--accent)}
  .node[data-status=done]{border-left-color:#35b585}
  .node[data-status=held]{border-left-color:#dda343}
</style>
