<script lang="ts">
  import { tick } from "svelte";
  import { askTeam, projectRuns, type AgentSpec, type RunRecord } from "$lib/core/agents-client";
  import { t } from "$lib/i18n/i18n.svelte";
  import { workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { agentsStore } from "./agents-store.svelte";
  import { renderMarkdownLite } from "./markdown-lite";

  let { projectId, agents, signature, entryId }: {
    projectId: string;
    agents: AgentSpec[];
    signature: string;
    entryId: string;
  } = $props();

  let target = $state("");
  let messages = $state<RunRecord[]>([]);
  let sending = $state(false);
  let error = $state("");
  let loadError = $state("");
  let draft = $state("");
  let history = $state<HTMLDivElement>();
  const active = $derived(agents.filter((agent) => agent.enabled));
  const member = (id: string) => agents.find((agent) => agent.id === id);
  const recipient = $derived(target || entryId);
  const canSend = $derived(recipient === "*" ? active.length > 0 : member(recipient)?.enabled && !agentsStore.isRunning(recipient));

  const exchanges = $derived.by(() => {
    const grouped = new Map<string, RunRecord[]>();
    const runs = new Map(messages.map((item) => [item.id, item]));
    for (const agent of agents) {
      const last = agentsStore.lastRun[agent.id];
      if (last?.chat?.teamId === projectId) runs.set(last.id, last);
    }
    for (const run of [...runs.values()].sort((a, b) => a.startedAt - b.startedAt)) {
      if (run.chat?.teamId !== projectId) continue;
      if (run.chat.broadcast ? recipient !== "*" : run.agentId !== recipient) continue;
      const batch = run.chat.batch;
      grouped.set(batch, [...(grouped.get(batch) ?? []), run]);
    }
    return [...grouped.values()];
  });

  $effect(() => {
    void signature;
    let current = true;
    void projectRuns(projectId, 300).then((runs) => {
      if (!current) return;
      messages = runs.filter((run) => run.chat);
      loadError = "";
    }).catch((e) => { if (current) loadError = String(e); });
    return () => { current = false; };
  });

  $effect(() => {
    void recipient;
    void exchanges.length;
    const el = history;
    if (el) void tick().then(() => { el.scrollTop = el.scrollHeight; });
  });

  async function send() {
    if (sending || !canSend || !draft.trim()) return;
    sending = true;
    error = "";
    try {
      const results = await askTeam(projectId, recipient, draft.trim());
      if (results.some((item) => item.run)) draft = "";
      error = results.filter((item) => item.error)
        .map((item) => [member(item.agentId)?.name, item.error].join(" · ")).join("\n");
    } catch (e) {
      error = String(e);
    } finally {
      sending = false;
    }
  }
</script>

<div class="chat">
  <label>{t("agents.teams.recipient")}
    <select disabled={sending} bind:value={target} onchange={() => (error = "")}>
      <option value="">{t("agents.teams.leader")} · {member(entryId)?.name ?? "—"}</option>
      <option value="*">{t("agents.teams.all", { n: String(active.length) })}</option>
      {#each agents.filter((a) => a.id !== entryId) as agent (agent.id)}
        <option value={agent.id}>{agent.icon} {agent.name}</option>
      {/each}
    </select>
  </label>
  <div class="history" bind:this={history} role="log">
    {#each exchanges as batch (batch[0].chat?.batch)}
      <div class="bubble mine">
        <small>{batch[0].trigger === "console" ? t("agents.teams.source") : t("agents.teams.you")} · {new Date(batch[0].startedAt).toLocaleString()}</small>
        <div class="text">{batch[0].chat?.message}</div>
      </div>
      {#each batch as run (run.id)}
        {@const agent = member(run.agentId)}
        <div class="bubble">
          <button class="author" onclick={() => workspaceStore.openAgentRun(run.agentId, run.id, agent?.name ?? "")}>
            {agent?.icon} {agent?.name ?? t("agents.run.deleted")} ↗
          </button>
          {#if run.status === "running"}
            <span>{run.activity || t("agents.teams.waiting")}</span>
          {:else}
            {#if run.status !== "success" || !run.summary}<small>{t("agents.teams.incomplete")}</small>{/if}
            <div>{@html renderMarkdownLite(run.summary)}</div>
          {/if}
        </div>
      {/each}
    {:else}
      <p>{t("agents.teams.emptyChat")}</p>
    {/each}
  </div>
  {#if error || loadError}<div class="text" role="alert">{error || loadError}</div>{/if}
  <form onsubmit={(event) => { event.preventDefault(); void send(); }}>
    <textarea rows="3" maxlength="8000" bind:value={draft} disabled={sending}
      placeholder={t("agents.teams.ask")} aria-label={t("agents.teams.ask")}
      onkeydown={(event) => {
        if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
          event.preventDefault();
          void send();
        }
      }}></textarea>
    <div class="actions">
      <small>{!active.length ? t("agents.teams.activate") : !canSend ? t("agents.teams.unavailable") : t("agents.teams.chatHint")}</small>
      <button disabled={sending || !draft.trim() || !canSend}>{t("agents.teams.send")}</button>
    </div>
  </form>
</div>

<style>
  .chat { display: flex; flex-direction: column; height: 100%; gap: 12px; }
  label, .actions { display: flex; gap: 12px; align-items: center; justify-content: space-between; }
  .history { flex: 1; min-height: 120px; overflow: auto; scrollbar-width: thin; }
  .bubble { width: fit-content; max-width: 88%; border-radius: 10px; background: #8881; padding: 10px 14px; margin-bottom: 12px; overflow-wrap: anywhere; line-height: 1.55; }
  .mine { margin-left: auto; background: color-mix(in srgb, var(--pane-active-border, #3a6df0) 17%, transparent); }
  .text { white-space: pre-wrap; }
  small { opacity: 0.75; }
  button, select, textarea { font: inherit; color: inherit; background: var(--terminal-bg, #222); border: 1px solid var(--tabbar-border, #555); border-radius: 6px; padding: 7px 10px; }
  textarea { width: 100%; box-sizing: border-box; resize: vertical; margin-bottom: 6px; }
  button, select { cursor: pointer; max-width: 75%; }
  .author { display: block; border: 0; background: none; padding: 0; font-weight: 600; margin-bottom: 4px; }
  .author:hover { text-decoration: underline; }
  .actions button { background: var(--pane-active-border, #3a6df0); color: white; }
  button:disabled { opacity: 0.5; cursor: default; }
  .bubble :global(pre) { overflow: auto; }
</style>
