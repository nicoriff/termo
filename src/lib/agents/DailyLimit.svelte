<script lang="ts">
  import { untrack } from "svelte";
  import { t } from "$lib/i18n/i18n.svelte";
  import { DEFAULT_DAILY_RUNS, dailyRuns } from "./project-spec";

  /**
   * A project's cap on the runs that start on their own. It's kept as 0 when
   * there's none, which is never typed: having no limit is its own checkbox.
   */
  let { value = $bindable() }: { value: number } = $props();

  // What's typed, apart from what's kept: a field left empty, or at 0,
  // keeps the last cap that made sense.
  let typed = $state<number | null>(untrack(() => value) || DEFAULT_DAILY_RUNS);
  let last = untrack(() => value) || DEFAULT_DAILY_RUNS;

  function type() {
    const runs = dailyRuns(typed);
    if (runs) value = last = runs;
  }
</script>

<div class="limit">
  <label for="daily-limit">{t("agents.projects.dialog.limit")}</label>
  <input
    id="daily-limit"
    type="number"
    min="1"
    step="1"
    disabled={value === 0}
    bind:value={typed}
    oninput={type}
    onblur={() => (typed = last)}
  />
  <span class="none">
    <input
      id="daily-unlimited"
      type="checkbox"
      checked={value === 0}
      onchange={(event) => (value = event.currentTarget.checked ? 0 : last)}
    />
    <label for="daily-unlimited">{t("agents.projects.dialog.unlimited")}</label>
  </span>
</div>
<p>{t("agents.projects.dialog.limitHint")}</p>

<style>
  .limit {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 12px;
  }

  .limit > label {
    font-weight: 600;
  }

  .none {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  input[type="number"] {
    box-sizing: border-box;
    width: 90px;
    padding: 7px 9px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 6px;
    background: var(--terminal-bg, rgba(0, 0, 0, 0.25));
    color: inherit;
    font: inherit;
    outline: none;
  }

  input[type="number"]:focus {
    border-color: var(--pane-active-border, #3a6df0);
  }

  input:disabled {
    opacity: 0.45;
  }

  input[type="checkbox"] {
    margin: 0;
    accent-color: var(--pane-active-border, #3a6df0);
  }

  p {
    margin: 5px 0 6px;
    font-size: 11.5px;
    line-height: 1.5;
    opacity: 0.6;
  }
</style>
