<script lang="ts">
  import type { Display } from "./team-display";

  let { x, y, name, display, caption, task, selected, onclick }: {
    x: number;
    y: number;
    name: string;
    display: Display;
    caption?: string;
    task?: string;
    selected?: boolean;
    onclick: () => void;
  } = $props();

  const title = $derived([...new Set([name, caption, display.status, display.detail, task].filter(Boolean))].join("\n"));
</script>

<button type="button" class="team-signal" data-tone={display.tone} style:--signal={display.color}
  style:left={x+"px"} style:top={y+"px"} aria-pressed={selected} {onclick} {title}>
  <span class="name">{name}</span>
  {#if caption}<span class="caption">{caption}</span>{/if}
  <span class="signal-text">{display.detail}</span>
</button>

<style>
  button {
    cursor: pointer;
    position: absolute;
    width: 184px;
    height: 72px;
    box-sizing: border-box;
    text-align: left;
    font: inherit;
    line-height: 1.3;
    border-radius: 8px;
    padding: 6px 10px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
  }
  button:is(:hover, :focus-visible, [aria-pressed=true]) {
    outline: 2px solid var(--pane-active-border, #3a6df0);
    outline-offset: 3px;
  }
  button:focus-visible { outline-color: currentColor; }
  span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex-shrink: 0; }
  .name { font-size: 13px; font-weight: 500; }
  .caption { font-size: 11px; opacity: .76; }
  .signal-text { font-size: 12px; }
  .signal-text::before {
    content: "";
    display: inline-block;
    height: 6px;
    width: 6px;
    border-radius: 50%;
    margin: 0 6px 2px 0;
    background: var(--signal);
  }
</style>
