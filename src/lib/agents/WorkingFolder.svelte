<script lang="ts" module>
  // Keep this window's picks ahead of the folders from recent sessions.
  let pickedFolders: string[] = [];
</script>

<script lang="ts">
  import { uiState } from "$lib/core/ui-state.svelte";
  import { agentSessionsStore } from "$lib/ai-mode/agent-sessions-store.svelte";
  import { samePath } from "$lib/agent-launch/folder-nav";
  import { menuKeys } from "$lib/core/menu-keys";
  import { t } from "$lib/i18n/i18n.svelte";
  import { placePanel, type PanelPlacement } from "$lib/preferences/dropdown-placement";

  let { value = $bindable(""), here, project }: {
    value: string;
    here: string | null;
    project?: string;
  } = $props();

  let control: HTMLDivElement;
  let placement = $state<PanelPlacement | null>(null);
  let recent = $state<string[]>([]);
  let pickerButton: HTMLButtonElement;
  let awaitingFolder = $state(false);
  const label = $derived(value ? value.split(/[\\/]/).filter(Boolean).pop() || value : t("agents.wizard.engine.useOwn"));
  const projectPath = $derived(project && (!here || !samePath(project, here)) ? project : null);

  function dismiss() {
    placement = null;
  }

  function choose(path: string) {
    dismiss();
    value = path;
    if (path) pickedFolders = [path, ...pickedFolders.filter(other => !samePath(path, other))].slice(0, 5);
  }

  function browse() {
    dismiss();
    awaitingFolder = true;
    uiState.pickFolder(value || project || here, choose);
  }

  $effect(() => {
    if (awaitingFolder && !uiState.agentLaunch) {
      awaitingFolder = false;
      pickerButton.focus({ preventScroll: true });
    }
  });

  function toggle() {
    if (placement) return dismiss();
    const paths: string[] = [];
    for (const path of [...pickedFolders, ...agentSessionsStore.sessions.map(s => s.cwd ?? s.projectDir)]) {
      if (!path || [value, here, project, ...paths].some(other => other && samePath(other, path))) continue;
      paths.push(path);
      if (paths.length === 5) break;
    }
    recent = paths;
    const rect = control.getBoundingClientRect();
    const width = Math.min(324, window.innerWidth - 16);
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8));
    placement = placePanel({ left, width, top: rect.top, bottom: rect.bottom }, window.innerHeight, 370);
  }

  $effect(() => {
    if (!placement) return;
    const outside = (event: Event) => {
      if (!control.contains(event.target as Node)) dismiss();
    };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("scroll", outside, true);
    window.addEventListener("resize", dismiss);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("scroll", outside, true);
      window.removeEventListener("resize", dismiss);
    };
  });
</script>

{#snippet item(path: string, title?: string)}
  {@const selected = path === value || Boolean(path && value && samePath(path, value))}
  <button type="button" role="menuitemradio" aria-checked={selected} title={path || title}
    onclick={() => choose(path)}>
    <span class="check">{selected ? "✓" : ""}</span>
    <span class="text">{title || path}{#if title && path}<small>{path}</small>{/if}</span>
  </button>
{/snippet}

<div class="working-folder" bind:this={control}>
  <button type="button" class="name" bind:this={pickerButton} title={value || t("agents.wizard.engine.workDirOwn")}
    aria-label={t("agents.folder.title") + " · " + (value || label)} onclick={browse}>
    <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true">
      <path d="M1.5 3h5l1.5 2h6.5v8h-13z" stroke="currentColor" fill="none" stroke-linejoin="round"/>
    </svg>
    <span class="text">{label}</span>
  </button>
  <button type="button" class="arrow" aria-haspopup="menu" aria-expanded={!!placement}
    aria-label={t("agents.wizard.engine.workDir")} title={t("agents.wizard.engine.workDir")} onclick={toggle}>
    <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><path d="m2 4 4 4 4-4" stroke="currentColor" fill="none"/></svg>
  </button>
  {#if placement}
    <div class="folders" role="menu" aria-label={t("agents.wizard.engine.workDir")}
      use:menuKeys={{ close: dismiss, returnTo: "previous" }}
      style:left={placement.left + "px"} style:width={placement.width + "px"}
      style:top={placement.top == null ? undefined : placement.top + "px"}
      style:bottom={placement.bottom == null ? undefined : placement.bottom + "px"}
      style:max-height={placement.maxHeight + "px"}>
      {#if value && ![here, project].some(path => path && samePath(path, value))}
        {@render item(value)}
      {/if}
      {#if projectPath}{@render item(projectPath, t("agents.folder.project"))}{/if}
      {#if here}{@render item(here, t("agents.wizard.engine.useHere"))}{/if}
      {@render item("", t("agents.wizard.engine.useOwn"))}
      {#if recent.length}
        <div class="heading">{t("agentLaunch.recentTitle")}</div>
        {#each recent as path (path)}{@render item(path)}{/each}
      {/if}
      <button type="button" class="browse" role="menuitem" onclick={browse}>{t("agents.folder.another")}</button>
    </div>
  {/if}
</div>

<style>
  .working-folder {
    display: inline-flex;
    max-width: min(190px, 100%);
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 999px;
    font-size: 11.5px;
  }
  button {
    display: flex;
    align-items: center;
    gap: 6px;
    border: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
    background: transparent;
    text-align: left;
  }
  button:hover, .folders button:focus, .arrow[aria-expanded="true"] {
    background: var(--titlebar-hover-bg, rgba(255,255,255,.09));
  }
  .name { min-width: 0; border-radius: 999px 0 0 999px; padding: 4px 9px; }
  .arrow { padding: 4px 7px; border-radius: 0 999px 999px 0; border-left: 1px solid var(--tabbar-border, #444); }
  svg, .check { flex-shrink: 0; }
  .folders {
    position: fixed;
    z-index: 410;
    box-sizing: border-box;
    overflow: auto;
    padding: 5px;
    background: var(--tabbar-active-bg-solid, #202020);
    border: 1px solid var(--tabbar-border, #404040);
    border-radius: 9px;
    box-shadow: 0 10px 28px #0005;
    font-size: 12.5px;
  }
  .folders button { width: 100%; padding: 8px; border-radius: 5px; }
  .check { width: 14px; }
  small, .text { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  small, .heading { opacity: .7; font-size: 11px; margin-top: 3px; }
  .heading, .folders .browse { border-top: 1px solid var(--tabbar-border, #444); padding: 8px 8px 5px 28px; }
</style>
