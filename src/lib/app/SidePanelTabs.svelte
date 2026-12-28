<script lang="ts">
  import { tick } from "svelte";
  import { t } from "$lib/i18n/i18n.svelte";
  import { uiState } from "$lib/core/ui-state.svelte";
  import { sidePanelStore as store } from "./side-panel-store.svelte";
  import type { PanelGroup, SidePanelId } from "./side-panel-layout";
  import { SIDE_PANEL_SECTIONS } from "./side-panel-sections";
  import { startSectionDrag } from "./side-panel-drag";
  import SidePanelIcon from "./SidePanelIcon.svelte";

  let { group, g, close, marker }: {
    group: PanelGroup & { index: number };
    g: number;
    close: (id: SidePanelId) => void;
    marker?: number;
  } = $props();

  let menu: HTMLDivElement;
  let subject = $state<SidePanelId>();
  const selected = $derived(subject ?? group.expanded);
  const previous = $derived(store.groups[g - 1]);
  const next = $derived(store.groups[g + 1]);
  const zoomLabel = $derived(t(store.zoom === null ? "sidePanel.maximize" : "sidePanel.restore"));
  const title = (id: SidePanelId) => t(SIDE_PANEL_SECTIONS[id].title);

  async function organize(event: MouseEvent, id: SidePanelId) {
    event.preventDefault();
    subject = id;
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    await tick();
    menu.showPopover();
    menu.style.left = Math.max(0, Math.min(rect.left, innerWidth - menu.offsetWidth - 4)) + "px";
    menu.style.top = Math.max(0, Math.min(rect.bottom, innerHeight - menu.offsetHeight - 4)) + "px";
    menu.querySelector("button")?.focus();
  }

  function run(action: () => void) {
    menu.hidePopover();
    action();
  }

  function select(index: number, focus = true) {
    const tabs = group.panels;
    const id = tabs[(index + tabs.length) % tabs.length];
    store.expand(group.index, id);
    if (focus) document.getElementById("side-tab-" + id)?.focus();
  }

  function onKey(event: KeyboardEvent, index: number) {
    switch (event.key) {
      case "ArrowLeft": select(index - 1); break;
      case "ArrowRight": select(index + 1); break;
      case "Home": select(0); break;
      case "End": select(-1); break;
      case "Delete":
        close(group.panels[index]);
        void tick().then(() => document.getElementById("side-tab-" + group.expanded)?.focus());
        break;
      default: return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  let lastWheel = -Infinity;
  function onWheel(event: WheelEvent) {
    const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
    if (!delta || event.ctrlKey || group.panels.length < 2) return;
    event.preventDefault();
    if (event.timeStamp - lastWheel < 150) return;
    lastWheel = event.timeStamp;
    const focus = (event.currentTarget as HTMLElement).contains(document.activeElement);
    select(group.panels.indexOf(group.expanded) + Math.sign(delta), focus);
  }
</script>

<div class="strip" data-side-strip>
  <div class="tabs" style:--tab-count={group.panels.length} role="tablist" aria-label={t("sidePanel.label")} onwheel={onWheel}>
    {#each group.panels as id, index (id)}
      <div class="tab-slot" role="presentation">
        <button
          role="tab"
          id="side-tab-{id}"
          data-side-tab={id}
          aria-label={title(id)}
          aria-selected={id === group.expanded}
          aria-controls="side-body-{id}"
          tabindex={id === group.expanded ? 0 : -1}
          title={title(id)}
          onpointerdown={(event) => startSectionDrag(event, id, title(id))}
          onclick={() => store.expand(group.index, id)}
          ondblclick={() => store.toggleMaximized(group.index)}
          onauxclick={(event) => { if (event.button === 1) close(id); }}
          oncontextmenu={(event) => organize(event, id)}
          onkeydown={(event) => onKey(event, index)}
        >
          <SidePanelIcon {id} />
        </button>
        <button
          class="tab-close"
          tabindex="-1"
          title={t(SIDE_PANEL_SECTIONS[id].close)}
          aria-label={t(SIDE_PANEL_SECTIONS[id].close)}
          onclick={() => close(id)}
        >
          <svg viewBox="0 0 10 10" width="8" height="8" aria-hidden="true">
            <path d="M0 0l10 10M10 0L0 10" stroke="currentColor" stroke-width="1" />
          </svg>
        </button>
      </div>
    {/each}
  </div>
  <button class="tool" title={t("sidePanel.organize")} aria-label={t("sidePanel.organize")} aria-haspopup="dialog" onclick={(event) => organize(event, group.expanded)}>⋯</button>
  {#if g === 0 || store.zoom !== null}
    <button class="tool" title={t("sidePanel.hide")} aria-label={t("sidePanel.hide")} onclick={() => { store.hide(); uiState.refocusTerminals(); }}>
      <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" aria-hidden="true">
        <rect x="1.5" y="2.5" width="13" height="11" rx="1" /><path d="M6 3v10" />
      </svg>
    </button>
  {/if}
  {#if marker !== undefined}<i style:left="{marker}px"></i>{/if}
</div>

<div class="options" bind:this={menu} popover="auto" role="dialog" aria-label={t("sidePanel.organize")}>
  <strong>{title(selected)}</strong>
  {#if store.groups.length > 1}
    <button onclick={() => run(() => store.toggleMaximized(group.index))}>{zoomLabel}</button>
  {/if}
  {#if group.panels.length > 1}
    <button onclick={() => run(() => store.split(selected, group.index, "above"))}>{t("sidePanel.above")}</button>
    <button onclick={() => run(() => store.split(selected, group.index, "below"))}>{t("sidePanel.below")}</button>
  {/if}
  {#if previous}
    <button onclick={() => run(() => store.move(selected, previous.index, Infinity))}>{t("sidePanel.previous")}</button>
  {/if}
  {#if next}
    <button onclick={() => run(() => store.move(selected, next.index, Infinity))}>{t("sidePanel.next")}</button>
  {/if}
  <button onclick={() => run(() => close(selected))}>{t(SIDE_PANEL_SECTIONS[selected].close)}</button>
</div>

<style>
  .strip, .tabs, button {
    display: flex;
    align-items: center;
    min-width: 0;
  }
  .strip {
    position: relative;
    height: 32px;
    flex: none;
    background: var(--tabbar-bg, #1e1e1e);
  }
  .tabs { height: 100%; flex: 1; }
  button {
    border: 0;
    color: inherit;
    background: transparent;
    cursor: pointer;
    font: inherit;
    font-size: 12px;
    padding: 0;
  }
  button:hover { background: var(--tab-hover-bg, #ffffff12); }
  button:focus-visible { outline: 1px solid var(--pane-active-border, #3a6df0); outline-offset: -2px; }
  /* Reserve room for one action even at the narrowest panel width.
     Only the right padding grows, keeping the icon under the pointer. */
  .tab-slot {
    position: relative;
    height: 100%;
    box-sizing: content-box;
    flex: 0 0 min(40px, calc((100% - 20px) / var(--tab-count)));
    min-width: 0;
    transition: padding-right 160ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  [role="tab"] {
    height: 100%;
    width: 100%;
    justify-content: center;
    opacity: 0.7;
    user-select: none;
  }
  [role="tab"]:hover { background: transparent; }
  .tab-slot:hover { background: var(--tab-hover-bg, #ffffff12); }
  .tab-slot:has([aria-selected="true"]) {
    background: color-mix(in srgb, currentColor 7%, transparent);
    box-shadow: inset 0 -2px var(--pane-active-border, #3a6df0);
  }
  [role="tab"][aria-selected="true"] { opacity: 1; }

  /* Keep the TileChrome easing with a shorter delay for the side tabs. */
  .tab-slot:hover {
    padding-right: 20px;
    transition-delay: 200ms;
  }
  .tab-close {
    position: absolute;
    top: 8px;
    right: 4px;
    width: 16px;
    height: 16px;
    justify-content: center;
    border-radius: 3px;
    visibility: hidden;
    opacity: 0;
    transform: translateX(-4px) scale(0.85);
    transition:
      visibility 0s,
      opacity 100ms ease,
      transform 140ms cubic-bezier(0.22, 1, 0.36, 1),
      background 100ms ease;
  }
  .tab-slot:hover .tab-close {
    visibility: visible;
    opacity: 0.75;
    transform: none;
    transition-delay: 230ms;
  }
  .tab-slot:hover .tab-close:hover {
    background: rgba(255, 255, 255, 0.12);
    opacity: 1;
    transition-delay: 0ms;
  }
  :global(body.termo-dragging-section) .tab-slot {
    padding-right: 0;
    transition: none;
  }
  :global(body.termo-dragging-section) .tab-close { display: none; }
  .tool { flex: 0 0 23px; height: 24px; justify-content: center; font-size: 16px; opacity: 0.8; }
  i { position: absolute; top: 3px; bottom: 3px; width: 2px; background: var(--pane-active-border, #3a6df0); pointer-events: none; }
  .options {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 4px;
    border: 1px solid var(--tabbar-border, #444);
    border-radius: 6px;
    background: var(--tabbar-bg, #1e1e1e);
    color: var(--titlebar-fg, #ddd);
    box-shadow: 0 5px 18px #0004;
  }
  .options strong { display: block; padding: 6px 9px; opacity: 0.7; font-size: 11px; }
  .options button { width: 100%; padding: 6px 9px; border-radius: 3px; }
</style>
