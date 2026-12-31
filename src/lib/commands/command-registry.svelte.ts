import { focusNextPending } from "../ai-mode/next-pending";
import { agentSessionsStore } from "../ai-mode/agent-sessions-store.svelte";
import { canRestore, restoreSession, sessionLabel } from "../ai-mode/restore-session";
import { appConfigStore } from "../core/app-config.svelte";
import { resolveDefaultShell } from "../core/default-shell";
import { openNewWindow, openPreferencesWindow } from "../core/window-client";
import { uiState } from "../core/ui-state.svelte";
import { t } from "../i18n/i18n.svelte";
import { layoutsStore } from "../layout/layouts-store.svelte";
import { collectSessions, collectTiles } from "../layout/split-tree";
import { workspaceStore } from "../layout/workspace-store.svelte";
import { aiStatusStore } from "../ai-mode/ai-status-store.svelte";
import { tabTitleStore } from "../terminal/tab-title-store.svelte";
import { themeStore } from "../theme/theme-store.svelte";
import { requestAgentLaunch } from "../agent-launch/request-launch";
import { TOOL_DISPLAY_NAMES } from "../ai-mode/tool-names";
import { listedTools, type ToolId } from "../ai-mode/pattern-table";
import type { ShortcutAction } from "../core/shortcuts";
import { newTabOptions } from "../layout/new-tab-options.svelte";
import { agentsStore, type AgentsSection } from "../agents/agents-store.svelte";
import { explorerStore } from "../explorer/explorer-store.svelte";
import { gitStore } from "../git/git-store.svelte";
import { harnessStore } from "../harness/harness-store.svelte";
import { tabGroupsStore } from "../tab-groups/tab-groups-store.svelte";
import { kanbanStore } from "../kanban/kanban-store.svelte";
import { gitReviewStore } from "../git/git-review-store.svelte";
import { fileName } from "../layout/split-tree";
import { favoriteDraftForTab, favoriteLabel, favoritesStore } from "../ai-mode/favorites-store.svelte";
import { requestCloseTab } from "../layout/close-tab";
import {
  agentCommands,
  aiListCommands,
  appCommands,
  consoleCommands,
  gitExtraCommands,
  harnessCommands,
  newTabCommands,
  orchestrationCommands,
  preferenceCommands,
  tabGroupCommands,
  teamCommands,
} from "./feature-commands";
import type { Command } from "./commands";

const NEW_AGENT_SHORTCUTS: Record<ToolId, ShortcutAction> = {
  claude: "newClaude",
  codex: "newCodex",
  gemini: "newGemini",
  copilot: "newCopilot",
  grok: "newGrok",
  opencode: "newOpencode",
  antigravity: "newAntigravity",
};

/** themeStore's setters never persist on their own — the Preferences sections
 * that own those fields do it. Commands run from the main window, so they have
 * to save themselves or the change is lost on restart. */
function persist(): void {
  void appConfigStore.persist();
}

function focusedTile() {
  const root = workspaceStore.root;
  if (!root || !workspaceStore.focusedTileId) return null;
  return collectTiles(root).find((tile) => tile.id === workspaceStore.focusedTileId) ?? null;
}

/** Every command available right now, already translated and in display
 * order. Called from a `$derived`, so it re-runs when the workspace, the
 * config or the language change. */
