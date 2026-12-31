<script lang="ts" generics="T extends string">
  import { tick } from "svelte";
  import { placePanel, type PanelPlacement } from "./dropdown-placement";

  /**
   * Termo's combo, everywhere one is needed. A native <select> can't be styled to
   * match the rest of the app, so this reproduces one: same look as
   * FontPicker's trigger and panel, and the keyboard behaviour a select has
   * (arrows open and move, typing jumps, Enter/Space pick, Escape closes,
   * Tab leaves). RichSelect is the one whose options explain themselves.
   */
  interface DropdownOption {
    value: T;
    label: string;
    /** Can't be picked: shown for what it says. */
    disabled?: boolean;
    /** Said on hover. */
    title?: string;
    /** The heading it goes under, said once above the first of its group. */
    group?: string;
  }

  let {
    options,
    value,
    onpick,
    onopen,
    disabled = false,
    width,
    grow = false,
    pill = false,
    id,
    placeholder,
    labelledby,
    label,
  }: {
    options: DropdownOption[];
    value: T | "";
    onpick: (value: T) => void;
    /** Called when the panel opens — for lists that may have changed since. */
    onopen?: () => void;
    disabled?: boolean;
    /** Any CSS width, where the row's 180px doesn't suit (a dialog's field);
     * "auto" takes what the label needs. */
    width?: string;
    /** Takes the room left in its row. */
    grow?: boolean;
    /** Rounded and smaller, among chips. */
    pill?: boolean;
    /** The trigger's id, for a `<label for>`. */
    id?: string;
    /** What it says while nothing is picked; without one, the first option. */
    placeholder?: string;
    /** The id of the text that names it, when that isn't beside it in a row. */
    labelledby?: string;
    /** Its accessible name, when no visible text names it. */
    label?: string;
  } = $props();

  let open = $state(false);
  let highlighted = $state(0);
  let triggerEl: HTMLButtonElement | undefined = $state();
  let panelEl: HTMLDivElement | undefined = $state();
  let placement = $state<PanelPlacement | null>(null);

  const current = $derived(options.find((option) => option.value === value) ?? (placeholder === undefined ? options[0] : undefined));

  /** The panel's own cap, and roughly what one row takes (padding, text,
   * the gap between rows) — to know whether it fits below before it's drawn. */
  const MAX_PANEL_HEIGHT = 240;
  const ROW_HEIGHT = 32;
  /** Letters typed closer than this make one word to look for. */
  const TYPING_MS = 700;
  let typed = "";
  let typedAt = 0;
  /** Moves the panel from where it was drawn to where it belongs. */
  let shift = $state("");

  function toggle() {
    open = !open;
    if (open) {
      onopen?.();
      highlighted = Math.max(
        0,
        options.findIndex((option) => option.value === value),
      );
      if (triggerEl) {
        const groups = new Set(options.map((option) => option.group).filter(Boolean)).size;
        const wanted = Math.min(MAX_PANEL_HEIGHT, (options.length + groups) * ROW_HEIGHT + 10);
        placement = placePanel(triggerEl.getBoundingClientRect(), window.innerHeight, wanted);
      }
      // The current pick in view, not scrolled off the bottom of a long list.
      shift = "";
      typed = "";
      void tick().then(() => {
        settle();
        scrollToRow(highlighted);
      });
    }
  }

  /** Long options make the panel wider than its trigger: kept inside the
   * window. And an ancestor with a transform of its own takes `fixed` as
   * relative to it: put back where it was meant to be. */
  function settle() {
    if (!panelEl || !placement) return;
    const drawn = panelEl.getBoundingClientRect();
    const left = Math.max(8, Math.min(placement.left, window.innerWidth - drawn.width - 8));
    const top = placement.top ?? window.innerHeight - (placement.bottom ?? 0) - drawn.height;
    const [x, y] = [Math.round(left - drawn.left), Math.round(top - drawn.top)];
    if (x || y) shift = `${x}px ${y}px`;
  }

  /** The next option that can be picked, `step` rows away and beyond. */
  function move(step: 1 | -1) {
    for (let i = 0, index = highlighted; i < options.length; i++) {
      index = (index + step + options.length) % options.length;
      if (options[index].disabled) continue;
      highlighted = index;
      break;
    }
    scrollToRow(highlighted);
  }

  /** To the option that starts with what's being typed; the same letter
   * again goes through the ones that start with it. */
  function find(key: string) {
    const now = Date.now();
    typed = now - typedAt < TYPING_MS ? typed + key.toLocaleLowerCase() : key.toLocaleLowerCase();
    typedAt = now;
    const word = [...typed].every((letter) => letter === typed[0]) ? typed[0] : typed;
    const from = word.length === 1 ? highlighted + 1 : highlighted;
    for (let i = 0; i < options.length; i++) {
      const index = (from + i) % options.length;
      // Past the icon some of them start with.
      const text = options[index].label.toLocaleLowerCase().replace(/^[^\p{L}\p{N}]+/u, "");
      if (options[index].disabled || !text.startsWith(word)) continue;
      highlighted = index;
      scrollToRow(index);
      return;
    }
  }

  /** By the panel's own scroll: scrollIntoView could move what's around it
   * too, and that closes it. */
  function scrollToRow(index: number) {
    const row = panelEl?.querySelectorAll<HTMLElement>('[role="option"]')[index];
    if (!panelEl || !row) return;
    const end = row.offsetTop + row.offsetHeight + 4 - panelEl.clientHeight;
    panelEl.scrollTop = Math.max(end, Math.min(panelEl.scrollTop, row.offsetTop - 4));
  }

  // The panel is placed against the window, not the page: once the page
  // scrolls or the window resizes it would float away from its trigger, so
  // it closes instead — as a native select does. Scrolling the panel's own
  // list doesn't count.
  $effect(() => {
    if (!open) return;
    const dismiss = (event: Event) => {
      if (event.type === "scroll" && panelEl?.contains(event.target as Node)) return;
      open = false;
    };
    window.addEventListener("scroll", dismiss, true);
    window.addEventListener("resize", dismiss);
    return () => {
      window.removeEventListener("scroll", dismiss, true);
      window.removeEventListener("resize", dismiss);
    };
  });

  function close() {
    open = false;
    triggerEl?.focus();
  }

  function pick(option: DropdownOption) {
    if (option.disabled) return;
    if (option.value !== value) onpick(option.value);
    close();
  }

  function onKeydown(event: KeyboardEvent) {
    if (!open) {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        toggle();
      }
      return;
    }
    if (event.key === "Escape") {
      // The panel's to close, not the dialog it may be in.
      event.stopPropagation();
      close();
    } else if (event.key === "ArrowDown") {
      move(1);
    } else if (event.key === "ArrowUp") {
      move(-1);
    } else if (event.key === "Enter" || event.key === " ") {
      if (options[highlighted]) pick(options[highlighted]);
    } else if (event.key === "Tab") {
      open = false;
      return;
    } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      find(event.key);
    } else {
      return;
    }
    event.preventDefault();
  }
