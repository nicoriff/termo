<script lang="ts">
  import { onMount } from "svelte";
  import { agentsStore } from "./agents-store.svelte";
  import { decideAgentFolder } from "$lib/core/agents-client";
  import { TOOL_DISPLAY_NAMES } from "$lib/ai-mode/tool-names";
  import { t } from "$lib/i18n/i18n.svelte";
  import { workspaceStore } from "$lib/layout/workspace-store.svelte";

  let now = $state(Date.now());
  let ready = $state("");
  let busy = $state(false);
  let error = $state("");
  const requests = $derived(agentsStore.questions.filter(q => q.folder && q.expiresAt > now));
  const q = $derived(requests[0]);
  const folder = $derived(q?.folder);
  const seconds = $derived(Math.max(0, Math.ceil(((q?.expiresAt ?? now) - now) / 1000)));
  const time = $derived(Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0"));

  onMount(() => {
    const timer = setInterval(() => now = Date.now(), 1000);
    return () => clearInterval(timer);
  });

  // A double click on the previous request must never approve the next one.
  $effect(() => {
    const id = q?.id;
    error = "";
    ready = "";
    if (!id) return;
    const timer = setTimeout(() => ready = id, 600);
    return () => clearTimeout(timer);
  });

  async function decide(id: string, allow: boolean) {
    if (busy || q?.id !== id || Date.now() >= q.expiresAt || (allow && ready !== id)) return;
    busy = true;
    try {
      await decideAgentFolder(id, allow);
      // Also clear a stale request if it already expired in the backend.
      agentsStore.questions = agentsStore.questions.filter(item => item.id !== id);
    } catch (e) {
      if (q?.id === id) error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if q && folder}
  {@const team = agentsStore.project(folder.teamId)}
  {#key q.id}
    <section aria-label={t("agents.teams.folderAccess.title")}>
      <header role="alert">
        <strong>{t("agents.teams.folderAccess.title")}</strong>
        {#if requests.length > 1}<small>{t("agents.teams.folderAccess.pending", { n: requests.length })}</small>{/if}
      </header>
      <div class="identity"><bdi>{folder.agentName}</bdi> · {TOOL_DISPLAY_NAMES[folder.engine]}{#if team} · <bdi>{team.name}</bdi>{/if}</div>
      <small>{t("agents.teams.folderAccess.path")}</small>
      <code dir="ltr">{folder.path}</code>
      <small>{t("agents.teams.folderAccess.reason")}</small>
      <p dir="auto">{folder.reason}</p>
      <p>{t("agents.teams.folderAccess.scope")}</p>
      <small>{t("agents.teams.folderAccess.expires", { time })}</small>
      {#if error}<p role="alert">{error}</p>{/if}
      <footer>
        <button class="view" type="button" onclick={() => workspaceStore.openAgentRun(q.agentId, q.runId, folder.agentName)}>{t("agents.teams.folderAccess.view")}</button>
        <button type="button" disabled={busy} onclick={() => decide(q.id, false)}>{t("agents.teams.folderAccess.deny")}</button>
        <button class="allow" type="button" disabled={busy || ready !== q.id} onclick={() => decide(q.id, true)}>{t("agents.teams.folderAccess.allow")}</button>
      </footer>
    </section>
  {/key}
{/if}

<style>
  section {
    position: fixed;
    z-index: 1200;
    bottom: 36px;
    right: 14px;
    width: min(418px, calc(100vw - 28px));
    max-height: calc(100vh - 90px);
    box-sizing: border-box;
    overflow: auto;
    overflow-wrap: anywhere;
    user-select: text;
    background: var(--tabbar-active-bg-solid, #202124);
    color: var(--tabbar-active-fg, #eee);
    border: 1px solid var(--tabbar-border, #555);
    border-radius: 10px;
    box-shadow: 0 8px 34px #0005;
    padding: 16px;
    font-size: 13px;
    line-height: 1.45;
  }
  header, footer { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  header { justify-content: space-between; }
  strong { font-size: 15px; font-weight: 600; }
  .identity { margin: 3px 0 14px; }
  small { display: block; opacity: .8; font-size: 12px; }
  code { display: block; background: #8882; white-space: pre-wrap; padding: 8px; border-radius: 5px; margin: 4px 0 10px; }
  p { margin: 4px 0 12px; }
  footer { margin-top: 14px; justify-content: flex-end; }
  button { font: inherit; color: inherit; border: 1px solid #8887; border-radius: 5px; background: transparent; padding: 5px 9px; cursor: pointer; }
  .view { margin-right: auto; padding-inline: 0; border-color: transparent; text-decoration: underline; }
  .allow { background: #265ac6; color: white; }
  button:disabled { opacity: .5; cursor: default; }
  button:enabled:hover { box-shadow: inset 0 0 0 20px #8883; }
</style>
