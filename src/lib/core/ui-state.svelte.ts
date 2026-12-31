import type { AgentFavorite } from "./agent-favorites-client";
import type { SavedLayout } from "./layouts-client";
import type { LaunchTarget } from "$lib/agent-launch/launch-target";
import type { AgentSpec, Project } from "./agents-client";
import type { ChangelogEntry } from "$lib/app/release-notes";
import type { ToolId } from "$lib/ai-mode/pattern-table";
import { appConfigStore } from "./app-config.svelte";
import { worktreeStore } from "$lib/worktree/worktree-store.svelte";

/** What closing would end (consoles with a command running, agents at
 * work) and, apart, what keeps running in the background (see quit.ts). */
export interface QuitPrompt {
  consoles: number;
  agents: number;
  keptConsoles: number;
  keptAgents: number;
  /** Runs of the user's agents (the Agents panel's): cut short when they
   * run in the app, kept when they run in their own process. */
  runs: number;
  keptRuns: number;
  scope: "app" | "window";
}

class UiState {
  maximized = $state(false);
  commandPaletteOpen = $state(false);
  /** The "save layout" name prompt, opened from the title bar menu or the
   * palette. Like the palette, it owns the keyboard while it's up. */
  saveLayoutPromptOpen = $state(false);
  /** The conversation being added to the favorites, or the favorite being
   * renamed (see FavoriteDialog). */
  favoriteDialog = $state<AgentFavorite | null>(null);
  favoritesManagerOpen = $state(false);
  /** The layout waiting on its "this closes everything you have open"
   * confirmation, set from both places that can restore one. */
  restoreLayoutTarget = $state<SavedLayout | null>(null);
  /** The layout waiting on its "this can't be undone" delete confirmation,
   * set from the command palette (the layout manager has its own inline
   * two-click confirm instead). */
  deleteLayoutTarget = $state<SavedLayout | null>(null);
  /** The "saved layouts" window, where they're picked and deleted. */
  layoutManagerOpen = $state(false);
  /** The "About Termo" window, opened from the title bar menu. */
  aboutOpen = $state(false);
  /** "Check for updates" (see app/updater.svelte.ts). */
  updatesOpen = $state(false);
  /** The first-run setup (see onboarding/OnboardingWizard.svelte), which
   * "About" can open again. */
  onboardingOpen = $state(false);
  /** What the last update brought, shown once on the first launch after it:
   * the changelog entries since the version that ran before. */
  whatsNew = $state<ChangelogEntry[] | null>(null);
  /** The "where should this run" dialog, opened from a tile's new-tab menu:
   * what to open (an agent or a shell), which tile gets the tab, and the
   * folder that tile's console is in (null when it hasn't reported one). */
  agentLaunch = $state<{ target: LaunchTarget; tileId: string; here: string | null } | null>(null);
  /** A file tab with unsaved changes the user asked to close: waiting on
   * save / don't save / cancel. */
  closeFileTarget = $state<{ tileId: string; sessionId: string; name: string } | null>(null);
  /** The guided agent builder: the agent being edited (null for a blank
   * new one) and whether saving creates it. */
  agentWizard = $state<{ spec: AgentSpec | null; isNew: boolean; fromTerminal: boolean; github: boolean } | null>(null);
  /** The project dialog: a new project (null) or one's settings. */
  projectDialog = $state<{ project: Project | null; team: boolean } | null>(null);
  /** "New orchestration": the work to plan (see OrchestrationDialog). */
  orchestrationDialog = $state(false);
  /** "Another computer…": which tile gets the tab with the console picked
   * on another computer of the tailnet (see RemoteConnectDialog). */
  remoteConnect = $state<{ tileId: string } | null>(null);
  /** The extensions browser, sliding in from the right. Part of
   * `overlayOpen` below: it owns a search box, so every window-level
   * shortcut has to stand down while it's up. */
  marketplaceOpen = $state(false);
  diagnosticsOpen = $state(false);
  companionOpen = $state(false);
  /** The quick question popup: an overlay, since it owns a text box. */
  quickAskOpen = $state(false);
  /** The agents' CLIs a change of Node.js left behind, while the dialog that
   * offers to put them back is up (see MissingAgentsDialog). */
  missingAgents = $state<ToolId[] | null>(null);
  /** What quitting (`scope: "app"`) or closing this window would interrupt,
   * when it's worth asking about (see app/quit.ts). Null while no such
   * question is on screen. */
  quitPrompt = $state<QuitPrompt | null>(null);
  /** Where the console's right-click Edit menu is open, in window
   * coordinates. Deliberately not part of `overlayOpen`: it never takes the
   * keyboard from the console, so shortcuts keep working under it. */
  terminalContextMenu = $state<{ x: number; y: number } | null>(null);
  /** Bumped to ask the focused terminal to take keyboard focus back after an
   * overlay (the command palette) had it — Terminal.svelte only focuses on its
   * own when the active tab changes, which doesn't happen here. */
  terminalFocusNonce = $state(0);
  /** Bumped by the shortcut that opens the focused tile's "˅" menu (new
   * console, agents, recent), which that tile's TileChrome opens. */
  tabMenuNonce = $state(0);

