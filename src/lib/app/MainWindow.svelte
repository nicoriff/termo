<script lang="ts">
  import { onMount } from "svelte";
  import Lazy from "$lib/core/Lazy.svelte";
  import * as surfaces from "./lazy-surfaces";
  import ResizeBorders from "$lib/titlebar/ResizeBorders.svelte";
  import TitleBar from "$lib/titlebar/TitleBar.svelte";
  import SplitView from "$lib/layout/SplitView.svelte";
  import TileOverviewMap from "$lib/layout/TileOverviewMap.svelte";
  import CommandPalette from "$lib/commands/CommandPalette.svelte";
  import { favoriteDraftForFocusedTab } from "$lib/ai-mode/favorites-store.svelte";
  import { showWhatsNewOnce } from "./whats-new";
  import { markStartup, showWhenLaidOut } from "./startup";
  import { missingAgents } from "$lib/agent-install/missing-agents-store.svelte";
  import { explorerStore } from "$lib/explorer/explorer-store.svelte";
  import { gitStore } from "$lib/git/git-store.svelte";
  import { gitReviewStore } from "$lib/git/git-review-store.svelte";
  import { harnessStore } from "$lib/harness/harness-store.svelte";
  import { tabGroupsStore } from "$lib/tab-groups/tab-groups-store.svelte";
  import { tabSaver } from "$lib/tab-groups/tab-saver.svelte";
  import ActivityBar from "./ActivityBar.svelte";
  import SidePanelColumn from "./SidePanelColumn.svelte";
  import { orchestrationStore } from "$lib/agents/orchestration-store.svelte";
  import { kanbanStore } from "$lib/kanban/kanban-store.svelte";
  import { sidePanelStore } from "./side-panel-store.svelte";
  import FolderAccessPrompt from "$lib/agents/FolderAccessPrompt.svelte";
  import { agentsStore } from "$lib/agents/agents-store.svelte";
  import { startAgentRunAttention } from "$lib/agents/agent-attention";
  import { newTabOptions } from "$lib/layout/new-tab-options.svelte";
  import { requestAgentLaunch } from "$lib/agent-launch/request-launch";
  import TerminalContextMenu from "$lib/terminal/TerminalContextMenu.svelte";
  import { companionNudges } from "$lib/companion/companion-nudges.svelte";
  import { quickAskStore } from "$lib/companion/quick-ask-store.svelte";
  import { layoutsStore } from "$lib/layout/layouts-store.svelte";
  import { sessionKeeper } from "$lib/layout/session-keeper.svelte";
  import { remoteWatch } from "$lib/remote/remote-watch.svelte";
  import { sessionsDaemon } from "$lib/core/sessions-daemon.svelte";
  import { startAgentSharing } from "$lib/remote/agent-share";
  import { startRemoteOpen } from "$lib/remote/remote-open.svelte";
  import AiModePanel from "$lib/ai-mode/AiModePanel.svelte";
  import StatusBar from "$lib/statusbar/StatusBar.svelte";
  import { sessionFolder, workspaceStore } from "$lib/layout/workspace-store.svelte";
  import { collectSessions } from "$lib/layout/split-tree";
  import { worktreeStore } from "$lib/worktree/worktree-store.svelte";
  import { uiState } from "$lib/core/ui-state.svelte";
  import { appConfigStore } from "$lib/core/app-config.svelte";
  import {
    isFirstWindow,
    onWindowResized,
    openNewWindow,
    reportPending,
    setBackgroundBlur,
  } from "$lib/core/window-client";
  import { aiStatusStore } from "$lib/ai-mode/ai-status-store.svelte";
  import { startAgentAttention } from "$lib/ai-mode/attention";
  import { openStartedFrom, startNotificationClicks } from "./notification-clicks";
  import { resolveDefaultShell } from "$lib/core/default-shell";
  import { windowsBuild } from "$lib/core/pty-client";
  import { eventMatchesKeybinding } from "$lib/core/shortcuts";
  import { shareRemoteLook } from "$lib/core/remote-client";
  import { themeStore } from "$lib/theme/theme-store.svelte";

  /** The quick question is there only with every switch it hangs from on. */
  const quickAskAvailable = $derived(appConfigStore.aiModeEnabled && appConfigStore.companionEnabled && appConfigStore.quickAskEnabled);

  /** Asked from a console with an agent in it, and from nowhere else. */
  function focusedOnAgent(): boolean {
    const focused = workspaceStore.focusedSessionId;
    return focused !== null && aiStatusStore.byId[focused]?.tool != null;
  }

  onMount(() => {
    let resizeDebounce: ReturnType<typeof setTimeout>;
    let unlisten: (() => void) | null = null;
    let stopSessionKeeper: (() => void) | null = null;
    let stopTabGroups: (() => void) | null = null;
    let stopTabSaver: (() => void) | null = null;
    let stopRemoteWatch: (() => void) | null = null;
    const stopSessionsDaemon = sessionsDaemon.start();
    const stopAgentSharing = startAgentSharing();
    // Consoles asked for from the tailnet open as tabs of the first window.
    const stopRemoteOpen = isFirstWindow() ? startRemoteOpen() : () => {};
    const stopAgentAttention = startAgentAttention();
    const stopAgentRunAttention = startAgentRunAttention();
    const stopNotificationClicks = startNotificationClicks();
    const stopCompanionNudges = companionNudges.start();
    const stopQuickAsk = quickAskStore.start();
    const stopGit = gitStore.start();
    const stopHarness = harnessStore.start();
    const stopGitReviews = gitReviewStore.start();
    // So the first click on a tile's "+" finds its menu already filled.
    newTabOptions.refresh();
    void agentsStore.init();
    void orchestrationStore.init();
    void kanbanStore.init();
    // Every console waits on it as it mounts: asked now, it's in by then.
    void windowsBuild();

    (async () => {
      markStartup("mount");
      try {
        await appConfigStore.init();
        markStartup("config");

        await layoutsStore.load();
        // Before anything restores tabs into groups, or it would think them gone.
        await tabGroupsStore.load();
        markStartup("layouts");
        // Launching straight into the chosen layout, rather than opening a
        // console and replacing it a moment later. A name that no longer exists
        // just falls through to the normal single console. Only the window Termo
        // opens with: one opened later starts with a single console.
        const preset =
          isFirstWindow() && appConfigStore.defaultLayout
            ? layoutsStore.layouts.find((layout) => layout.name === appConfigStore.defaultLayout)
            : undefined;
        // Before either: consoles this window had open that are still running
        // (see session-keeper) come back where they were.
        const restored = await sessionKeeper.restore();
        markStartup("restore");
        if (!restored && preset) {
          layoutsStore.apply(preset);
        } else if (!restored) {
          const shell = await resolveDefaultShell();
          workspaceStore.initRoot(shell.path, shell.args, shell.title);
        }
        markStartup("workspace");
      } finally {
        // The window shows now, whole: built hidden, it had none of this
        // yet. Also when something above failed: as far as it got, rather
        // than waiting out the backend's grace period.
        void showWhenLaidOut();
      }

      stopSessionKeeper = sessionKeeper.start();
      stopTabGroups = tabGroupsStore.start();
      stopTabSaver = tabSaver.start();
      // Someone asking to connect from the tailnet is told about once: by
      // the first window.
      stopRemoteWatch = remoteWatch.start(isFirstWindow());
      // Started from a notification of the agents' own process: what it
      // was about, now that there's a workspace to show it in.
      if (isFirstWindow()) void openStartedFrom();

      unlisten = await onWindowResized(() => {
        clearTimeout(resizeDebounce);
        resizeDebounce = setTimeout(() => void appConfigStore.recordWindowSize(), 400);
      });

      // After the consoles are up, so the dialog lands on a ready window. Once,
      // in the window Termo opens with. No version remembered means Termo
      // never ran here: the setup opens instead, and remembers the version
      // when it closes, so quitting halfway brings it back next time.
      if (isFirstWindow()) {
        if (appConfigStore.lastSeenVersion === null) uiState.openOnboarding();
        else {
          void showWhatsNewOnce();
          // Not on the first run: the setup has its own word on what's installed.
          void missingAgents.check();
        }
      }
    })();

    return () => {
      appConfigStore.stopSystemAppearanceSync();
      clearTimeout(resizeDebounce);
      unlisten?.();
      stopSessionKeeper?.();
      stopTabGroups?.();
      stopTabSaver?.();
      stopRemoteWatch?.();
      stopSessionsDaemon();
      stopAgentSharing();
      stopRemoteOpen();
      stopAgentAttention();
      stopAgentRunAttention();
      stopNotificationClicks();
      stopCompanionNudges();
      stopQuickAsk();
      stopGit();
      stopHarness();
      stopGitReviews();
    };
  });

  // Re-runs when Preferences changes the setting (synced via config-updated).
  $effect(() => {
    if (!appConfigStore.loaded) return;
    void setBackgroundBlur(appConfigStore.backgroundBlur).catch(() => {});
  });

  // The web client (a phone's browser, over the tailnet) looks like this:
  // same theme, same console font. Told by the first window only.
  $effect(() => {
    if (!isFirstWindow()) return;
    const theme = themeStore.current;
    // Only its plain colors: the page doesn't paint gradients or tab colors.
    const { titlebarGradient, tabbarGradient, statusBar, tabColors, glow, ...plain } = theme.ui;
    void shareRemoteLook({
      appearance: theme.appearance,
      colors: { ...theme.colors },
      ui: plain,
      fontFamily: themeStore.effectiveFontFamily,
      lineHeight: theme.font.lineHeight,
    }).catch(() => {});
  });

  // The worktrees the tabs are in, so each shows its own (see TileChrome).
  $effect(() => {
    const root = workspaceStore.root;
    if (!root) return;
    worktreeStore.track(collectSessions(root).map((loc) => sessionFolder(loc.session)));
  });

  // Modo IA is the switch for every AI feature: turned off (here or from
  // Preferences), whatever of it is open closes.
  $effect(() => {
    if (!appConfigStore.loaded || appConfigStore.aiModeEnabled) return;
    agentsStore.setOpen(false);
    sidePanelStore.close("teams");
    kanbanStore.setOpen(false);
    uiState.closeAiSurfaces();
  });

  // App icon badge: Modo IA sessions waiting on the user.
  $effect(() => {
    const pending =
      appConfigStore.aiModeEnabled && appConfigStore.aiDockBadge
        ? aiStatusStore.counts.awaiting + aiStatusStore.counts.error
        : 0;
    void reportPending(pending).catch(() => {});
  });

  // The zoom shortcut's ↓ (Alt+↓, Cmd+↓ on macOS, or whatever it's remapped
  // to) restores a zoomed tile; with nothing zoomed it opens the tile
  // overview instead. The overview stays open on its own: arrows/mouse move
  // the selection, Enter or a click focuses that tile, and Escape, the zoom
  // shortcut's ↑ or a click outside cancels. Registered at window level in the capture phase so it
  // runs ahead of xterm's own keydown handling
  // (TerminalInstance.attachCustomKeyEventHandler), which handles the zoom
  // shortcut itself whenever this doesn't take it.
  function handleOverviewKeyDown(event: KeyboardEvent) {
    // Overlays (the palette, the layout dialogs) own the keyboard while
    // they're open, and the palette can't be opened on top of the tile picker.
    if (uiState.overlayOpen) return;
    if (!workspaceStore.overviewOpen && eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("commandPalette"))) {
      event.preventDefault();
      event.stopPropagation();
      uiState.openCommandPalette();
      return;
    }
    if (!workspaceStore.overviewOpen && eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("newWindow"))) {
      event.preventDefault();
      event.stopPropagation();
      void openNewWindow();
      return;
    }
    if (
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("marketplace"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      uiState.openMarketplace();
      return;
    }
    if (
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("diagnostics"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      uiState.toggleDiagnostics();
      return;
    }
    if (
      appConfigStore.aiModeEnabled &&
      appConfigStore.companionEnabled &&
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("companion"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      uiState.toggleCompanion();
      return;
    }
    if (
      quickAskAvailable &&
      focusedOnAgent() &&
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("quickAsk"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      uiState.openQuickAsk();
      return;
    }
    if (!workspaceStore.overviewOpen && eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("toggleExplorer"))) {
      event.preventDefault();
      event.stopPropagation();
      explorerStore.toggle();
      // Closed from the keyboard, which the panel had: back to the console.
      if (!explorerStore.open) uiState.refocusTerminals();
      return;
    }
    if (
      appConfigStore.gitEnabled &&
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("toggleGit"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      gitStore.toggle();
      if (!gitStore.open) uiState.refocusTerminals();
      return;
    }
    if (!workspaceStore.overviewOpen && eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("tabMenu"))) {
      event.preventDefault();
      event.stopPropagation();
      uiState.openTabMenu();
      return;
    }
    if (!workspaceStore.overviewOpen && eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("toggleHarness"))) {
      event.preventDefault();
      event.stopPropagation();
      harnessStore.toggle();
      if (!harnessStore.open) uiState.refocusTerminals();
      return;
    }
    if (!workspaceStore.overviewOpen && eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("toggleTabGroups"))) {
      event.preventDefault();
      event.stopPropagation();
      tabGroupsStore.toggle();
      if (!tabGroupsStore.open) uiState.refocusTerminals();
      return;
    }
    if (
      appConfigStore.aiModeEnabled &&
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("toggleKanban"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      kanbanStore.toggle();
      if (!kanbanStore.open) uiState.refocusTerminals();
      return;
    }
    if (
      appConfigStore.aiModeEnabled &&
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("newKanbanTask"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      kanbanStore.newTaskAnywhere();
      return;
    }
    if (!workspaceStore.overviewOpen) {
      for (const [action, section] of [
        ["toggleAgents", "local"],
        ["toggleOrchestration", "orchestration"],
      ] as const) {
        if (!eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut(action))) continue;
        event.preventDefault();
        event.stopPropagation();
        agentsStore.toggleSection(section);
        return;
      }
    }
    if (
      appConfigStore.aiModeEnabled &&
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("toggleTeams"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      agentsStore.toggleTeams();
      if (!agentsStore.teamsOpen) uiState.refocusTerminals();
      return;
    }
    // These three work whatever the tab in focus shows: a console, a file, a
    // team, a board. The exclude guard keeps AltGr chords (reported as
    // Ctrl+Alt on Spanish/Latin keyboard layouts) from also opening a tab, no
    // matter what the user remaps "new tab" to.
    if (
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("newTab"), { exclude: ["alt"] })
    ) {
      event.preventDefault();
      event.stopPropagation();
      workspaceStore.newTabLikeFocused();
      return;
    }
    if (
      !workspaceStore.overviewOpen &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("cycleTab"), { ignore: ["shift"] })
    ) {
      event.preventDefault();
      event.stopPropagation();
      workspaceStore.cycleTab(event.shiftKey ? -1 : 1);
      return;
    }
    // The focused tab's conversation, as a favorite to add or edit (Modo IA).
    if (
      !workspaceStore.overviewOpen &&
      appConfigStore.aiModeEnabled &&
      eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("favoriteTab"))
    ) {
      event.preventDefault();
      event.stopPropagation();
      const draft = favoriteDraftForFocusedTab();
      if (draft) uiState.openFavoriteDialog(draft);
      return;
    }
    if (!workspaceStore.overviewOpen) {
      for (const [action, tool] of [
        ["newClaude", "claude"],
        ["newCodex", "codex"],
        ["newGemini", "gemini"],
        ["newCopilot", "copilot"],
        ["newGrok", "grok"],
        ["newOpencode", "opencode"],
        ["newAntigravity", "antigravity"],
      ] as const) {
        if (!eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut(action))) continue;
        event.preventDefault();
        event.stopPropagation();
        // Not installed: typing its command would only print an error.
        if (newTabOptions.agentClis?.[tool] !== false) requestAgentLaunch(tool);
        return;
      }
    }

    if (!workspaceStore.overviewOpen) {
      if (!eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("zoomTile"))) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "ArrowUp") workspaceStore.zoomFocused();
      else if (workspaceStore.zoomedTileId !== null) workspaceStore.unzoom();
      else workspaceStore.openOverview();
      return;
    }

    event.preventDefault();
    event.stopPropagation();
    if (event.key === "ArrowUp" && eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("zoomTile"))) {
      workspaceStore.cancelOverview();
      return;
    }
    switch (event.key) {
      case "Escape":
        workspaceStore.cancelOverview();
        break;
      case "Enter":
        workspaceStore.confirmOverview();
        break;
      case "ArrowLeft":
        workspaceStore.moveOverviewSelection("left");
        break;
      case "ArrowRight":
        workspaceStore.moveOverviewSelection("right");
        break;
      case "ArrowUp":
        workspaceStore.moveOverviewSelection("up");
        break;
      case "ArrowDown":
        workspaceStore.moveOverviewSelection("down");
        break;
    }
  }

