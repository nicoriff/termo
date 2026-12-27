<script lang="ts">
  import { SvelteSet } from "svelte/reactivity";
  import SidePanelTabs from "./SidePanelTabs.svelte";
  import { slide } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import SidePanelSection from "./SidePanelSection.svelte";
  import { SectionHost } from "./side-panel-host.svelte";
  import { t } from "$lib/i18n/i18n.svelte";
  import { uiState } from "$lib/core/ui-state.svelte";
  import SidebarResizeHandle from "./SidebarResizeHandle.svelte";
  import { sidePanelStore } from "./side-panel-store.svelte";
  import { SIDE_PANEL_SECTIONS } from "./side-panel-sections";
  import type { SidePanelId } from "./side-panel-layout";

  const GROUP_MIN_PX = 120;

  let columnEl: HTMLElement | undefined = $state();
  let resizing = $state(false);

  const groups = $derived(sidePanelStore.groups);
  const shown = $derived(sidePanelStore.shown);
  const drag = $derived(sidePanelStore.drag);
  const zoom = $derived(sidePanelStore.zoom);
  const visited = new SvelteSet<SidePanelId>();
  $effect(() => {
    for (const group of groups) visited.add(group.expanded);
    if (drag?.preview) visited.add(drag.preview);
    for (const id of visited) if (!sidePanelStore.has(id)) visited.delete(id);
  });

  function close(id: SidePanelId) {
    sidePanelStore.close(id);
    if (!sidePanelStore.shown) uiState.refocusTerminals();
  }

  /** What each section hands its header: its buttons and a note. */
  const hosts = new Map<SidePanelId, SectionHost>();
  function hostOf(id: SidePanelId): SectionHost {
    let host = hosts.get(id);
    if (!host) hosts.set(id, (host = new SectionHost()));
    return host;
  }

  function startGroupResize(event: PointerEvent, index: number) {
    if (event.button !== 0 || !columnEl) return;
    event.preventDefault();
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    const height = columnEl.getBoundingClientRect().height;
    const min = GROUP_MIN_PX / height;
    let lastY = event.clientY;
    const from = groups[index].index;
    const to = groups[index + 1].index;
    resizing = true;
    const move = (e: PointerEvent) => {
      sidePanelStore.resize(from, to, (e.clientY - lastY) / height, min);
      lastY = e.clientY;
    };
    const end = () => {
      resizing = false;
      sidePanelStore.resize(from, to, 0, min, true);
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", end);
      handle.removeEventListener("pointercancel", end);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", end);
    handle.addEventListener("pointercancel", end);
  }

  /** Double-click: the two groups share their height evenly. */
  function evenGroups(index: number) {
    const a = groups[index];
    const b = groups[index + 1];
    sidePanelStore.resize(a.index, b.index, (a.size + b.size) / 2 - a.size, 0, true);
  }

  function onResizeKey(event: KeyboardEvent, index: number) {
    if (!columnEl) return;
    const step = (event.shiftKey ? 40 : 10) / columnEl.getBoundingClientRect().height;
    if (event.key === "ArrowUp") sidePanelStore.resize(groups[index].index, groups[index + 1].index, -step, GROUP_MIN_PX / columnEl.clientHeight, true);
    else if (event.key === "ArrowDown") sidePanelStore.resize(groups[index].index, groups[index + 1].index, step, GROUP_MIN_PX / columnEl.clientHeight, true);
    else return;
    event.preventDefault();
  }
</script>

{#if shown}
  <aside
    class="side-panel"
    style="--side-width:{sidePanelStore.width}px"
    transition:slide={{ axis: "x", duration: 180, easing: cubicOut }}
    aria-label={t("sidePanel.label")}
  >
    <SidebarResizeHandle />
    <!-- Its own fixed width, so nothing reflows while the column slides. -->
    <div class="side-inner" bind:this={columnEl}>
      {#each groups as group, g (group.index)}
        {@const target = drag?.target}
        {@const active = drag?.preview && group.panels.includes(drag.preview) ? drag.preview : group.expanded}
        {@const host = hostOf(active)}
        {@const landing = target && target.kind !== "column" && target.group === group.index ? target : null}
        {#if g > 0 && zoom === null}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
          <div
            class="group-divider"
            class:resizing
            role="separator"
            aria-orientation="horizontal"
            aria-label={t("sidePanel.resizeGroups")}
            title={t("sidePanel.resizeGroups")}
            tabindex="0"
            onpointerdown={(e) => startGroupResize(e, g - 1)}
            ondblclick={() => evenGroups(g - 1)}
            onkeydown={(e) => onResizeKey(e, g - 1)}
          ></div>
        {/if}
        <div
          class="group"
          class:hidden={zoom !== null && zoom !== group.index}
          style="flex-grow:{group.size}"
          data-side-group={group.index}
        >
          <SidePanelTabs {group} {g} {close} marker={landing?.kind === "tabs" ? landing.marker : undefined} />
          <div class="section-row">
            <span class="row-title" title={t(SIDE_PANEL_SECTIONS[active].title)}>{t(SIDE_PANEL_SECTIONS[active].title)}</span>
            {#if host.note && host.note !== t(SIDE_PANEL_SECTIONS[active].title)}<span class="row-note" title={host.note}>{host.note}</span>{/if}
            <span class="spacer"></span>
            {#if host.actions}<div class="row-actions">{@render host.actions()}</div>{/if}
            <button class="row-close" title={t(SIDE_PANEL_SECTIONS[active].close)} aria-label={t(SIDE_PANEL_SECTIONS[active].close)} onclick={() => close(active)}>
              <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1 1l8 8M9 1L1 9" stroke="currentColor" stroke-width="1.1" /></svg>
            </button>
          </div>
          {#each group.panels as id (id)}
            <div class="section-body" class:hidden={active !== id} role="tabpanel" id="side-body-{id}" aria-labelledby="side-tab-{id}">
              {#if visited.has(id)}
                <SidePanelSection host={hostOf(id)} load={SIDE_PANEL_SECTIONS[id].load} />
              {/if}
            </div>
          {/each}
          {#if landing && (landing.kind === "group" || landing.marker === undefined)}
            {@const zone = landing.kind === "group" ? landing.side : "join"}
            <div class="preview {zone}"><span>{t(`sidePanel.${zone}`)}</span></div>
          {/if}
        </div>
      {/each}
    </div>
  </aside>
{:else if drag}
  <!-- Hidden or empty: a drag opens it here. -->
  <div
    class="column-drop"
    class:over={drag.target?.kind === "column"}
    style="--side-width:{sidePanelStore.width}px"
    data-side-column-drop
  ></div>
{/if}

<style>
  /* Docked at the window's left edge: the consoles make room for it rather
     than being covered. */
  .side-panel {
    position: relative;
    flex-shrink: 0;
    width: var(--side-width, 264px);
    overflow: hidden;
    border-right: 1px solid var(--tabbar-border, #2a2a2a);
    background: var(--tabbar-bg, #1e1e1e);
    color: var(--titlebar-fg, #d4d4d4);
  }

  .side-inner {
    width: var(--side-width, 264px);
    height: 100%;
    display: flex;
    flex-direction: column;
  }

  .group {
    position: relative;
    flex-basis: 0;
    flex-shrink: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .group.hidden, .section-body.hidden { display: none; }

  .section-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .section-body > :global(*) {
    flex: 1;
    min-height: 0;
  }

  .section-row {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 2px;
    height: 28px;
    background: color-mix(in srgb, var(--titlebar-fg, #d4d4d4) 7%, transparent);
    border-top: 1px solid var(--tabbar-border, #2a2a2a);
    border-bottom: 1px solid var(--tabbar-border, #2a2a2a);
  }

  .row-title {
    padding-left: 8px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    max-width: 70%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The repository or folder in view, beside the name. */
  .row-note {
    font-size: 11px;
    padding-left: 5px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 400;
    text-transform: none;
    letter-spacing: 0;
    opacity: 0.6;
  }

  /* The section's own buttons, as it styles them. */
  .row-actions {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .spacer { flex: 1; }
  .row-close {
    flex-shrink: 0;
    width: 22px;
    height: 22px;
    margin-right: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: inherit;
    opacity: 0;
    cursor: pointer;
  }

  .row-close svg {
    width: 9px;
    height: 9px;
  }

  .section-row:hover .row-close,
  .row-close:focus-visible {
    opacity: 0.7;
  }

  .row-close:hover {
    opacity: 1;
    background: var(--tab-hover-bg, rgba(255, 255, 255, 0.08));
  }

  .group-divider {
    flex-shrink: 0;
    height: 5px;
    margin: -2px 0;
    position: relative;
    z-index: 5;
    cursor: ns-resize;
    border-top: 1px solid var(--tabbar-border, #2a2a2a);
    background-clip: content-box;
    outline: none;
  }

  .group-divider:hover,
  .group-divider:focus-visible,
  .group-divider.resizing {
    background: var(--divider-hover-bg, #3a6df0);
    opacity: 0.6;
  }

  :global(body:has(.group-divider.resizing)) {
    cursor: ns-resize;
    user-select: none;
  }

  .preview {
    position: absolute;
    inset: 32px 0 0;
    z-index: 6;
    pointer-events: none;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--pane-active-border, #3a6df0) 16%, transparent);
    border: 1px solid var(--pane-active-border, #3a6df0);
  }

  .preview.above { bottom: 50%; }
  .preview.below { top: 50%; }
  .preview span {
    background: var(--tabbar-bg, #1e1e1e);
    border-radius: 4px;
    padding: 4px 8px;
    font-size: 11px;
  }

  /* Hidden or empty, while a section is dragged: where it opens. */
  .column-drop {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 40px;
    z-index: 30;
    width: var(--side-width, 264px);
    border: 2px dashed var(--pane-active-border, #3a6df0);
    border-radius: 6px;
    opacity: 0.4;
    pointer-events: auto;
  }

  .column-drop.over {
    opacity: 1;
    background: color-mix(in srgb, var(--pane-active-border, #3a6df0) 14%, transparent);
  }

  :global(.side-panel-drag-ghost) {
    position: fixed;
    top: 0;
    left: 0;
    z-index: 10000;
    padding: 3px 8px;
    border-radius: 4px;
    background: var(--pane-active-border, #3a6df0);
    color: #fff;
    font-size: 11px;
    font-weight: 600;
    pointer-events: none;
    white-space: nowrap;
  }

  :global(body.termo-dragging-section),
  :global(body.termo-dragging-section *) {
    cursor: grabbing !important;
    user-select: none;
  }
</style>
