<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import ConsoleIcon from "$lib/agent-launch/ConsoleIcon.svelte";
  import { aiStatusStore } from "$lib/ai-mode/ai-status-store.svelte";
  import { planWindowLabel } from "$lib/ai-mode/plan-window-label";
  import { TOOL_DISPLAY_NAMES } from "$lib/ai-mode/tool-names";
  import { listedTools, type ToolId } from "$lib/ai-mode/pattern-table";
  import { newTabOptions } from "$lib/layout/new-tab-options.svelte";
  import { getCopilotPlanUsage } from "$lib/core/copilot-usage-client";
  import { t, i18n } from "$lib/i18n/i18n.svelte";
  import { formatDuration } from "$lib/statusbar/format";
  import { geminiReading, geminiChange } from "./gemini-plan";
  import { formatTokens } from "./companion";
  import { copilotReading, level, resetTime, windowsOf, type Reading, type WindowUsage } from "./plans";

  let { busy = $bindable(false) }: { busy: boolean } = $props();
  const tools: ToolId[] = ["claude", "codex", "antigravity", "copilot", "grok", "opencode", "gemini"];
  const interval = 300_000;
  const key = "termo.companion.plans.v1";
  type Readings = Partial<Record<ToolId, Reading>>;
  let readings = $state<Readings>({});
  let failed = $state<Partial<Record<ToolId, boolean>>>({});
  let now = $state(Date.now());
  let gemini = $state<Reading>();
  /** Gemini CLI only where it's installed. */
  const shown = $derived(tools.filter((tool) => listedTools(newTabOptions.agentClis).includes(tool)));
  let active = false;
  let nextReset = Infinity;

  function save(tool: ToolId, row: Reading) {
    if (!active) return;
    readings[tool] = row;
    try { localStorage.setItem(key, JSON.stringify(readings)); } catch { /* Storage unavailable. */ }
  }

  async function snapshots() {
    const rows = await invoke<Readings>("companion_plan", { tool: "snapshots" }).catch(() => null);
    for (const tool of ["claude", "codex"] as const) {
      const row = rows?.[tool];
      const current = readings[tool];
      if (row && row.at > Math.max(current?.at ?? 0, current?.ignoreBefore ?? 0) && !current?.signedOut) {
        save(tool, { ...current, ...row });
      }
    }
  }

  async function update(tool: ToolId, force: boolean) {
    try {
      if (tool === "copilot") {
        const data = await getCopilotPlanUsage(force);
        if (data.kind === "failed") throw Error();
        save(tool, data.kind === "ok" ? copilotReading(data, Date.now()) : { signedOut: true, at: 0 });
      } else {
        const data = await invoke<Partial<Reading> | null>("companion_plan", { tool });
        if (!data) throw Error();
        if (tool === "claude" && !data.windows) {
          // No quotas in this answer: only the sign-in status is fresh.
          const prior = readings.claude;
          const keep = !data.signedOut && !prior?.signedOut && (!prior?.plan || prior.plan === data.plan);
          save(tool, { at: 0, ...(keep ? prior : { ignoreBefore: Date.now() }), ...data });
        } else {
          save(tool, { at: Date.now(), ...data });
        }
      }
      failed[tool] = false;
    } catch {
      failed[tool] = true;
    }
  }

  export async function refresh(force = false) {
    if (busy || !active) return;
    busy = true;
    try {
      await Promise.all([snapshots(), ...shown.map(tool => update(tool, force))]);
      if (active) await snapshots();
    } finally {
      if (active) busy = false;
    }
  }

  function title(w: WindowUsage) {
    if (w.label && !w.windowMinutes) return w.label;
    if (w.kind === "spend") return t("companion.plans.spend");
    if (w.kind === "premium_interactions") return t("companion.plans.premium");
    if (w.kind === "chat") return t("companion.plans.chat");
    const label = planWindowLabel(w.windowMinutes);
    return [w.label, t(label.key, label.params)].filter(Boolean).join(" · ");
  }

  function date(at: number, time = true) {
    return new Date(at).toLocaleString(i18n.locale, {
      day: "numeric", month: "short", ...(time ? { hour: "2-digit", minute: "2-digit" } : {}),
    });
  }

  function tick() {
    now = Date.now();
    if (nextReset <= now) void refresh(true);
    nextReset = Infinity;
    for (const row of Object.values(readings)) {
      for (const w of windowsOf(row)) {
        const at = resetTime(w);
        if (at && at > now) nextReset = Math.min(nextReset, at);
      }
    }
  }

  onMount(() => {
    active = true;
    const readModels = () => { gemini = geminiReading(); };
    readModels();
    window.addEventListener(geminiChange, readModels);
    window.addEventListener("storage", readModels);
    try {
      const saved = JSON.parse(localStorage.getItem(key) ?? "{}");
      for (const tool of tools) {
        if (Number.isFinite(saved?.[tool]?.at)) readings[tool] = saved[tool];
      }
    } catch { /* Start with fresh readings. */ }
    void refresh();
    const clock = setInterval(tick, 1000);
    const poll = setInterval(() => void refresh(), interval);
    const stop = aiStatusStore.onStatusChange((_, entry, previous) => {
      if (previous?.status !== "running" || entry.status !== "finished" || busy) return;
      if (entry.tool === "grok" || entry.tool === "opencode" || entry.tool === "gemini" || entry.tool === "antigravity") {
        void update(entry.tool, false);
      }
    });
    let debounce: ReturnType<typeof setTimeout>;
    const unlisten = listen("agent-status", () => {
      clearTimeout(debounce);
      debounce = setTimeout(() => void snapshots(), 250);
    });
    return () => {
      stop();
      active = false;
      window.removeEventListener(geminiChange, readModels);
      window.removeEventListener("storage", readModels);
      busy = false;
      clearTimeout(debounce);
      clearInterval(clock);
      clearInterval(poll);
      void unlisten.then(stop => stop());
    };
  });
