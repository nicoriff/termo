<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { placePanel, type PanelPlacement } from "$lib/preferences/dropdown-placement";

  let { title, text, icon = false, disabled = false, opened = $bindable(false), children }: {
    title: string;
    text: string;
    icon?: boolean;
    disabled?: boolean;
    opened?: boolean;
    children: Snippet<[() => void]>;
  } = $props();

  let trigger: HTMLButtonElement;
  let panel: HTMLDivElement | undefined = $state();
  let placement = $state<PanelPlacement | null>(null);

  function close() {
    opened = false;
    trigger.focus({ preventScroll: true });
  }

  function toggle() {
    if (opened) return close();
    const rect = trigger.getBoundingClientRect();
    const width = Math.min(344, window.innerWidth - 16);
    const left = Math.min(rect.left, window.innerWidth - width - 8);
    placement = placePanel({ left, width, top: rect.top, bottom: rect.bottom }, window.innerHeight, 360);
    opened = true;
    void tick().then(() => panel?.querySelector<HTMLElement>('[aria-pressed="true"]:enabled, [aria-haspopup="listbox"]')?.focus({ preventScroll: true }));
  }

  $effect(() => {
    if (!opened) return;
    function outside(event: Event) {
      if (!panel?.contains(event.target as Node) && !trigger.contains(event.target as Node)) opened = false;
    }
    function escape(event: KeyboardEvent) {
      // A combo open inside closes first, by itself.
      if (event.key === "Escape" && !panel?.querySelector('[aria-haspopup="listbox"][aria-expanded="true"]')) {
        event.preventDefault();
        event.stopPropagation();
        close();
      }
    }
    window.addEventListener("keydown", escape, true);
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("focusin", outside);
    window.addEventListener("scroll", outside, true);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("keydown", escape, true);
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("focusin", outside);
      window.removeEventListener("scroll", outside, true);
      window.removeEventListener("resize", close);
    };
  });
</script>

<button class="choice" class:icon bind:this={trigger} type="button" {disabled}
  aria-label={title + " · " + text} aria-expanded={opened} title={title + " · " + text} onclick={toggle}>
  <span>{text}</span><small aria-hidden="true">▾</small>
</button>
{#if opened && placement}
  <div class="choices" role="group" aria-label={title} bind:this={panel}
    style:left={placement.left + "px"} style:width={placement.width + "px"}
    style:top={placement.top == null ? undefined : placement.top + "px"}
    style:bottom={placement.bottom == null ? undefined : placement.bottom + "px"}
    style:max-height={placement.maxHeight + "px"}>
    {@render children(close)}
  </div>
{/if}

<style>
  .choice {
    display: inline-flex; align-items: center; gap: 6px;
    max-width: min(210px, 100%); padding: 5px 9px;
    color: inherit; background: transparent; cursor: pointer; font: inherit;
    font-size: 11.5px; border-radius: 99px; border: 1px solid var(--tabbar-border, #444);
  }
  .choice:hover, .choice[aria-expanded="true"] { background: var(--titlebar-hover-bg, #ffffff14); }
  .choice span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  small { font-size: 11px; }
  .choice.icon { border-color: transparent; border-radius: 8px; padding: 3px; font-size: 22px; }
  .choices {
    position: fixed; z-index: 410; overflow: auto; box-sizing: border-box; padding: 12px;
    border-radius: 10px; border: 1px solid var(--tabbar-border, #414141);
    background: var(--tabbar-active-bg-solid, #202020); box-shadow: 0 10px 28px #0006;
  }
</style>
