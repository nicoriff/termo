<script lang="ts">
  import { openLink } from "$lib/core/links";
  import { linkTarget, renderAnswer } from "$lib/markdown-view/markdown-render";

  /** What an agent answered, as the Markdown it writes. */
  let { text }: { text: string } = $props();

  const html = $derived(renderAnswer(text));

  /** Only web links: a path in an answer has no folder to be read from here. */
  function follow(event: MouseEvent | KeyboardEvent) {
    const link = (event.target as HTMLElement | null)?.closest<HTMLElement>("a[data-href]");
    if (!link || (event instanceof KeyboardEvent && event.key !== "Enter")) return;
    event.preventDefault();
    const target = linkTarget(link.dataset.href ?? "");
    if (target.kind === "web") void openLink(target.url).catch(() => {});
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="agent-md" onclick={follow} onkeydown={follow}>{@html html}</div>

<style>
  .agent-md {
    min-width: 0;
    line-height: 1.55;
    white-space: normal;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .agent-md :global(:is(p, ul, ol, pre, blockquote, table)) {
    margin: 0 0 10px;
  }

  .agent-md :global(:is(h1, h2, h3, h4, h5, h6)) {
    margin: 16px 0 6px;
    font-size: 1em;
    font-weight: 600;
    line-height: 1.35;
  }

  .agent-md :global(h1) {
    font-size: 1.3em;
  }

  .agent-md :global(h2) {
    font-size: 1.18em;
  }

  .agent-md :global(h3) {
    font-size: 1.07em;
  }

  .agent-md > :global(:first-child) {
    margin-top: 0;
  }

  .agent-md > :global(:last-child) {
    margin-bottom: 0;
  }

  .agent-md :global(:is(ul, ol)) {
    padding-left: 22px;
  }

  .agent-md :global(li) {
    margin: 3px 0;
  }

  .agent-md :global(li > :is(ul, ol, p)) {
    margin: 3px 0;
  }

  .agent-md :global(li:has(> input[type="checkbox"])) {
    list-style: none;
  }

  .agent-md :global(code) {
    padding: 1px 4px;
    border-radius: 3px;
    font-family: var(--terminal-font-family, ui-monospace, Consolas, monospace);
    font-size: 0.92em;
    background: rgba(127, 127, 127, 0.2);
  }

  .agent-md :global(pre) {
    padding: 10px;
    max-height: none;
    overflow-x: auto;
    border-radius: 6px;
    background: rgba(127, 127, 127, 0.14);
  }

  .agent-md :global(pre code) {
    padding: 0;
    background: none;
    white-space: pre;
    overflow-wrap: normal;
  }

  .agent-md :global(blockquote) {
    padding-left: 10px;
    border-left: 2px solid var(--tabbar-border, #2a2a2a);
    opacity: 0.85;
  }

  .agent-md :global(hr) {
    margin: 14px 0;
    border: none;
    border-top: 1px solid var(--tabbar-border, #2a2a2a);
  }

  /* A wide one scrolls by itself, not the whole answer. */
  .agent-md :global(table) {
    display: block;
    width: max-content;
    max-width: 100%;
    overflow-x: auto;
    border-collapse: collapse;
  }

  .agent-md :global(:is(th, td)) {
    min-width: 60px;
    max-width: 420px;
    padding: 5px 10px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    text-align: left;
    vertical-align: top;
  }

  .agent-md :global(:is(th, td)[align="right"]) {
    text-align: right;
  }

  .agent-md :global(:is(th, td)[align="center"]) {
    text-align: center;
  }

  .agent-md :global(th) {
    font-weight: 600;
    background: rgba(127, 127, 127, 0.1);
  }

  .agent-md :global(a[data-href]) {
    color: var(--pane-active-border, #3a6df0);
    text-decoration: underline;
    cursor: pointer;
  }
</style>