</script>

<div
  class="dropdown"
  class:pill
  style:width={grow ? "auto" : width}
  style:flex={grow ? "1 1 140px" : width ? "0 1 auto" : undefined}
>
  <button
    bind:this={triggerEl}
    {id}
    class="dropdown-trigger"
    class:open
    type="button"
    {disabled}
    onclick={toggle}
    onkeydown={onKeydown}
    aria-labelledby={labelledby}
    aria-label={label}
    aria-haspopup="listbox"
    aria-expanded={open}
    title={current?.title}
  >
    <span>{current?.label ?? placeholder ?? ""}</span>
    <svg viewBox="0 0 10 6" width="9" height="6">
      <path d="M0 0l5 5 5-5" fill="none" stroke="currentColor" stroke-width="1" />
    </svg>
  </button>

  {#if open}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="dropdown-backdrop" onpointerdown={() => (open = false)}></div>
    <div
      class="dropdown-panel"
      role="listbox"
      bind:this={panelEl}
      style:left={placement ? `${placement.left}px` : undefined}
      style:min-width={placement ? `${placement.width}px` : undefined}
      style:translate={shift || undefined}
      style:top={placement?.top !== undefined ? `${placement.top}px` : undefined}
      style:bottom={placement?.bottom !== undefined ? `${placement.bottom}px` : undefined}
      style:max-height={placement ? `${placement.maxHeight}px` : undefined}
    >
      {#each options as option, index (option.value)}
        {#if option.group && option.group !== options[index - 1]?.group}
          <div class="dropdown-group" role="presentation">{option.group}</div>
        {/if}
        <button
          type="button"
          tabindex="-1"
          class="dropdown-item"
          class:selected={option.value === value}
          class:highlighted={index === highlighted}
          role="option"
          aria-selected={option.value === value}
          disabled={option.disabled}
          title={option.title}
          onmouseenter={() => (highlighted = index)}
          onclick={() => pick(option)}
        >
          <span>{option.label}</span>
          {#if option.value === value}
            <svg viewBox="0 0 12 10" width="11" height="9">
              <path d="M1 5l3.5 3.5L11 1" fill="none" stroke="currentColor" stroke-width="1.4" />
            </svg>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .dropdown {
    position: relative;
    width: 180px;
    min-width: 0;
    max-width: 100%;
    flex-shrink: 0;
  }

  .pill {
    max-width: min(210px, 100%);
  }

  /* Same look as FontPicker's trigger and panel, so every combo matches. */
  .dropdown-trigger {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    box-sizing: border-box;
    font: inherit;
    font-size: 12px;
    padding: 6px 8px;
    border-radius: 4px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    background: transparent;
    color: inherit;
    cursor: pointer;
    text-align: left;
  }

  .pill .dropdown-trigger {
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 11.5px;
  }

  .dropdown-trigger:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .dropdown-trigger span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dropdown-trigger:hover,
  .dropdown-trigger.open,
  .dropdown-trigger:focus-visible {
    border-color: var(--pane-active-border, #3a6df0);
    outline: none;
  }

  .dropdown-trigger svg {
    flex-shrink: 0;
    opacity: 0.7;
    transition: transform 120ms ease;
  }

  .dropdown-trigger.open svg {
    transform: rotate(180deg);
  }

  .dropdown-backdrop {
    position: fixed;
    inset: 0;
    z-index: 199;
  }

  /* Fixed, placed by placePanel: a scrolling section can't clip it, and it
     opens upwards when the trigger is near the window's bottom. */
  .dropdown-panel {
    position: fixed;
    z-index: 200;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px;
    box-sizing: border-box;
    max-width: min(440px, calc(100vw - 16px));
    overflow-y: auto;
    scrollbar-width: thin;
    background: var(--tabbar-active-bg-solid, #1e1e1e);
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 6px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
  }

  .dropdown-group {
    flex-shrink: 0;
    padding: 7px 8px 3px;
    color: var(--titlebar-fg, #d4d4d4);
    font-size: 10.5px;
    font-weight: 600;
    opacity: 0.6;
  }

  .dropdown-item {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 8px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--titlebar-fg, #d4d4d4);
    font: inherit;
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }

  .dropdown-item span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dropdown-item.highlighted {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
  }

  .dropdown-item:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .dropdown-item.selected {
    color: var(--pane-active-border, #3a6df0);
  }
</style>