export function buildCommands(): Command[] {
  const sectionOpen = (section: AgentsSection) => agentsStore.open && agentsStore.section === section;
  const commands: Command[] = [
    {
      id: "navigation.newWindow",
      group: "navigation",
      label: t("shortcuts.labels.newWindow"),
      shortcut: "newWindow",
      run: () => void openNewWindow(),
    },
    {
      id: "navigation.preferences",
      group: "navigation",
      label: t("commands.openPreferences"),
      run: () => void openPreferencesWindow(),
    },
    {
      id: "navigation.tilePicker",
      group: "navigation",
      label: t("commands.openTilePicker"),
      run: () => workspaceStore.openOverview(),
    },
    {
      id: "navigation.onboarding",
      group: "navigation",
      label: t("onboarding.command"),
      run: () => uiState.openOnboarding(),
    },
    {
      id: "diagnostics.open",
      group: "navigation",
      label: uiState.diagnosticsOpen ? t("commands.closeDiagnostics") : t("commands.openDiagnostics"),
      shortcut: "diagnostics",
      run: () => uiState.toggleDiagnostics(),
    },
    {
      id: "explorer.toggle",
      group: "navigation",
      label: explorerStore.open ? t("commands.hideExplorer") : t("commands.showExplorer"),
      shortcut: "toggleExplorer",
      run: () => explorerStore.toggle(),
    },
    {
      id: "harness.toggle",
      group: "navigation",
      label: harnessStore.open ? t("commands.hideHarness") : t("commands.showHarness"),
      shortcut: "toggleHarness",
      run: () => harnessStore.toggle(),
    },
    {
      id: "tabGroups.toggle",
      group: "navigation",
      label: tabGroupsStore.open ? t("commands.hideTabGroups") : t("commands.showTabGroups"),
      shortcut: "toggleTabGroups",
      run: () => tabGroupsStore.toggle(),
    },
  ];

  if (appConfigStore.gitEnabled) {
    commands.push({
      id: "git.toggle",
      group: "git",
      label: gitStore.open ? t("commands.hideGit") : t("commands.showGit"),
      shortcut: "toggleGit",
      run: () => gitStore.toggle(),
    });
    // The rest only makes sense in a repository, with nothing else running.
    const repo = gitStore.snapshot;
    if (repo && !gitStore.running) {
      const root = repo.root;
      commands.push(
        { id: "git.commit", group: "git", label: t("commands.gitCommit"), run: () => gitStore.focusCommit() },
        { id: "git.fetch", group: "git", label: t("commands.gitFetch"), run: () => void gitStore.run({ kind: "fetch" }) },
        { id: "git.pull", group: "git", label: t("commands.gitPull"), run: () => void gitStore.run({ kind: "pull" }) },
        { id: "git.push", group: "git", label: t("commands.gitPush"), run: () => void gitStore.run({ kind: "push" }) },
        { id: "git.sync", group: "git", label: t("commands.gitSync"), run: () => void gitStore.run({ kind: "sync" }) },
        {
          id: "git.graph",
          group: "git",
          label: t("commands.gitGraph"),
          run: () => workspaceStore.openGitGraph(root, t("git.graph.tab", { name: fileName(root) })),
        },
      );
      commands.push(...gitExtraCommands());
      if (gitReviewStore.available && !gitReviewStore.running) {
        commands.push(
          { id: "git.reviewChanges", group: "git", label: t("commands.gitReviewChanges"), run: () => gitReviewStore.ask({ kind: "changes" }) },
          { id: "git.reviewBranch", group: "git", label: t("commands.gitReviewBranch"), run: () => gitReviewStore.ask({ kind: "branch" }) },
        );
      }
    }
  }

  // Extensions and agents are Modo IA's: only listed with it on.
  if (appConfigStore.aiModeEnabled) {
    commands.push(
      {
        id: "extensions.browse",
        group: "extensions",
        label: t("commands.openMarketplace"),
        shortcut: "marketplace",
        run: () => uiState.openMarketplace(),
      },
      {
        id: "agents.toggle",
        group: "agents",
        label: sectionOpen("local") ? t("commands.hideAgents") : t("commands.showAgents"),
        shortcut: "toggleAgents",
        run: () => agentsStore.toggleSection("local"),
      },
      {
        id: "teams.toggle",
        group: "agents",
        label: agentsStore.teamsOpen ? t("commands.hideTeams") : t("commands.showTeams"),
        shortcut: "toggleTeams",
        run: () => agentsStore.toggleTeams(),
      },
      {
        id: "teams.new",
        group: "agents",
        label: t("agents.teams.create"),
        run: () => uiState.openProjectDialog(null, true),
      },
      {
        id: "agents.toggleOrchestration",
        group: "agents",
        label: sectionOpen("orchestration") ? t("commands.hideOrchestration") : t("commands.showOrchestration"),
        shortcut: "toggleOrchestration",
        run: () => agentsStore.toggleSection("orchestration"),
      },
      {
        id: "agents.new",
        group: "agents",
        label: t("commands.createAgent"),
        run: () => uiState.openAgentWizard(null, true),
      },
      {
        id: "kanban.toggle",
        group: "agents",
        label: kanbanStore.open ? t("commands.hideKanban") : t("commands.showKanban"),
        shortcut: "toggleKanban",
        run: () => kanbanStore.toggle(),
      },
      {
        id: "kanban.newBoard",
        group: "agents",
        label: t("commands.newKanbanBoard"),
        run: () => kanbanStore.newBoard(),
      },
    );
    // The new-task shortcut shows on the board it would go to.
    for (const board of kanbanStore.boards) {
      const name = board.name || t("kanban.unnamed");
      commands.push(
        {
          id: `kanban.newTask.${board.id}`,
          group: "agents",
          label: t("commands.newKanbanTask", { name }),
          shortcut: kanbanStore.isTarget(board.id) ? "newKanbanTask" : undefined,
          run: () => kanbanStore.editTask(board.id, null),
        },
        {
          id: `kanban.open.${board.id}`,
          group: "agents",
          label: t("commands.openKanbanBoard", { name }),
          run: () => kanbanStore.openBoard(board),
        },
      );
    }
    // The Companion and its quick question have switches of their own.
    if (appConfigStore.companionEnabled) {
      commands.push({
        id: "companion.open",
        group: "agents",
        label: uiState.companionOpen ? t("commands.closeCompanion") : t("commands.openCompanion"),
        shortcut: "companion",
        run: () => uiState.toggleCompanion(),
      });
      // Only from a console with an agent in it, like its tab on the edge.
      const focused = workspaceStore.focusedSessionId;
      if (appConfigStore.quickAskEnabled && focused && aiStatusStore.byId[focused]?.tool != null) {
        commands.push({
          id: "companion.quickAsk",
          group: "agents",
          label: t("commands.quickAsk"),
          shortcut: "quickAsk",
          run: () => uiState.openQuickAsk(),
        });
      }
    }
  }

  if (appConfigStore.aiModeEnabled) {
    commands.push(...teamCommands(), ...agentCommands(), ...orchestrationCommands(), ...harnessCommands());
  }

  const root = workspaceStore.root;
  for (const loc of root ? collectSessions(root) : []) {
    commands.push({
      id: `navigation.tab.${loc.session.id}`,
      group: "navigation",
      label: t("commands.goToTab", { title: tabTitleStore.titleFor(loc.session.id, loc.session.title) }),
      run: () => workspaceStore.focusSession(loc.session.id),
    });
  }

  commands.push({
    id: "tabs.menu",
    group: "tabs",
    label: t("commands.openTabMenu"),
    shortcut: "tabMenu",
    run: () => uiState.openTabMenu(),
  });
  commands.push({
    id: "tabs.new",
    group: "tabs",
    label: t("commands.newTab"),
    shortcut: "newTab",
    run: () => workspaceStore.newTabLikeFocused(),
  });

  // Left out when the CLI isn't installed: typing its command would only
  // print an error.
  for (const tool of appConfigStore.aiModeEnabled ? listedTools(newTabOptions.agentClis) : []) {
    if (newTabOptions.agentClis?.[tool] === false) continue;
    commands.push({
      id: `tabs.newAgent.${tool}`,
      group: "tabs",
      label: t("commands.newAgent", { tool: TOOL_DISPLAY_NAMES[tool] }),
      shortcut: NEW_AGENT_SHORTCUTS[tool],
      run: () => requestAgentLaunch(tool),
    });
  }

  const tile = focusedTile();
  if (tile) {
    if (tile.activeSessionId) {
      const sessionId = tile.activeSessionId;
      commands.push({
        id: "tabs.close",
        group: "tabs",
        label: t("commands.closeTab"),
        run: () => requestCloseTab(tile.id, sessionId),
      });
    }
    commands.push(
      {
        id: "tabs.splitVertical",
        group: "tabs",
        label: t("commands.splitVertical"),
        run: () => void resolveDefaultShell().then((shell) => workspaceStore.splitTile(tile.id, "row", shell)),
      },
      {
        id: "tabs.splitHorizontal",
        group: "tabs",
        label: t("commands.splitHorizontal"),
        run: () => void resolveDefaultShell().then((shell) => workspaceStore.splitTile(tile.id, "col", shell)),
      },
      {
        id: "tabs.toggleZoom",
        group: "tabs",
        label: t(workspaceStore.zoomedTileId === tile.id ? "commands.restoreTile" : "commands.zoomTile"),
        shortcut: "zoomTile",
        run: () => workspaceStore.toggleZoom(tile.id),
      },
      ...newTabCommands(tile),
    );
  }
  commands.push(...tabGroupCommands(tile?.activeSessionId ?? null), ...consoleCommands());

  commands.push(
    {
      id: "layouts.save",
      group: "layouts",
      label: t("commands.saveLayout"),
      run: () => uiState.openSaveLayoutPrompt(),
    },
    {
      id: "layouts.manage",
      group: "layouts",
      label: t("commands.manageLayouts"),
      run: () => uiState.openLayoutManager(),
    },
  );
  for (const layout of layoutsStore.layouts) {
    commands.push(
      {
        id: `layouts.restore.${layout.name}`,
        group: "layouts",
        label: t("commands.restoreLayout", { name: layout.name }),
        run: () => uiState.requestRestoreLayout(layout),
      },
      {
        id: `layouts.delete.${layout.name}`,
        group: "layouts",
        label: t("commands.deleteLayout", { name: layout.name }),
        run: () => uiState.requestDeleteLayout(layout),
      },
    );
  }

  for (const theme of themeStore.themes) {
    commands.push({
      id: `appearance.theme.${theme.name}`,
      group: "appearance",
      label: t("commands.setTheme", { theme: theme.name }),
      run: () => {
        themeStore.selectTheme(theme.name);
        persist();
      },
    });
  }

  const languages = [
    { value: "system", name: t("preferences.general.system") },
    { value: "es", name: "Español" },
    { value: "en", name: "English" },
  ] as const;
  for (const language of languages) {
    commands.push({
      id: `appearance.language.${language.value}`,
      group: "appearance",
      label: t("commands.setLanguage", { language: language.name }),
      run: () => appConfigStore.setLanguage(language.value),
    });
  }

  commands.push(
    {
      id: "appearance.blur",
      group: "appearance",
      label: t(appConfigStore.backgroundBlur ? "commands.blurOff" : "commands.blurOn"),
      run: () => appConfigStore.setBackgroundBlur(!appConfigStore.backgroundBlur),
    },
    {
      id: "appearance.highlighting",
      group: "appearance",
      label: t(themeStore.outputHighlightingEnabled ? "commands.highlightOff" : "commands.highlightOn"),
      run: () => {
        themeStore.setOutputHighlighting(!themeStore.outputHighlightingEnabled);
        persist();
      },
    },
    {
      id: "aiMode.toggle",
      group: "aiMode",
      label: t(appConfigStore.aiModeEnabled ? "commands.aiModeOff" : "commands.aiModeOn"),
      run: () => appConfigStore.setAiModeEnabled(!appConfigStore.aiModeEnabled),
    },
  );

  if (appConfigStore.aiModeEnabled) {
    commands.push(...aiListCommands(), {
      id: "aiMode.nextPending",
      group: "aiMode",
      label: t("commands.aiNextPending"),
      shortcut: "aiNextPending",
      run: () => focusNextPending(),
    });

    // The conversation in the focused console, as a favorite to add or edit.
    const current = tile?.activeSessionId ? favoriteDraftForTab(tile.activeSessionId) : null;
    if (current) {
      const saved = favoritesStore.byId.has(current.agentSessionId);
      commands.push({
        id: "aiMode.favorite",
        group: "aiMode",
        label: t(saved ? "commands.editFavorite" : "commands.addFavorite"),
        shortcut: "favoriteTab",
        run: () => uiState.openFavoriteDialog(current),
      });
    }
    commands.push({
      id: "aiMode.manageFavorites",
      group: "aiMode",
      label: t("commands.manageFavorites"),
      run: () => uiState.openFavoritesManager(),
    });
    for (const favorite of favoritesStore.favorites) {
      if (!canRestore(favorite)) continue;
      commands.push({
        id: `aiMode.favorite.${favorite.agentSessionId}`,
        group: "aiMode",
        label: t("commands.openFavorite", { name: favoriteLabel(favorite) }),
        run: () => void restoreSession(favorite),
      });
    }

    // Same rule as the "+" menu: recent sessions only surface while AI Mode
    // is on, since that's what records them.
    for (const session of agentSessionsStore.sessions) {
      if (!canRestore(session)) continue;
      commands.push({
        id: `aiMode.resume.${session.agentSessionId}`,
        group: "aiMode",
        label: t("commands.resumeSession", { label: sessionLabel(session) }),
        run: () => void restoreSession(session),
      });
    }
  }

  commands.push(...appCommands(), ...preferenceCommands());

  return commands;
}
