<script lang="ts">
  import { onMount } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { t, type MessageKey } from "$lib/i18n/i18n.svelte";
  import { appConfigStore } from "$lib/core/app-config.svelte";
  import { uiState } from "$lib/core/ui-state.svelte";
  import type { CatalogItem, ComponentClass, SourceId } from "$lib/core/marketplace-client";
  import { openPreferencesWindow } from "$lib/core/window-client";
  import SettingDropdown from "$lib/preferences/SettingDropdown.svelte";
  import { catalogStore } from "./catalog-store.svelte";
  import { groupItems, matchesFacets, matchItems, type Facets, type SortMode } from "./filter";
  import MarketplaceResults from "./MarketplaceResults.svelte";
  import MarketplaceDetail from "./MarketplaceDetail.svelte";

  const WARNING_KEYS: Record<string, MessageKey> = {
    "claude-cli-missing": "marketplace.claudeCliMissing",
    "claude-cli-failed": "marketplace.claudeCliFailed",
  };

  const CLASS_FILTERS: { value: ComponentClass; key: MessageKey }[] = [
    { value: "plugin", key: "marketplace.classes.plugin" },
    { value: "mcp", key: "marketplace.classes.mcp" },
    { value: "skill", key: "marketplace.classes.skill" },
  ];

  let query = $state("");
  /** What the list is actually showing results for — set from `query` on Enter. */
  let submittedQuery = $state("");
  let highlighted = $state(0);
  // By id, not by object: install/uninstall replace catalogStore.items with
  // fresh objects (see refreshAfterChange in catalog-store.svelte.ts), so
  // holding the object itself would leave the open detail view stuck
  // showing pre-install state (still-empty installedIn) even though the
  // install went through — looking closed but actually just stale.
  let selectedId = $state<string | null>(null);
  const selected = $derived<CatalogItem | null>(
    selectedId === null
      ? null
      : (catalogStore.items.find((item) => item.id === selectedId) ??
          catalogStore.mcpItems.find((item) => item.id === selectedId) ??
          null),
  );
  let classFilter = $state<ComponentClass | null>(null);
  let installedOnly = $state(false);
  let withSkillsOnly = $state(false);
  let sort = $state<SortMode>("installs");
  let inputEl: HTMLInputElement | undefined = $state();

  const facets = $derived<Facets>({
    classes: classFilter ? [classFilter] : [],
    installedOnly,
    withSkillsOnly,
  });
  const showsMcp = $derived.by(() => {
    const classes = facets.classes ?? [];
    return classes.length === 0 || classes.includes("mcp");
  });
  // The Claude catalog is downloaded once and scored locally; the MCP
  // registry already filtered its results server-side, so those are only
  // run through the facet checks, never re-scored against the query text —
  // its own idea of a match doesn't have to agree with scoreItem's.
  const localMatches = $derived(matchItems(catalogStore.items, submittedQuery, facets, sort));
  const mcpVisible = $derived(showsMcp ? catalogStore.mcpItems.filter((item) => matchesFacets(item, facets)) : []);
  /** The panel shows at once, empty: the list goes in after its first
   * paint, so opening never waits on drawing hundreds of rows. */
  let ready = $state(false);
  onMount(() => {
    const frame = requestAnimationFrame(() => requestAnimationFrame(() => (ready = true)));
    return () => cancelAnimationFrame(frame);
  });

  /** The plugins are a few hundred: listed a screenful at a time. */
  const PLUGIN_PAGE = 40;
  let pluginLimit = $state(PLUGIN_PAGE);
  const allGroups = $derived(ready ? groupItems([...mcpVisible, ...localMatches]) : []);
  const hiddenPlugins = $derived(
    Math.max(0, (allGroups.find((group) => group.class === "plugin")?.items.length ?? 0) - pluginLimit),
  );
  const groups = $derived(
    allGroups.map((group) => (group.class === "plugin" ? { ...group, items: group.items.slice(0, pluginLimit) } : group)),
  );
  // In the order they're listed, so the arrow keys and Enter walk the rows
  // as they show.
  const matches = $derived(groups.flatMap((group) => group.items));
  /** Something is still on its way: the catalog, a search, the first paint. */
  const fetching = $derived(!ready || catalogStore.loading || (showsMcp && catalogStore.mcpLoading));

  void catalogStore.load();
  catalogStore.useDefaultSource();
  void catalogStore.loadSources();

  /** Product names: shown as they are in every language. */
  const SOURCE_NAMES: Record<SourceId, string> = { official: "Official MCP Registry", smithery: "Smithery" };
  const sourceOptions = (Object.keys(SOURCE_NAMES) as SourceId[]).map((id) => ({ value: id, label: SOURCE_NAMES[id] }));

  /** The dropdown's own keys (arrows, Enter, Escape) are its own: they
   * don't also move the list behind it or close the panel. */
  function keepKeys(event: KeyboardEvent) {
    if (["ArrowDown", "ArrowUp", "Enter", " ", "Escape"].includes(event.key)) event.stopPropagation();
  }

  /** Opens Preferences on the marketplace's page, where a source's key goes. */
  function openSourceSettings() {
    void openPreferencesWindow("marketplace");
  }

  // Both the local filter and the registry search run on what was submitted
  // with Enter, not on every keystroke. Starts empty, so opening the panel
  // still fetches the "browse everything" first page right away.
  $effect(() => {
    void catalogStore.searchMcp(submittedQuery);
  });

  // Clearing the box is the one change that doesn't wait for Enter: there's
  // nothing left to type, so it goes straight back to the full list.
  $effect(() => {
    if (query.trim() === "") submittedQuery = "";
  });

  $effect(() => {
    if (!selected) inputEl?.focus();
  });

  // A new search restarts the selection at the top, so Enter always opens the
  // best match rather than whatever row the previous query left highlighted.
  $effect(() => {
    void submittedQuery;
    void classFilter;
    highlighted = 0;
    pluginLimit = PLUGIN_PAGE;
  });

  function close() {
    uiState.closeMarketplace();
  }

  function onKeydown(event: KeyboardEvent) {
    // The panel owns the keyboard while it's open (MainWindow's window-level
    // handler bails out on overlayOpen), so nothing here reaches the console.
    event.stopPropagation();
    if (event.key === "Escape") {
      // Escape backs out one level at a time: detail, then list, then shut.
      if (selected) selectedId = null;
      else close();
    } else if (selected) {
      return;
    } else if (event.key === "ArrowDown") {
      highlighted = matches.length === 0 ? 0 : (highlighted + 1) % matches.length;
    } else if (event.key === "ArrowUp") {
      highlighted = matches.length === 0 ? 0 : (highlighted - 1 + matches.length) % matches.length;
    } else if (event.key === "Enter") {
      // Enter searches what's typed; once that's what the list shows, the
      // next Enter opens the highlighted result.
      if (query.trim() !== submittedQuery) {
        submittedQuery = query.trim();
      } else {
        const item = matches[highlighted];
        if (item) selectedId = item.id;
      }
    } else {
      return;
    }
    event.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="mp-backdrop" onpointerdown={close} transition:fade={{ duration: 120 }}></div>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="mp-panel"
  role="dialog"
  tabindex="-1"
  aria-label={t("marketplace.title")}
  onpointerdown={(event) => event.stopPropagation()}
  onkeydown={onKeydown}
  transition:fly={{ x: 420, duration: 180, easing: cubicOut }}
>
  <header class="mp-header">
    <h1>
      {t("marketplace.title")}
      {#if fetching}<span class="spinner" role="status" aria-label={t("marketplace.loading")}></span>{/if}
    </h1>
    <div class="mp-actions">
      {#if appConfigStore.aiModeEnabled}
        <button onclick={()=>{close();uiState.openProjectDialog(null,true)}}>{t("agents.teams.flow.templates")}</button>
      {/if}
      <button onclick={() => void catalogStore.load(true)} disabled={catalogStore.loading}>
        {catalogStore.loading ? t("marketplace.loading") : t("marketplace.refresh")}
      </button>
      <button onclick={close} aria-label={t("marketplace.close")}>✕</button>
    </div>
  </header>

  {#if selected}
    <!-- Keyed so opening another item starts its detail view clean, rather
         than carrying over a half-finished confirmation from the last one. -->
    {#key selected.id}
      <MarketplaceDetail
        item={selected}
        canInstall={catalogStore.claudeCliAvailable}
        onback={() => (selectedId = null)}
      />
    {/key}
  {:else}
    <input
      bind:this={inputEl}
      bind:value={query}
      class="mp-input"
      placeholder={t("marketplace.searchPlaceholder")}
      aria-label={t("marketplace.searchPlaceholder")}
    />

    {#if showsMcp}
      <!-- Where MCP servers are searched. The source of what's listed is
           credited by name and mark, with the way to its own site. -->
      <div class="mp-source">
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="mp-source-pick" onkeydown={keepKeys}>
          <span class="mp-source-label">{t("marketplace.sourcePick")}</span>
          <SettingDropdown
            options={sourceOptions}
            value={catalogStore.mcpSource}
            onpick={(value) => catalogStore.setSource(value as SourceId)}
          />
        </div>
        <button class="mp-source-link" title={t("marketplace.sourceSettings")} onclick={() => void openSourceSettings()}>
          {t("marketplace.sourceSettingsShort")}
        </button>
      </div>
    {/if}

    <div class="mp-filters">
      {#each CLASS_FILTERS as filter (filter.value)}
        <button
          class="chip"
          class:on={classFilter === filter.value}
          onclick={() => (classFilter = classFilter === filter.value ? null : filter.value)}
        >
          {t(filter.key)}
        </button>
      {/each}
      <button class="chip" class:on={installedOnly} onclick={() => (installedOnly = !installedOnly)}>
        {t("marketplace.filterInstalled")}
      </button>
      <button class="chip" class:on={withSkillsOnly} onclick={() => (withSkillsOnly = !withSkillsOnly)}>
        {t("marketplace.filterSkills")}
      </button>
      <span class="spacer"></span>
      <!-- Sorted by downloads by default: it's the only popularity signal
           these catalogs publish, and with 300+ entries it's what makes the
           list readable before you type anything. -->
      <button
        class="chip"
        title={t("marketplace.sortHint")}
        onclick={() => (sort = sort === "installs" ? "relevance" : "installs")}
      >
        {sort === "installs" ? t("marketplace.sortInstalls") : t("marketplace.sortRelevance")}
      </button>
    </div>

    {#each catalogStore.warnings as warning (warning)}
      {#if WARNING_KEYS[warning]}
        <p class="mp-warning">{t(WARNING_KEYS[warning])}</p>
      {/if}
    {/each}

    {#if catalogStore.error}
      <p class="mp-warning">{catalogStore.error}</p>
    {/if}

    {#if showsMcp && catalogStore.mcpError}
      <p class="mp-warning">{catalogStore.mcpError}</p>
    {/if}

    {#if groups.length === 0}
      {#if fetching}
        <div class="mp-fetching">
          <span class="spinner big" aria-hidden="true"></span>
          <p>{showsMcp && catalogStore.mcpLoading ? t("marketplace.loadingMcp") : t("marketplace.loading")}</p>
        </div>
      {:else}
        <p class="mp-empty">{catalogStore.items.length === 0 ? t("marketplace.noCatalog") : t("marketplace.noResults")}</p>
      {/if}
    {:else}
      <MarketplaceResults
        {groups}
        mcpSource={SOURCE_NAMES[catalogStore.mcpSource]}
        {highlighted}
        mcpLoading={showsMcp && catalogStore.mcpLoading}
        mcpHasMore={showsMcp && catalogStore.mcpHasMore}
        {hiddenPlugins}
        onmoremcp={() => void catalogStore.loadMoreMcp()}
        onmoreplugins={() => (pluginLimit += PLUGIN_PAGE * 2)}
        onpick={(item) => (selectedId = item.id)}
        onhighlight={(index) => (highlighted = index)}
      />
    {/if}
  {/if}
</div>

<style>
  .mp-backdrop {
    position: absolute;
    inset: 0;
    z-index: 599;
    background: rgba(0, 0, 0, 0.35);
  }

  .mp-panel {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 600;
    width: min(420px, 100%);
    display: flex;
    flex-direction: column;
    background: var(--tabbar-active-bg, #1e1e1e);
    border-left: 1px solid var(--tabbar-border, #2a2a2a);
    box-shadow: -8px 0 32px rgba(0, 0, 0, 0.45);
    overflow: hidden;
  }

  .mp-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--tabbar-border, #2a2a2a);
  }

  h1 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--titlebar-fg, #d4d4d4);
  }

  .mp-actions {
    display: flex;
    gap: 6px;
  }

  .mp-actions button {
    padding: 4px 8px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 4px;
    background: transparent;
    color: var(--titlebar-fg, #d4d4d4);
    font-size: 11px;
    cursor: pointer;
  }

  .mp-actions button:hover:not(:disabled) {
    border-color: var(--pane-active-border, #3a6df0);
  }

  .mp-actions button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .mp-input {
    margin: 0;
    padding: 10px 12px;
    border: none;
    border-bottom: 1px solid var(--tabbar-border, #2a2a2a);
    background: transparent;
    color: var(--titlebar-fg, #d4d4d4);
    font: inherit;
    font-size: 13px;
  }

  .mp-input:focus {
    outline: none;
  }

  .mp-source {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--tabbar-border, #2a2a2a);
    font-size: 11px;
    color: var(--titlebar-fg, #d4d4d4);
  }

  .mp-source-pick {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .mp-source-label {
    flex-shrink: 0;
    opacity: 0.6;
  }

  .mp-source-link {
    flex-shrink: 0;
    padding: 0;
    border: none;
    background: none;
    color: var(--pane-active-border, #3a6df0);
    font: inherit;
    cursor: pointer;
  }

  .mp-filters {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--tabbar-border, #2a2a2a);
  }

  .spacer {
    flex: 1;
  }

  .chip {
    padding: 3px 8px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 999px;
    background: transparent;
    color: var(--titlebar-fg, #d4d4d4);
    font-size: 10px;
    cursor: pointer;
  }

  .chip.on {
    border-color: var(--pane-active-border, #3a6df0);
    color: var(--pane-active-border, #3a6df0);
  }

  h1 {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .spinner {
    width: 11px;
    height: 11px;
    border: 2px solid color-mix(in srgb, var(--pane-active-border, #3a6df0) 25%, transparent);
    border-top-color: var(--pane-active-border, #3a6df0);
    border-radius: 50%;
    animation: mp-spin 0.8s linear infinite;
  }

  .spinner.big {
    width: 22px;
    height: 22px;
    border-width: 2.5px;
  }

  .mp-fetching {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 40px 12px;
    font-size: 11px;
    color: var(--titlebar-fg, #d4d4d4);
  }

  .mp-fetching p {
    margin: 0;
    opacity: 0.7;
  }

  @keyframes mp-spin {
    to {
      transform: rotate(360deg);
    }
  }

  .mp-warning,
  .mp-empty {
    margin: 0;
    padding: 10px 12px;
    font-size: 11px;
    opacity: 0.7;
    color: var(--titlebar-fg, #d4d4d4);
  }
</style>