</script>

<svelte:window onkeydowncapture={handleOverviewKeyDown} onblur={() => workspaceStore.cancelOverview()} />

<div class="window-chrome" class:maximized={uiState.maximized}>
  <ResizeBorders />
  <TitleBar />
  {#if appConfigStore.aiModeEnabled}
    <AiModePanel />
  {/if}
  <main class="content">
    <ActivityBar />
    <SidePanelColumn />
    {#if workspaceStore.root}
      <SplitView node={workspaceStore.root} />
    {/if}
    {#if uiState.diagnosticsOpen}
      <Lazy load={surfaces.loadDiagnosticsPanel} />
    {/if}
    {#if uiState.companionOpen && appConfigStore.aiModeEnabled && appConfigStore.companionEnabled}
      <Lazy load={surfaces.loadCompanionPanel} />
    {/if}
    {#if uiState.quickAskOpen && quickAskAvailable}
      <Lazy load={surfaces.loadQuickAsk} />
    {/if}
    {#if workspaceStore.overviewOpen}
      <TileOverviewMap />
    {/if}
    {#if tabGroupsStore.editing}
      <Lazy load={surfaces.loadTabGroupEditor} />
    {/if}
    {#if uiState.commandPaletteOpen}
      <CommandPalette />
    {/if}
    {#if uiState.saveLayoutPromptOpen}
      <Lazy load={surfaces.loadSaveLayoutDialog} />
    {/if}
    {#if uiState.favoritesManagerOpen}
      <Lazy load={surfaces.loadFavoritesManagerDialog} />
    {/if}
    <!-- After the manager: renaming from it opens this on top. -->
    {#if uiState.favoriteDialog}
      <Lazy load={surfaces.loadFavoriteDialog} />
    {/if}
    {#if uiState.layoutManagerOpen}
      <Lazy load={surfaces.loadLayoutManagerDialog} />
    {/if}
    {#if uiState.aboutOpen}
      <Lazy load={surfaces.loadAboutDialog} />
    {/if}
    {#if uiState.updatesOpen}
      <Lazy load={surfaces.loadUpdateDialog} />
    {/if}
    {#if uiState.whatsNew}
      <Lazy load={surfaces.loadWhatsNewDialog} />
    {/if}
    {#if uiState.onboardingOpen}
      <Lazy load={surfaces.loadOnboardingWizard} />
    {/if}
    {#if uiState.agentLaunch && uiState.agentLaunch.target.kind !== "folder"}
      <Lazy load={surfaces.loadAgentLaunchDialog} />
    {/if}
    {#if uiState.closeFileTarget}
      <Lazy load={surfaces.loadCloseFileDialog} />
    {/if}
    {#if worktreeStore.finish}
      <Lazy load={surfaces.loadWorktreeFinishDialog} />
    {/if}
    {#if uiState.agentWizard}
      <Lazy load={surfaces.loadAgentWizard} />
    {/if}
    {#if uiState.projectDialog}
      <Lazy load={surfaces.loadProjectDialog} />
    {/if}
    {#if uiState.orchestrationDialog}
      <Lazy load={surfaces.loadOrchestrationDialog} />
    {/if}
    {#if kanbanStore.dialog}
      <Lazy load={surfaces.loadKanbanDialogs} />
    {/if}
    <!-- Picking a folder for one of the forms above: on top of it. -->
    {#if uiState.agentLaunch?.target.kind === "folder"}
      <Lazy load={surfaces.loadAgentLaunchDialog} />
    {/if}
    {#if uiState.restoreLayoutTarget}
      <Lazy load={surfaces.loadRestoreLayoutDialog} />
    {/if}
    {#if uiState.remoteConnect}
      <Lazy load={surfaces.loadRemoteConnectDialog} />
    {/if}
    {#if uiState.deleteLayoutTarget}
      <Lazy load={surfaces.loadDeleteLayoutDialog} />
    {/if}
    <!-- After what's new, which says what this version brought. -->
    {#if uiState.missingAgents && !uiState.whatsNew && !uiState.onboardingOpen}
      <Lazy load={surfaces.loadMissingAgentsDialog} />
    {/if}
    {#if uiState.quitPrompt}
      <Lazy load={surfaces.loadQuitDialog} />
    {/if}
    {#if uiState.marketplaceOpen}
      <Lazy load={surfaces.loadMarketplacePanel} />
    {/if}
    {#if uiState.terminalContextMenu}
      <TerminalContextMenu />
    {/if}
  </main>
  <StatusBar />
  {#if appConfigStore.aiModeEnabled && agentsStore.questions.some(q => q.folder)}
    <FolderAccessPrompt />
  {/if}
</div>

<style>
  .window-chrome {
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
    /* No background here: every region (title bar, panels, tab strips,
       consoles, status bar) paints its own translucent background exactly
       once. Stacking a second translucent layer under them made each region
       more opaque than the "Opacidad del fondo" setting says. */
    border-radius: 10px;
    overflow: hidden;
  }

  .window-chrome.maximized {
    border-radius: 0;
  }

  .content {
    flex: 1;
    min-height: 0;
    position: relative;
    display: flex;
  }
</style>
