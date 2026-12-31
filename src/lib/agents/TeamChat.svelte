<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { askTeam, projectRuns, startTeamMission, type AgentSpec, type RunRecord } from "$lib/core/agents-client";
  import { t, type MessageKey } from "$lib/i18n/i18n.svelte";
  import { workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { agentsStore } from "./agents-store.svelte";
  import { runDisplay } from "./team-display";
  import SettingDropdown from "$lib/preferences/SettingDropdown.svelte";
  import AgentMarkdown from "./AgentMarkdown.svelte";
  import { strategies, type Plan, type Strategy } from "./team-plan";
  import LiveTeamFlow from "./LiveTeamFlow.svelte";
  import { teamTimeline, flowState, type FlowSummary } from "./team-timeline";

  let { projectId, agents, signature, entryId, openFlow, openMission, draft = $bindable("") }: {
    projectId: string;
    agents: AgentSpec[];
    signature: string;
    entryId: string;
    openFlow: (id: string, plan?: Plan) => void;
    openMission: (id: string) => void;
    draft?: string;
  } = $props();

  const label = (key: string) => key==="adaptive"? t("agents.teams.dynamic.adaptive") : t(("agents.teams.flow."+key) as MessageKey);
  const modes = ["question","coordinate","delegate"] as const;
  let mode = $state<typeof modes[number]>("question");
  let target = $state("");
  let messages = $state<RunRecord[]>([]);
  let flows = $state<FlowSummary[]>([]);
  let sending = $state(false);
  let error = $state("");
  let loadError = $state("");
  let flowError = $state("");
  let history = $state<HTMLDivElement>();
  let strategy = $state<Strategy>("auto");
  let access = $state("read");
  let reviewer = $state("");
  let security = $state("");
  let maxRounds = $state(1);
  let pauseAfterPlan = $state(false);
  let learn = $state(false);
  let budget = $state(0);
  let isolated = $state(false);
  let preview = $state<{key:string; plan:Plan}>();
  const active = $derived(agents.filter(agent => agent.enabled));
  const member = (id: string) => agents.find(agent => agent.id === id);
  const recipient = $derived(target || entryId);
  const available = $derived(recipient === "*" ? active.length > 0 : member(recipient)?.enabled && !agentsStore.isRunning(recipient));
  const busy = $derived(flows.some(flow => !flow.ended));
  const request = $derived({ objective:draft.trim(), strategy, access, reviewer, ...(strategy==="adaptive"?{security,maxRounds,pauseAfterPlan,learn,budget,isolated}:{}) });
  const key = $derived(JSON.stringify([request, agents.map(a => [a.id,a.updatedAt,a.enabled]),entryId]));
  const plan = $derived(preview?.key === key ? preview.plan : undefined);
  const canSend = $derived(mode === "question" ? available : mode === "delegate" ?
    member(entryId)?.enabled && !agentsStore.isRunning(entryId) : active.length && (!plan || !busy));
  const items = $derived(teamTimeline(projectId, [
    ...messages, ...agents.map(a => agentsStore.lastRun[a.id]).filter(Boolean),
  ], flows));
  const name = (id:string) => member(id)?.name ?? t("agents.run.deleted");
  const stepAccess = (id:string, read:boolean) => read || member(id)?.autonomy === "read" ? label("read")
    : member(id)?.autonomy === "edit" ? t("agents.teams.write") : t("agents.teams.runCommands");

  function call<T>(action: string, extra: Record<string,unknown> = {}) {
    return invoke<T>("team_flow", { request: { team: projectId, action, ...extra } });
  }

  let version = 0;
  async function refreshFlows() {
    const current = ++version;
    try {
      const next = await call<FlowSummary[]>("timeline");
      if (current !== version) return;
      const wasNearEnd = history && history.scrollHeight - history.clientHeight - history.scrollTop < 60;
      const completed = next[0]?.ended && !flows[0]?.ended;
      flows = next;
      flowError = "";
      if (wasNearEnd && completed) await scrollToEnd();
    } catch (e) { if (current === version) flowError = String(e); }
  }

  onMount(() => {
    const timer = setInterval(() => { if (!document.hidden) void refreshFlows(); }, 4000);
    return () => { clearInterval(timer); version++; };
  });

  $effect(() => {
    void signature;
    let current = true;
    void refreshFlows();
    void projectRuns(projectId, 300).then(runs => {
      if (!current) return;
      messages = runs.filter(run => run.chat || run.mission);
      loadError = "";
    }).catch(e => { if (current) loadError = String(e); });
    return () => { current = false; };
  });

  async function scrollToEnd() {
    await tick();
    if (history) history.scrollTop = history.scrollHeight;
  }
  const lastId = $derived(items.at(-1)?.id);
  $effect(() => { void lastId; void scrollToEnd(); });

  async function perform(fn: () => Promise<void>) {
    if (sending) return false;
    sending = true;
    error = "";
    try { await fn(); return true; }
    catch (e) {
      const reason = String(e);
      error = reason==="reviewer" && strategy==="adaptive" ? t("agents.teams.dynamic.qaNeeds") : reason==="access" && strategy==="adaptive" ? t("agents.teams.dynamic.permissions") : reason === "reviewer" ? t("agents.teams.reviewMissing") : reason === "access" ? t("agents.teams.accessMissing") :
        ["invalid","busy","member","stale","team","off"].includes(reason) ? label(reason) : reason;
      return false;
    } finally { sending = false; }
  }

  function control(flow: string, action: string, extra: Record<string,unknown> = {}) {
    return perform(async () => {
      await call(action, {flow,...extra});
      await refreshFlows();
    });
  }

  async function send() {
    if (!canSend || !draft.trim()) return;
    await perform(async () => {
      if (mode === "coordinate") {
        if (!plan) {
          preview = {key, plan: await call<Plan>("preview", request)};
          return;
        }
        await call("start", {plan});
        preview = undefined;
        draft = "";
        mode = "question";
        access = "read";
        await refreshFlows();
      } else if (mode === "delegate") {
        const root = await startTeamMission(projectId, draft.trim());
        messages = [...messages, root];
        draft = "";
      } else {
        const results = await askTeam(projectId, recipient, draft.trim());
        if (results.some(item => item.run)) draft = "";
        error = results.filter(item => item.error)
          .map(item => [name(item.agentId), item.error].join(" · ")).join("\n");
      }
      await scrollToEnd();
    });
  }
</script>

<div class="chat">
  <div class="history" bind:this={history} role="log" aria-label={t("agents.teams.teamActivity")}>
    {#each items as item (item.id)}
      {@const fromConsole = item.kind === "flow" ? item.flow.console : item.kind === "mission" ? item.root.mission?.fromConsole : item.batch[0].trigger === "console"}
      <div class="bubble mine">
        <small>{fromConsole ? t("agents.teams.source") : t("agents.teams.you")} · {new Date(item.at).toLocaleString()}
          {#if item.kind === "chat"} · {item.batch[0].chat?.broadcast ? t("agents.teams.channelAll") : name(item.batch[0].agentId)}{/if}
        </small>
        <div class="text">{item.kind === "chat" ? item.batch[0].chat?.message : item.kind === "mission" ? item.root.mission?.objective : item.flow.goal}</div>
      </div>
      {#if item.kind === "flow"}
        {@const flow = item.flow}
        {@const state = flowState(flow)}
        <section class="bubble flow">
          <div class="row">
            <button class="author" onclick={() => openFlow(flow.id)}>{label(flow.strategy)} ↗</button>
            <span class:warning={state==="failed"}>{state === "threshold" ? t("agents.teams.threshold") : label(state)}</span>
            <small>{flow.steps.filter(s=>s.state==="done").length}/{flow.steps.length} · USD {flow.spent.toFixed(4)}</small>
          </div>
          <LiveTeamFlow {flow} {name} {control} {sending}/>
          {#if flow.result}<AgentMarkdown text={flow.result} />{/if}
          <div class="row">
            <button onclick={() => openFlow(flow.id)}>{t("agents.teams.showFlow")}</button>
            {#if !flow.ended && !flow.cancelled}
              <button disabled={sending} onclick={() => control(flow.id,flow.paused?"resume":"pause")}>{label(flow.paused?"resume":"pause")}</button>
              <button disabled={sending} onclick={() => control(flow.id,"cancel")}>{label("cancel")}</button>
            {/if}
          </div>
        </section>
      {:else}
        {#each item.kind==="mission"?[item.root]:item.batch as run (run.id)}
          {@const signal = runDisplay(run)}
          <div class="bubble" class:team-signal={run.status === "running"} data-tone={signal.tone} style:--signal={signal.color}>
            <button class="author" onclick={() => workspaceStore.openAgentRun(run.agentId,run.id,name(run.agentId))}>
              {member(run.agentId)?.icon ?? ""} {name(run.agentId)} ↗
            </button>
            {#if run.status === "running"}
              <span class="signal-text">{signal.detail}</span>
            {:else}
              {#if run.status !== "success" || !run.summary}<small>{t("agents.teams.incomplete")}</small>{/if}
              <AgentMarkdown text={run.summary} />
            {/if}
            {#if item.kind==="mission"}
              <button onclick={() => openMission(run.id)}>{t("agents.teams.showMission")} ↗</button>
            {/if}
          </div>
        {/each}
      {/if}
    {:else}
      <p>{t("agents.teams.firstMessage")}</p>
    {/each}
  </div>
  {#if error || loadError || flowError}<div class="text warning" role="alert">{error || loadError || flowError}</div>{/if}
  <form onsubmit={(event) => {event.preventDefault();void send()}}>
    <div class="row">
      {#each modes as action}
        <button type="button" class="mode" aria-pressed={mode===action} disabled={sending}
          onclick={()=>{mode=action;error="";preview=undefined}}>{t(`agents.teams.${action}`)}</button>
      {/each}
      {#if mode==="question"}
        <SettingDropdown width="auto" label={t("agents.teams.recipient")} disabled={sending} value={target}
          options={[
            {value:"",label:`${t("agents.teams.leader")} · ${member(entryId)?.name ?? "—"}`},
            {value:"*",label:t("agents.teams.all",{n:String(active.length)})},
            ...agents.filter(a=>a.id!==entryId).map(a=>({value:a.id,label:`${a.icon} ${a.name}`})),
          ]}
          onpick={id => { target=id; error=""; }}/>
      {/if}
    </div>
    {#if mode==="coordinate"}
      <div class="row">
        <SettingDropdown width="auto" label={label("strategy")} value={strategy} disabled={sending} onpick={k => strategy=k}
          options={(["adaptive",...strategies] as Strategy[]).map(k=>({value:k,label:label(k)}))}/>
        <SettingDropdown width="auto" label={t("agents.teams.permissions")} value={access} disabled={sending} onpick={to => access=to}
          options={[{value:"read",label:label("read")},{value:"team",label:t("agents.teams.teamAccess")}]}/>
        <SettingDropdown width="auto" label={label("reviewer")} value={reviewer} disabled={sending} onpick={id => reviewer=id}
          options={[
            {value:"",label:t("agents.teams.reviewAuto")},
            ...active.filter(a=>strategy!=="adaptive" || (a.id!==entryId && a.id!==security)).map(a=>({value:a.id,label:`${label("reviewer")} · ${a.name}`})),
          ]}/>
      </div>
      {#if strategy==="adaptive"}
        <div class="row">
          <SettingDropdown width="auto" label={t("agents.teams.dynamic.securityAgent")} value={security} disabled={sending} onpick={id => security=id}
            options={[
              {value:"",label:t("agents.teams.dynamic.securityAgent")},
              ...active.filter(a=>a.id!==entryId && a.id!==reviewer).map(a=>({value:a.id,label:`${t("agents.teams.dynamic.security")} / ${a.name}`})),
            ]}/>
          <span class="pair">{t("agents.teams.dynamic.maxFixes")}
            <SettingDropdown width="auto" label={t("agents.teams.dynamic.maxFixes")} value={String(maxRounds)} disabled={sending}
              options={["0","1","2","3"].map(n=>({value:n,label:n}))} onpick={n => maxRounds=Number(n)}/>
          </span>
          <label>{label("budget")} <input type="number" required min="0" step="0.01" bind:value={budget} disabled={sending}/></label>
        </div>
        <div class="row">
          <label><input type="checkbox" disabled={sending} bind:checked={pauseAfterPlan}/> {t("agents.teams.dynamic.pausePlan")}</label>
          <label><input type="checkbox" disabled={sending} bind:checked={learn}/> {t("agents.teams.dynamic.learn")}</label>
          <label><input type="checkbox" disabled={sending} bind:checked={isolated}/> {label("isolated")}</label>
        </div>
        <small>{t("agents.teams.dynamic.adaptiveInfo")} {t("agents.teams.dynamic.readLimit")}</small>
      {/if}
      {#if plan}
        <div class="preview">
          {#if plan.adaptive}
            <div>{label("adaptive")} / {t("agents.teams.dynamic.planning")} · {name(plan.adaptive.lead)}</div>
            <div>{t("agents.teams.dynamic.workers")} · {Object.entries(plan.adaptive.workers).map(([id,cap])=>name(id)+" ("+stepAccess(id,cap==="read")+")").join(", ")}</div>
            <div>QA · {name(plan.adaptive.reviewer)}{#if plan.adaptive.security} / {t("agents.teams.dynamic.security")} · {name(plan.adaptive.security)}{/if}</div>
          {:else}
          <div class="row">
            <span>{label(plan.strategy)} · {t("agents.teams.stepCount",{n:String(plan.stages.length)})}</span>
            <button type="button" disabled={sending} onclick={() => openFlow("",plan)}>{t("agents.teams.editPlan")}</button>
          </div>
          {#each plan.stages as step,i}
            <div class="assignment"><span>{i+1} · {name(step.agent)} · {stepAccess(step.agent,step.read)}</span> {step.task}</div>
          {/each}
          {/if}
        </div>
      {/if}
      {#if access==="team"}<small class="warning">{t("agents.teams.accessHint")}</small>{/if}
    {/if}
    <textarea rows="3" maxlength="8000" bind:value={draft} disabled={sending}
      placeholder={mode==="question"?t("agents.teams.ask"):t("agents.teams.newGoal")} aria-label={t("agents.teams.newGoal")}
      onkeydown={(event) => {
        if (event.key==="Enter" && !event.shiftKey && !event.isComposing && (mode==="question" || (mode==="coordinate" && !plan && (strategy!=="adaptive" || budget>=0)))) {
          event.preventDefault();
          void send();
        }
      }}></textarea>
    <div class="actions">
      <small>{!active.length ? t("agents.teams.activate") : mode==="coordinate" ? busy ? label("busy") : t("agents.teams.planHint")
        : !canSend ? t("agents.teams.unavailable") : mode==="delegate" ? t("agents.teams.delegateHint") : t("agents.teams.chatHint")}</small>
      <button disabled={sending || !draft.trim() || !canSend}>{mode==="question"?t("agents.teams.send"):mode==="delegate"?t("agents.teams.start"):plan?.adaptive?t("agents.teams.dynamic.launch"):plan?label("start"):t("agents.teams.preview")}</button>
    </div>
  </form>
</div>

<style>
  .chat { --accent:var(--pane-active-border,#3a6df0); --line:var(--tabbar-border,#555); display:flex; flex-direction:column; height:100%; gap:12px; }
  .row,.actions { display:flex; gap:8px; align-items:center; flex-wrap:wrap; }
  .actions { flex-wrap:nowrap; justify-content:space-between; }
  .history { flex:1; min-height:116px; overflow:auto; scrollbar-width:thin; }
  .bubble { width:fit-content; max-width:90%; border-radius:10px; background:#8881; padding:10px 14px; margin-bottom:12px; overflow-wrap:anywhere; line-height:1.55; }
  .bubble.team-signal { margin: 6px 7px 12px; background: var(--signal-fill); }
  .mine { margin-left:auto; background:color-mix(in srgb,var(--accent) 17%,transparent); }
  .text { white-space:pre-wrap; }
  small { opacity:.78; }
  form { max-height:58vh; overflow:auto; display:grid; gap:8px; min-width:0; border-top:1px solid var(--line); padding-top:10px; }
  .pair { display:inline-flex; align-items:center; gap:6px; }
  button,textarea { font:inherit; color:inherit; background:var(--terminal-bg,#222); border:1px solid var(--line); border-radius:6px; padding:6px 10px; }
  textarea { width:100%; box-sizing:border-box; resize:vertical; min-width:0; }
  button { cursor:pointer; max-width:100%; }
  button:hover:not(:disabled),.mode[aria-pressed=true] { border-color:var(--accent); }
  .mode { background:transparent; border-color:transparent; }
  .mode[aria-pressed=true] { background:color-mix(in srgb,var(--accent) 14%,transparent); }
  .author { display:block; border:0; background:none; padding:0; font-weight:500; }
  .author:hover { text-decoration:underline; }
  .actions button { background:var(--accent); color:white; flex-shrink:0; }
  button:disabled { opacity:.5; cursor:default; }
  .bubble :global(pre) { overflow:auto; }
  .flow,.preview { border:1px solid var(--line); border-radius:9px; padding:12px; display:grid; gap:10px; min-width:0; }
  .flow { width:100%; max-width:100%; box-sizing:border-box; grid-template-columns:minmax(0,1fr); }
  input[type=number] {color:inherit;background:var(--terminal-bg,#222);border:1px solid var(--line);font:inherit;width:72px;padding:5px}
  .warning { color:#d78a48; }
  .preview { max-height:22vh; overflow:auto; }
  .assignment { font-size:.95em; }
  .assignment span { display:block; opacity:.75; }
</style>