</script>

<p class="intro">{t("companion.plans.intro")}</p>
{#each shown as tool (tool)}
  {@const row = tool === "gemini" && gemini ? gemini : readings[tool]}
  {@const windows = windowsOf(row)}
  {@const local = (tool === "gemini" && !gemini) || tool === "grok" || tool === "opencode"}
  {@const stale = row?.at && (failed[tool] || now - row.at > interval * 2)}
  <section>
    <header>
      <ConsoleIcon kind={tool} size={18} />
      <strong>{TOOL_DISPLAY_NAMES[tool]}</strong>
      {#if row?.plan || row?.tier}
        <span class="badge">{[row.plan, row.tier].filter((s,i,a) => s && a.indexOf(s) === i).join(" · ")}</span>
      {/if}
    </header>
    {#if row?.signedOut}
      <p>{tool === "copilot" ? t("statusBar.copilotNeedsGhHint") : t("companion.plans.signedOut")}</p>
    {:else if local}
      <p>{t("companion.plans.local")}</p>
      {#if row?.tokens != null}
        <div>{t("companion.plans.latest", { tokens: formatTokens(row.tokens) })}</div>
      {:else if row?.providers}
        <p>{t("companion.plans.providers")}</p>
        {#each row.providers as provider}
          <div class="line"><span>{provider.provider}</span><b>{formatTokens(provider.tokens)}</b></div>
        {/each}
      {:else}
        <p>{busy ? t("companion.plans.loading") : t("companion.plans.noActivity")}</p>
      {/if}
    {:else}
      {#each windows as w}
        {@const at = resetTime(w)}
        {@const expired = at !== null && at <= now}
        <div class="window" class:expired>
          <div class="line">
            <span>{title(w)}</span>
            <b>{w.percentage.toLocaleString(i18n.locale, { maximumFractionDigits: 1 })}%</b>
          </div>
          <progress aria-label={title(w)} class={level(w.percentage)} max="100" value={Math.min(100, Math.max(0, w.percentage))}></progress>
          {#if w.total != null && w.remaining != null}
            <p>{t("companion.plans.count", { used: w.total - w.remaining, total: w.total, remaining: w.remaining })}</p>
          {/if}
          {#if expired}
            <p>{t("companion.plans.pending")}</p>
          {:else if at}
            <p>{t("companion.plans.reset", { date: date(at, !w.resetsOn) })}{#if !w.resetsOn} · {formatDuration(at - now)}{/if}</p>
          {/if}
        </div>
      {:else}
        <p>{busy ? t("companion.plans.loading") : tool === "claude" ? t("companion.plans.claude") : tool === "antigravity" ? t("companion.plans.antigravity") : t("companion.plans.unavailable")}</p>
      {/each}
      {#if row?.balance != null}<div>{t("companion.plans.credits", { balance: row.balance })}</div>{/if}
      {#if row?.resets != null}<div>{t("companion.plans.resets", { count: row.resets })}</div>{/if}
    {/if}
    {#if tool === "gemini"}<p>{t("companion.plans.gemini")}</p>{/if}
    {#if row?.at}
      <footer>{t((stale && !local) || (failed[tool] && !windows.length) ? "companion.plans.saved" : "companion.plans.updated", { date: date(row.at) })}</footer>
    {/if}
  </section>
{/each}

<style>
  section {
    display: grid;
    gap: 10px;
    border: 1px solid var(--tabbar-border, #383838);
    background: color-mix(in srgb, currentColor 3%, transparent);
    padding: 13px;
    border-radius: 10px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }
  header, .line { display: flex; align-items: center; gap: 8px; }
  header { font-size: 13px; }
  .line { justify-content: space-between; }
  .badge { margin-left: auto; padding: 3px 7px; font-size: 11px; border-radius: 5px; background: color-mix(in srgb, currentColor 9%, transparent); }
  p, footer { margin: 0; opacity: .75; font-size: 11px; line-height: 1.5; }
  .intro { font-size: 12px; }
  footer { border-top: 1px solid var(--tabbar-border, #383838); padding-top: 7px; }
  progress { display: block; width: 100%; height: 6px; margin: 5px 0; appearance: none; border: none; border-radius: 4px; overflow: hidden; background: color-mix(in srgb, currentColor 12%, transparent); }
  progress::-webkit-progress-bar { background: transparent; }
  progress::-webkit-progress-value { background: var(--fill); border-radius: 4px; }
  progress::-moz-progress-bar { background: var(--fill); }
  .normal { --fill: #41b98a; }
  .watch { --fill: #d7af44; }
  .high { --fill: #f68b44; }
  .full { --fill: #e76268; }
  .expired progress { --fill: #898989; }
</style>