  /** Whether an overlay currently owns the keyboard, so the window-level
   * handlers (tile picker, AI Mode panel) stay out of the way. */
  get overlayOpen(): boolean {
    return (
      this.commandPaletteOpen ||
      this.saveLayoutPromptOpen ||
      this.favoriteDialog !== null ||
      this.favoritesManagerOpen ||
      this.layoutManagerOpen ||
      this.aboutOpen ||
      this.updatesOpen ||
      this.onboardingOpen ||
      this.whatsNew !== null ||
      this.agentLaunch !== null ||
      this.closeFileTarget !== null ||
      worktreeStore.finish !== null ||
      this.agentWizard !== null ||
      this.projectDialog !== null ||
      this.orchestrationDialog ||
      this.remoteConnect !== null ||
      this.marketplaceOpen ||
      this.quickAskOpen ||
      this.missingAgents !== null ||
      this.restoreLayoutTarget !== null ||
      this.deleteLayoutTarget !== null ||
      this.quitPrompt !== null
    );
  }

  setMaximized(value: boolean): void {
    this.maximized = value;
  }

  openRemoteConnect(tileId: string): void {
    this.remoteConnect = { tileId };
  }

  closeRemoteConnect(): void {
    this.remoteConnect = null;
  }

  openCommandPalette(): void {
    this.commandPaletteOpen = true;
  }

  closeCommandPalette(): void {
    this.commandPaletteOpen = false;
  }

  openSaveLayoutPrompt(): void {
    this.saveLayoutPromptOpen = true;
  }

  closeSaveLayoutPrompt(): void {
    this.saveLayoutPromptOpen = false;
  }

  openFavoriteDialog(favorite: AgentFavorite): void {
    this.favoriteDialog = favorite;
  }

  closeFavoriteDialog(): void {
    this.favoriteDialog = null;
  }

  openFavoritesManager(): void {
    this.favoritesManagerOpen = true;
  }

  closeFavoritesManager(): void {
    this.favoritesManagerOpen = false;
  }

  /** Restoring never happens straight away: it closes every console that's
   * open, so it goes through a confirmation first. */
  requestRestoreLayout(layout: SavedLayout): void {
    this.restoreLayoutTarget = layout;
  }

  cancelRestoreLayout(): void {
    this.restoreLayoutTarget = null;
  }

  /** Deleting can't be undone, so the palette goes through a confirmation
   * too, same as restoring. */
  requestDeleteLayout(layout: SavedLayout): void {
    this.deleteLayoutTarget = layout;
  }

  cancelDeleteLayout(): void {
    this.deleteLayoutTarget = null;
  }

  askBeforeQuit(counts: QuitPrompt): void {
    this.quitPrompt = counts;
  }

  cancelQuit(): void {
    this.quitPrompt = null;
  }

  openLayoutManager(): void {
    this.layoutManagerOpen = true;
  }

  closeLayoutManager(): void {
    this.layoutManagerOpen = false;
  }

  openAbout(): void {
    this.aboutOpen = true;
  }

  closeAbout(): void {
    this.aboutOpen = false;
  }

  /** Opens "Check for updates" in place of whatever dialog asked for it. */
  openUpdates(): void {
    this.aboutOpen = false;
    this.updatesOpen = true;
  }

  closeUpdates(): void {
    this.updatesOpen = false;
  }

  /** Opens the setup in place of whatever dialog asked for it. */
  openOnboarding(): void {
    this.aboutOpen = false;
    this.onboardingOpen = true;
  }

  closeOnboarding(): void {
    this.onboardingOpen = false;
  }

  showWhatsNew(entries: ChangelogEntry[]): void {
    this.whatsNew = entries;
  }

  closeWhatsNew(): void {
    this.whatsNew = null;
  }

  openAgentLaunch(target: LaunchTarget, tileId: string, here: string | null): void {
    // Shells open whatever the switch; Claude Code and Codex are Modo IA's.
    if (target.kind === "agent" && !appConfigStore.aiModeEnabled) return;
    this.agentLaunch = { target, tileId, here };
  }

  requestCloseFile(target: { tileId: string; sessionId: string; name: string }): void {
    this.closeFileTarget = target;
  }

  cancelCloseFile(): void {
    this.closeFileTarget = null;
  }

  // The agents, extensions and agent launchers are Modo IA's: with it off
  // they don't open, whatever asked (a menu, the palette, a shortcut).
  openAgentWizard(spec: AgentSpec | null, isNew: boolean, source?: "terminal" | "github"): void {
    if (!appConfigStore.aiModeEnabled) return;
    this.agentWizard = { spec, isNew, fromTerminal: source === "terminal", github: source === "github" };
  }

  closeAgentWizard(): void {
    this.agentWizard = null;
    this.refocusTerminals();
  }

  openProjectDialog(project: Project | null, team = false): void {
    if (!appConfigStore.aiModeEnabled) return;
    this.projectDialog = { project, team };
  }

  closeProjectDialog(): void {
    this.projectDialog = null;
    this.refocusTerminals();
  }

  openOrchestrationDialog(): void {
    if (!appConfigStore.aiModeEnabled) return;
    this.orchestrationDialog = true;
  }

  closeOrchestrationDialog(): void {
    this.orchestrationDialog = false;
    this.refocusTerminals();
  }

  /** The where-to-run dialog as a plain folder picker, over the form that
   * asked for it. */
  pickFolder(current: string | null, onPick: (path: string) => void): void {
    this.agentLaunch = { target: { kind: "folder", current, onPick }, tileId: "", here: null };
  }

  closeAgentLaunch(): void {
    this.agentLaunch = null;
  }

  openMarketplace(): void {
    if (!appConfigStore.aiModeEnabled) return;
    this.marketplaceOpen = true;
  }

  /** Modo IA turned off: whatever of it is open closes. */
  closeAiSurfaces(): void {
    this.agentWizard = null;
    this.projectDialog = null;
    this.orchestrationDialog = false;
    if (this.agentLaunch?.target.kind === "agent") this.agentLaunch = null;
    this.marketplaceOpen = false;
  }

  /** Docked beside the consoles rather than over them, so it isn't one of
   * the overlays above: the consoles keep the keyboard while it's open. */
  toggleDiagnostics(): void {
    if (this.diagnosticsOpen) this.closeDiagnostics();
    else {
      this.diagnosticsOpen = true;
      this.companionOpen = false;
    }
  }

  closeDiagnostics(): void {
    this.diagnosticsOpen = false;
    this.refocusTerminals();
  }

  /** Docked in the same place as the diagnostics panel, so one at a time. */
  toggleCompanion(): void {
    if (this.companionOpen) this.closeCompanion();
    else {
      this.companionOpen = true;
      this.diagnosticsOpen = false;
    }
  }

  openMissingAgents(tools: ToolId[]): void {
    this.missingAgents = tools;
  }

  closeMissingAgents(): void {
    this.missingAgents = null;
    this.refocusTerminals();
  }

  openQuickAsk(): void {
    this.quickAskOpen = true;
  }

  closeQuickAsk(): void {
    this.quickAskOpen = false;
    // Its text box took the keyboard from the console; hand it back.
    this.refocusTerminals();
  }

  openCompanion(): void {
    this.companionOpen = true;
    this.diagnosticsOpen = false;
  }

  closeCompanion(): void {
    this.companionOpen = false;
    this.refocusTerminals();
  }

  closeMarketplace(): void {
    this.marketplaceOpen = false;
    // The search box took focus away from the console; hand it back.
    this.refocusTerminals();
  }

  openTerminalContextMenu(x: number, y: number): void {
    this.terminalContextMenu = { x, y };
  }

  closeTerminalContextMenu(): void {
    this.terminalContextMenu = null;
  }

  refocusTerminals(): void {
    this.terminalFocusNonce++;
  }

  openTabMenu(): void {
    this.tabMenuNonce++;
  }
}

export const uiState = new UiState();
