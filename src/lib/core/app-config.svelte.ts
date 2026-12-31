import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getConfig, saveConfig } from "./config-client";
import { getWindowSize } from "./window-client";
import { themeStore } from "../theme/theme-store.svelte";
import { observeSystemAppearance } from "../theme/system-appearance";
import { i18n, type LanguagePreference } from "../i18n/i18n.svelte";
import { injectFontFace } from "../theme/google-fonts";
import type { TabColorsMode } from "../theme/theme-paint";
import { isMac } from "./platform";
import { resolveKeybinding, SHORTCUT_ACTIONS, type ShortcutAction } from "./shortcuts";
import type { AppConfig, PromptEngine, ShortcutsConfig, TabSaverMode } from "./types";
import { DEFAULT_SOUNDS, isSoundChoice, type SoundChoice, type SoundEvent } from "$lib/ai-mode/sounds";
import type { AskLevel } from "./agents-client";
import type { ToolId } from "$lib/ai-mode/pattern-table";
import { defaultLayout, normalizeLayout, type StatusBarLayout } from "$lib/statusbar/layout";

const EMPTY_SHORTCUTS: ShortcutsConfig = {
  new_tab_mac: null,
  new_tab_other: null,
  tab_menu_mac: null,
  tab_menu_other: null,
  new_claude_mac: null,
  new_claude_other: null,
  new_codex_mac: null,
  new_codex_other: null,
  new_gemini_mac: null,
  new_gemini_other: null,
  new_copilot_mac: null,
  new_copilot_other: null,
  new_grok_mac: null,
  new_grok_other: null,
  new_opencode_mac: null,
  new_opencode_other: null,
  new_antigravity_mac: null,
  new_antigravity_other: null,
  favorite_tab_mac: null,
  favorite_tab_other: null,
  new_window_mac: null,
  new_window_other: null,
  toggle_explorer_mac: null,
  toggle_explorer_other: null,
  toggle_git_mac: null,
  toggle_git_other: null,
  toggle_harness_mac: null,
  toggle_harness_other: null,
  toggle_tab_groups_mac: null,
  toggle_tab_groups_other: null,
  toggle_kanban_mac: null,
  toggle_kanban_other: null,
  new_kanban_task_mac: null,
  new_kanban_task_other: null,
  toggle_agents_mac: null,
  toggle_agents_other: null,
  toggle_teams_mac: null,
  toggle_teams_other: null,
  toggle_orchestration_mac: null,
  toggle_orchestration_other: null,
  cycle_tab_mac: null,
  cycle_tab_other: null,
  zoom_tile_mac: null,
  zoom_tile_other: null,
  command_palette_mac: null,
  command_palette_other: null,
  marketplace_mac: null,
  marketplace_other: null,
  diagnostics_mac: null,
  diagnostics_other: null,
  companion_mac: null,
  companion_other: null,
  quick_ask_mac: null,
  quick_ask_other: null,
  copy_mac: null,
  copy_other: null,
  paste_mac: null,
  paste_other: null,
  select_all_mac: null,
  select_all_other: null,
  ai_running_mac: null,
  ai_running_other: null,
  ai_awaiting_mac: null,
  ai_awaiting_other: null,
  ai_error_mac: null,
  ai_error_other: null,
  ai_finished_mac: null,
  ai_finished_other: null,
  ai_next_pending_mac: null,
  ai_next_pending_other: null,
};

const SHORTCUT_FIELDS: Record<ShortcutAction, { mac: keyof ShortcutsConfig; other: keyof ShortcutsConfig }> = {
  newTab: { mac: "new_tab_mac", other: "new_tab_other" },
  tabMenu: { mac: "tab_menu_mac", other: "tab_menu_other" },
  newClaude: { mac: "new_claude_mac", other: "new_claude_other" },
  newCodex: { mac: "new_codex_mac", other: "new_codex_other" },
  newGemini: { mac: "new_gemini_mac", other: "new_gemini_other" },
  newCopilot: { mac: "new_copilot_mac", other: "new_copilot_other" },
  newGrok: { mac: "new_grok_mac", other: "new_grok_other" },
  newOpencode: { mac: "new_opencode_mac", other: "new_opencode_other" },
  newAntigravity: { mac: "new_antigravity_mac", other: "new_antigravity_other" },
  favoriteTab: { mac: "favorite_tab_mac", other: "favorite_tab_other" },
  newWindow: { mac: "new_window_mac", other: "new_window_other" },
  toggleExplorer: { mac: "toggle_explorer_mac", other: "toggle_explorer_other" },
  toggleGit: { mac: "toggle_git_mac", other: "toggle_git_other" },
  toggleHarness: { mac: "toggle_harness_mac", other: "toggle_harness_other" },
  toggleTabGroups: { mac: "toggle_tab_groups_mac", other: "toggle_tab_groups_other" },
  toggleKanban: { mac: "toggle_kanban_mac", other: "toggle_kanban_other" },
  newKanbanTask: { mac: "new_kanban_task_mac", other: "new_kanban_task_other" },
  toggleAgents: { mac: "toggle_agents_mac", other: "toggle_agents_other" },
  toggleTeams: { mac: "toggle_teams_mac", other: "toggle_teams_other" },
  toggleOrchestration: { mac: "toggle_orchestration_mac", other: "toggle_orchestration_other" },
  cycleTab: { mac: "cycle_tab_mac", other: "cycle_tab_other" },
  zoomTile: { mac: "zoom_tile_mac", other: "zoom_tile_other" },
  commandPalette: { mac: "command_palette_mac", other: "command_palette_other" },
  marketplace: { mac: "marketplace_mac", other: "marketplace_other" },
  diagnostics: { mac: "diagnostics_mac", other: "diagnostics_other" },
  companion: { mac: "companion_mac", other: "companion_other" },
  quickAsk: { mac: "quick_ask_mac", other: "quick_ask_other" },
  copy: { mac: "copy_mac", other: "copy_other" },
  paste: { mac: "paste_mac", other: "paste_other" },
  selectAll: { mac: "select_all_mac", other: "select_all_other" },
  aiRunning: { mac: "ai_running_mac", other: "ai_running_other" },
  aiAwaiting: { mac: "ai_awaiting_mac", other: "ai_awaiting_other" },
  aiError: { mac: "ai_error_mac", other: "ai_error_other" },
  aiFinished: { mac: "ai_finished_mac", other: "ai_finished_other" },
  aiNextPending: { mac: "ai_next_pending_mac", other: "ai_next_pending_other" },
};

/** What the repository's item on the status bar can show. */
export type GitStatusPart = "branch" | "sync" | "changes" | "pr";

/** What a code review looks at unless told otherwise. */
export type GitReviewDefaultScope = "changes" | "branch";
export type GitReviewSeverity = "serious" | "warning" | "suggestion";
/** Reviewing the branch before a push from Termo. */
export type GitReviewBeforePush = "off" | "ask";
/** Who wrote each line, in the file editor: the cursor's line, every line in
 * a column, or nothing. */
export type GitEditorBlame = "line" | "gutter" | "off";

export interface GitReviewSettings {
  enabled: boolean;
  agentId: string;
  fixAgentId: string;
  scope: GitReviewDefaultScope;
  minSeverity: GitReviewSeverity;
  beforePush: GitReviewBeforePush;
  onPrCreate: boolean;
  instructions: string;
  timeoutMin: number;
}

class AppConfigStore {
  language = $state<LanguagePreference>("system");
  defaultShellId = $state<string | null>(null);
  psreadlineMenuComplete = $state(false);
  /** Windows: new PowerShell and CMD sessions start in UTF-8. */
  consoleUtf8 = $state(true);
  bashPromptColors = $state(false);
  /** The one tool that draws new sessions' prompt (each replaces the other). */
  promptEngine = $state<PromptEngine>("none");
  ohMyPoshTheme = $state("jandedobbeleer");
  starshipPreset = $state("nerd-font-symbols");
  /** Starship follows the user's own starship.toml instead of the preset. */
  starshipUseOwnConfig = $state(false);
  zshMenuComplete = $state(false);
  /** New consoles run in the sessions daemon and outlive the app (see mux/). */
  persistentSessions = $state(false);
  backgroundBlur = $state(false);
  aiModeEnabled = $state(true);
  aiNotifyAwaiting = $state(true);
  aiNotifyError = $state(true);
  aiNotifyFinished = $state(true);
  /** Whether each agent's sounds play at all. */
  aiSoundsEnabled = $state<Record<ToolId, boolean>>({
    claude: true,
    codex: true,
    gemini: true,
    copilot: true,
    grok: true,
    opencode: true,
    antigravity: true,
  });
  /** Per agent, so each can be told apart by ear. */
  aiSounds = $state<Record<ToolId, Record<SoundEvent, SoundChoice>>>(structuredClone(DEFAULT_SOUNDS));
  aiSoundVolume = $state(70);
  aiDockBadge = $state(true);
  /** The Agents button in the window's vertical bar. */
  agentsInActivityBar = $state(true);
  /** The Companion at all: its panel, its notices and the quick question. */
  companionEnabled = $state(true);
  /** The Companion's notices on the status bar. */
  companionNudges = $state(true);
  /** The quick question popup: off unless turned on. */
  quickAskEnabled = $state(false);
  /** Whose CLI answers a quick question; empty is the first one installed. */
  quickAskEngine = $state("");
  /** Whether a quick question starts with "send the last exchange" ticked. */
  quickAskWithExchange = $state(false);
  /** The kinds of notice not to show (see companion.ts's NudgeKind). */
  companionMuted = $state<string[]>([]);
  /** The user's agents also in consoles opened outside Termo. */
  agentsFromAnyConsole = $state(false);
  /** Codex started by Termo skips its approvals and sandbox
   * (`--dangerously-bypass-approvals-and-sandbox`), in consoles opened after
   * it's turned on. */
  codexBypassSandbox = $state(false);
  /** Consoles may plan and run orchestrations (see agents/console_orchestration.rs). */
  orchestrationsFromConsoles = $state(false);
  /** Consoles may add tasks to kanban boards (see agents/console_kanban.rs). */
  kanbanFromConsoles = $state(false);
  /** When an orchestration's agents ask the user, for the ones planned from now. */
  agentAskLevel = $state<AskLevel>("essential");
  /** The agents keep running with Termo closed (see agents/host/). Changed
   * by the backend (setBackgroundAgents), which moves them. */
  backgroundAgents = $state(false);
  backgroundAgentsAtLogin = $state(false);
  /** Where the marketplace searches MCP servers first. */
  marketplaceSource = $state<"official" | "smithery">("official");
  /** The keep-awake button in the title bar. */
  keepAwakeButton = $state(true);
  /** The remote access button in the title bar. */
  remoteButton = $state(true);
  /** The browser links open with (see core/links.ts); null for the system's. */
  linkBrowser = $state<string | null>(null);
  tabsFillWidth = $state(false);
  /** Whether tabs are colored: with the theme's colors when it has some
   * ("theme"), always, or never. */
  tabColors = $state<TabColorsMode>("theme");
  /** What becomes of a collapsed tab group's tabs (see tab-saver.svelte.ts). */
  tabSaver = $state<TabSaverMode>("off");
  tabSaverMinutes = $state(10);
  /** Everything git: the panel, the status bar's item, the diff and graph tabs. */
  gitEnabled = $state(true);
  /** The Git button in the window's vertical bar. */
  gitInActivityBar = $state(true);
  /** The repository's item on the status bar, and each thing it shows, from
   * before the bar could be arranged: what the default bar reads (see
   * effectiveStatusBar). Nothing sets them any more. */
  gitStatusBar = $state(true);
  gitStatusParts = $state<Record<GitStatusPart, boolean>>({ branch: true, sync: true, changes: true, pr: true });
  /** The status bar as arranged in Preferences; null for the default one. */
  statusBarLayout = $state<StatusBarLayout | null>(null);
  /** What the bar shows: the user's arrangement, or the default with what
   * the Git section used to say about the repository's item. */
  readonly effectiveStatusBar = $derived<StatusBarLayout>(
    this.statusBarLayout ?? defaultLayout({ visible: this.gitStatusBar, parts: this.gitStatusParts }),
  );
  /** Asking gh / glab for the branch's pull request. */
  gitPrEnabled = $state(true);
  /** Minutes between fetches made on their own; 0 for never. */
  gitAutoFetchMinutes = $state(0);
  /** Code reviews by an agent CLI, in the Git panel. */
  gitReviewEnabled = $state(true);
  /** The agent of the user's that reviews; empty for the built-in one. */
  gitReviewAgentId = $state("");
  /** The agent a finding is handed to to fix; empty for none. */
  gitReviewFixAgentId = $state("");
  gitReviewScope = $state<GitReviewDefaultScope>("changes");
  gitReviewMinSeverity = $state<GitReviewSeverity>("suggestion");
  gitReviewBeforePush = $state<GitReviewBeforePush>("off");
  gitReviewOnPrCreate = $state(false);
  gitReviewInstructions = $state("");
  gitReviewTimeoutMin = $state(10);
  gitEditorBlame = $state<GitEditorBlame>("line");
  /** The commit's message next to its author and date. */
  gitEditorBlameMessage = $state(true);
  /** The file editor's toolbar stays open when the mouse leaves it. */
  editorToolbarPinned = $state(false);
  /** Where an agent's CLI was installed when not npm's own folder, by agent. */
  agentInstallDirs = $state<Record<string, string>>({});
  ollamaHost = $state("");
  ollamaDir = $state("");
  ollamaModelsDir = $state("");
  localDefaultModel = $state("");
  localMaxConcurrent = $state(1);
  /** Which Node.js each agent's CLI was last found under (see
   * agent-install/missing-agents.ts). */
  agentClisKnown = $state<Record<string, string>>({});
  /** Saved layout to open on launch, or null for a single console. */
  defaultLayout = $state<string | null>(null);
  /** Set by the backend when it chains onto the user's Claude Code status
   * line; kept here only so persisting doesn't drop it. */
  private statusLineWrapped: string | null = null;
  /** The version that last ran, to show what an update brought (see
   * WhatsNewDialog). Null until the first launch that knows about it. */
  lastSeenVersion: string | null = null;
  shortcuts = $state<ShortcutsConfig>(EMPTY_SHORTCUTS);
  loaded = $state(false);

  private windowWidth = 1000;
  private windowHeight = 640;
  private installedFontPath: string | null = null;

  private systemAppearance: ReturnType<typeof observeSystemAppearance> | null = null;

  /** Loads preferences and starts this window's appearance observer. The mounting
   * component calls stopSystemAppearanceSync() when it unmounts. A console
   * window already has the size it was left at: the backend gives it that
   * before showing it (see startup.rs). */
  async init(): Promise<void> {
    this.systemAppearance = observeSystemAppearance((appearance) => themeStore.setSystemAppearance(appearance));
    const [config] = await Promise.all([getConfig(), this.systemAppearance.ready]);
    this.applyFields(config);

    this.loaded = true;

    // Cross-window sync: each Tauri window is a separate webview with its
    // own JS module graph, so appConfigStore/themeStore here are NOT shared
    // with the other window's copies — the backend re-broadcasts the full
    // config after every save so both can stay in sync live. applyFields()
    // never persists, so this can never turn into a save -> emit -> apply ->
    // save loop.
    const ownLabel = getCurrentWindow().label;
    void listen<{ source: string; config: AppConfig }>("config-updated", (event) => {
      if (event.payload.source !== ownLabel) this.applyFields(event.payload.config);
    });
  }

  stopSystemAppearanceSync(): void {
    this.systemAppearance?.stop();
    this.systemAppearance = null;
  }

  /** Applies a config snapshot to local state + the theme store, without
   * persisting — used both by init() and by the config-updated listener, so
   * that reacting to another window's change never triggers a save of our
   * own. Setters below are the only paths that persist. */
  private applyFields(config: AppConfig): void {
    this.language = config.language === "es" || config.language === "en" ? config.language : "system";
    i18n.setPreference(this.language);
    this.defaultShellId = config.default_shell_id;
    this.psreadlineMenuComplete = config.psreadline_menu_complete;
    this.consoleUtf8 = config.console_utf8 ?? true;
    this.bashPromptColors = config.bash_prompt_colors;
    // Configs from before Starship only have the Oh My Posh switch.
    this.promptEngine = config.prompt_engine ?? (config.oh_my_posh_enabled ? "oh_my_posh" : "none");
    this.ohMyPoshTheme = config.oh_my_posh_theme;
    this.starshipPreset = config.starship_preset ?? "nerd-font-symbols";
    this.starshipUseOwnConfig = config.starship_use_own_config ?? false;
    this.zshMenuComplete = config.zsh_menu_complete;
    this.persistentSessions = config.persistent_sessions ?? false;
    this.backgroundBlur = config.background_blur;
    this.aiModeEnabled = config.ai_mode_enabled;
    this.aiNotifyAwaiting = config.ai_notify_awaiting;
    this.aiNotifyError = config.ai_notify_error;
    this.aiNotifyFinished = config.ai_notify_finished;
    // A name no longer in the bank (or a hand-edited typo) falls back to the
    // default rather than to silence.
    this.aiSoundsEnabled = {
      claude: config.ai_sound_claude_enabled,
      codex: config.ai_sound_codex_enabled,
      // Absent in configs from before Gemini CLI was supported.
      gemini: config.ai_sound_gemini_enabled ?? true,
      copilot: config.ai_sound_copilot_enabled ?? true,
      grok: config.ai_sound_grok_enabled ?? true,
      opencode: config.ai_sound_opencode_enabled ?? true,
      antigravity: config.ai_sound_antigravity_enabled ?? true,
    };
    const sound = (value: string, fallback: SoundChoice) => (isSoundChoice(value) ? value : fallback);
    this.aiSounds = {
      claude: {
        awaiting: sound(config.ai_sound_claude_awaiting, DEFAULT_SOUNDS.claude.awaiting),
        finished: sound(config.ai_sound_claude_finished, DEFAULT_SOUNDS.claude.finished),
      },
      codex: {
        awaiting: sound(config.ai_sound_codex_awaiting, DEFAULT_SOUNDS.codex.awaiting),
        finished: sound(config.ai_sound_codex_finished, DEFAULT_SOUNDS.codex.finished),
      },
      gemini: {
        awaiting: sound(config.ai_sound_gemini_awaiting ?? "", DEFAULT_SOUNDS.gemini.awaiting),
        finished: sound(config.ai_sound_gemini_finished ?? "", DEFAULT_SOUNDS.gemini.finished),
      },
      copilot: {
        awaiting: sound(config.ai_sound_copilot_awaiting ?? "", DEFAULT_SOUNDS.copilot.awaiting),
        finished: sound(config.ai_sound_copilot_finished ?? "", DEFAULT_SOUNDS.copilot.finished),
      },
      grok: {
        awaiting: sound(config.ai_sound_grok_awaiting ?? "", DEFAULT_SOUNDS.grok.awaiting),
        finished: sound(config.ai_sound_grok_finished ?? "", DEFAULT_SOUNDS.grok.finished),
      },
      antigravity: {
        awaiting: sound(config.ai_sound_antigravity_awaiting ?? "", DEFAULT_SOUNDS.antigravity.awaiting),
        finished: sound(config.ai_sound_antigravity_finished ?? "", DEFAULT_SOUNDS.antigravity.finished),
      },
      opencode: {
        awaiting: sound(config.ai_sound_opencode_awaiting ?? "", DEFAULT_SOUNDS.opencode.awaiting),
        finished: sound(config.ai_sound_opencode_finished ?? "", DEFAULT_SOUNDS.opencode.finished),
      },
    };
    this.aiSoundVolume = config.ai_sound_volume;
    this.aiDockBadge = config.ai_dock_badge;
    this.agentsInActivityBar = config.agents_in_activity_bar ?? true;
    this.companionEnabled = config.companion_enabled ?? true;
    this.companionNudges = config.companion_nudges ?? true;
    this.quickAskEnabled = config.quick_ask_enabled ?? false;
    this.quickAskEngine = config.quick_ask_engine ?? "";
    this.quickAskWithExchange = config.quick_ask_with_exchange ?? false;
    this.companionMuted = config.companion_muted ?? [];
    this.agentsFromAnyConsole = config.agents_from_any_console ?? false;
    this.codexBypassSandbox = config.codex_bypass_sandbox ?? false;
    this.orchestrationsFromConsoles = config.orchestrations_from_consoles ?? false;
    this.kanbanFromConsoles = config.kanban_from_consoles ?? false;
    this.agentAskLevel = config.agent_ask_level ?? "essential";
    this.backgroundAgents = config.background_agents ?? false;
    this.backgroundAgentsAtLogin = config.background_agents_at_login ?? false;
    this.marketplaceSource = config.marketplace_source === "smithery" ? "smithery" : "official";
    this.keepAwakeButton = config.keep_awake_button ?? true;
    this.remoteButton = config.remote_button ?? true;
    this.linkBrowser = config.link_browser ?? null;
    // Absent in configs from before it was an option: as tabs looked then.
    this.tabsFillWidth = config.tabs_fill_width ?? false;
    this.tabColors = config.tab_colors === "always" || config.tab_colors === "never" ? config.tab_colors : "theme";
    this.tabSaver = config.tab_saver === "sleep" || config.tab_saver === "discard" ? config.tab_saver : "off";
    this.tabSaverMinutes = config.tab_saver_minutes ?? 10;
    this.gitEnabled = config.git_enabled ?? true;
    this.gitInActivityBar = config.git_in_activity_bar ?? true;
    this.gitStatusBar = config.git_status_bar ?? true;
    this.gitStatusParts = {
      branch: config.git_status_branch ?? true,
      sync: config.git_status_sync ?? true,
      changes: config.git_status_changes ?? true,
      pr: config.git_status_pr ?? true,
    };
    this.statusBarLayout = normalizeLayout(config.status_bar_layout);
    this.gitPrEnabled = config.git_pr_enabled ?? true;
    this.gitAutoFetchMinutes = config.git_auto_fetch_minutes ?? 0;
    this.gitReviewEnabled = config.git_review_enabled ?? true;
    this.gitReviewAgentId = config.git_review_agent_id ?? "";
    this.gitReviewFixAgentId = config.git_review_fix_agent_id ?? "";
    this.gitReviewScope = config.git_review_scope === "branch" ? "branch" : "changes";
    this.gitReviewMinSeverity =
      config.git_review_min_severity === "serious" || config.git_review_min_severity === "warning"
        ? config.git_review_min_severity
        : "suggestion";
    this.gitReviewBeforePush = config.git_review_before_push === "ask" ? "ask" : "off";
    this.gitReviewOnPrCreate = config.git_review_on_pr_create ?? false;
    this.gitReviewInstructions = config.git_review_instructions ?? "";
    this.gitReviewTimeoutMin = config.git_review_timeout_min ?? 10;
    this.gitEditorBlame = config.git_editor_blame === "gutter" || config.git_editor_blame === "off" ? config.git_editor_blame : "line";
    this.gitEditorBlameMessage = config.git_editor_blame_message ?? true;
    this.editorToolbarPinned = config.editor_toolbar_pinned ?? false;
    this.agentInstallDirs = config.agent_install_dirs ?? {};
    this.ollamaHost = config.ollama_host ?? "";
    this.ollamaDir = config.ollama_dir ?? "";
    this.ollamaModelsDir = config.ollama_models_dir ?? "";
    this.localDefaultModel = config.local_default_model ?? "";
    this.localMaxConcurrent = config.local_max_concurrent ?? 1;
    this.agentClisKnown = config.agent_clis_known ?? {};
    this.defaultLayout = config.default_layout;
    this.statusLineWrapped = config.status_line_wrapped;
    this.lastSeenVersion = config.last_seen_version ?? null;
    this.shortcuts = config.shortcuts;
    this.installedFontPath = config.installed_font_path;
    // Kept current even in Preferences (which never resizes to it) so its
    // saves don't write back a stale main-window size.
    this.windowWidth = config.window.width;
    this.windowHeight = config.window.height;
    themeStore.applyPreferences({
      manualTheme: config.theme,
      syncWithOs: config.sync_with_os,
      lightTheme: config.light_theme,
      darkTheme: config.dark_theme,
    });
    themeStore.setFontSize(config.font_size_override);
    if (config.font_family_override && config.installed_font_path) {
      // A previously-downloaded Google Font — re-apply from the local file,
      // no network needed.
      injectFontFace(config.font_family_override, config.installed_font_path);
    }
    themeStore.setFontFamily(config.font_family_override);
    themeStore.setBackgroundOpacity(config.background_opacity);
    themeStore.setOutputHighlighting(config.output_highlighting);
  }

  setLanguage(language: LanguagePreference): void {
    this.language = language;
    i18n.setPreference(language);
    void this.persist();
  }

  setDefaultShell(id: string): void {
    this.defaultShellId = id;
    void this.persist();
  }

  setConsoleUtf8(enabled: boolean): void {
    this.consoleUtf8 = enabled;
    void this.persist();
  }

  setPsReadlineMenuComplete(enabled: boolean): void {
    this.psreadlineMenuComplete = enabled;
    void this.persist();
  }

  setBashPromptColors(enabled: boolean): void {
    this.bashPromptColors = enabled;
    void this.persist();
  }

  setPromptEngine(engine: PromptEngine): void {
    this.promptEngine = engine;
    void this.persist();
  }

  setOhMyPoshTheme(theme: string): void {
    this.ohMyPoshTheme = theme;
    void this.persist();
  }

  setStarshipPreset(preset: string): void {
    this.starshipPreset = preset;
    void this.persist();
  }

  setStarshipUseOwnConfig(enabled: boolean): void {
    this.starshipUseOwnConfig = enabled;
    void this.persist();
  }

  setZshMenuComplete(enabled: boolean): void {
    this.zshMenuComplete = enabled;
    void this.persist();
  }

  setPersistentSessions(enabled: boolean): void {
    this.persistentSessions = enabled;
    void this.persist();
  }

  setBackgroundBlur(enabled: boolean): void {
    this.backgroundBlur = enabled;
    void this.persist();
  }

  setAiModeEnabled(enabled: boolean): void {
    this.aiModeEnabled = enabled;
    void this.persist();
  }

  setAiNotifyAwaiting(enabled: boolean): void {
    this.aiNotifyAwaiting = enabled;
    void this.persist();
  }

  setAiSoundsEnabled(tool: ToolId, enabled: boolean): void {
    this.aiSoundsEnabled = { ...this.aiSoundsEnabled, [tool]: enabled };
    void this.persist();
  }

  setAiSound(tool: ToolId, event: SoundEvent, choice: SoundChoice): void {
    this.aiSounds = { ...this.aiSounds, [tool]: { ...this.aiSounds[tool], [event]: choice } };
    void this.persist();
  }

  setAiSoundVolume(volume: number): void {
    this.aiSoundVolume = Math.round(Math.min(100, Math.max(0, volume)));
    void this.persist();
  }

  setAiNotifyError(enabled: boolean): void {
    this.aiNotifyError = enabled;
    void this.persist();
  }

  setAiNotifyFinished(enabled: boolean): void {
    this.aiNotifyFinished = enabled;
    void this.persist();
  }

  setAiDockBadge(enabled: boolean): void {
    this.aiDockBadge = enabled;
    void this.persist();
  }

  setAgentsInActivityBar(visible: boolean): void {
    this.agentsInActivityBar = visible;
    void this.persist();
  }

  setCompanionEnabled(enabled: boolean): void {
    this.companionEnabled = enabled;
    void this.persist();
  }

  setQuickAskEnabled(enabled: boolean): void {
    this.quickAskEnabled = enabled;
    void this.persist();
  }

  setQuickAskEngine(engine: string): void {
    this.quickAskEngine = engine;
    void this.persist();
  }

  setQuickAskWithExchange(enabled: boolean): void {
    this.quickAskWithExchange = enabled;
    void this.persist();
  }

  setCompanionNudges(enabled: boolean): void {
    this.companionNudges = enabled;
    void this.persist();
  }

  /** Whether the Companion gives notice of `kind` at all. */
  setCompanionNotice(kind: string, enabled: boolean): void {
    const others = this.companionMuted.filter((muted) => muted !== kind);
    this.companionMuted = enabled ? others : [...others, kind];
    void this.persist();
  }

  setMarketplaceSource(source: "official" | "smithery"): void {
    this.marketplaceSource = source;
    void this.persist();
  }

  setAgentsFromAnyConsole(enabled: boolean): void {
    this.agentsFromAnyConsole = enabled;
    void this.persist();
  }

  setCodexBypassSandbox(enabled: boolean): void {
    this.codexBypassSandbox = enabled;
    void this.persist();
  }

  setOrchestrationsFromConsoles(enabled: boolean): void {
    this.orchestrationsFromConsoles = enabled;
    void this.persist();
  }

  setKanbanFromConsoles(enabled: boolean): void {
    this.kanbanFromConsoles = enabled;
    void this.persist();
  }

  setAgentAskLevel(level: AskLevel): void {
    this.agentAskLevel = level;
    void this.persist();
  }

  setAgentClisKnown(known: Record<string, string>): void {
    this.agentClisKnown = known;
    void this.persist();
  }

  setKeepAwakeButton(visible: boolean): void {
    this.keepAwakeButton = visible;
    void this.persist();
  }

  setRemoteButton(visible: boolean): void {
    this.remoteButton = visible;
    void this.persist();
  }

  /** Once the backend moved the agents (agents-client's setBackgroundAgents,
   * which saves the setting itself): the rest of the windows hear it. */
  backgroundAgentsMoved(enabled: boolean): void {
    this.backgroundAgents = enabled;
    void this.persist();
  }

  setBackgroundAgentsAtLogin(enabled: boolean): void {
    this.backgroundAgentsAtLogin = enabled;
    void this.persist();
  }

  setLinkBrowser(path: string | null): void {
    this.linkBrowser = path;
    void this.persist();
  }

  /** Null: npm's own folder, which needs no remembering. */
  setAgentInstallDir(tool: ToolId, dir: string | null): void {
    const { [tool]: _previous, ...others } = this.agentInstallDirs;
    this.agentInstallDirs = dir ? { ...others, [tool]: dir } : others;
    void this.persist();
  }

  /** Empty: this computer's Ollama. */
  setOllamaHost(host: string): void {
    this.ollamaHost = host.trim();
    void this.persist();
  }

  setOllamaDir(dir: string): void {
    this.ollamaDir = dir;
    void this.persist();
  }

  setOllamaModelsDir(dir: string): void {
    this.ollamaModelsDir = dir;
    void this.persist();
  }

  setLocalDefaultModel(model: string): void {
    this.localDefaultModel = model;
    void this.persist();
  }

  setLocalMaxConcurrent(count: number): void {
    this.localMaxConcurrent = Math.max(1, Math.min(8, Math.round(count)));
    void this.persist();
  }

  setGitEnabled(enabled: boolean): void {
    this.gitEnabled = enabled;
    void this.persist();
  }

  setGitInActivityBar(visible: boolean): void {
    this.gitInActivityBar = visible;
    void this.persist();
  }

  /** Null goes back to the default bar. */
  setStatusBarLayout(layout: StatusBarLayout | null): void {
    this.statusBarLayout = layout;
    void this.persist();
  }

  setGitPrEnabled(enabled: boolean): void {
    this.gitPrEnabled = enabled;
    void this.persist();
  }

  setGitAutoFetchMinutes(minutes: number): void {
    this.gitAutoFetchMinutes = Math.round(Math.min(1440, Math.max(0, minutes)));
    void this.persist();
  }

  /** One call for every setting of the reviews: they're plain values. */
  setGitReview(change: Partial<GitReviewSettings>): void {
    if (change.enabled !== undefined) this.gitReviewEnabled = change.enabled;
    if (change.agentId !== undefined) this.gitReviewAgentId = change.agentId;
    if (change.fixAgentId !== undefined) this.gitReviewFixAgentId = change.fixAgentId;
    if (change.scope !== undefined) this.gitReviewScope = change.scope;
    if (change.minSeverity !== undefined) this.gitReviewMinSeverity = change.minSeverity;
    if (change.beforePush !== undefined) this.gitReviewBeforePush = change.beforePush;
    if (change.onPrCreate !== undefined) this.gitReviewOnPrCreate = change.onPrCreate;
    if (change.instructions !== undefined) this.gitReviewInstructions = change.instructions.slice(0, 4000);
    if (change.timeoutMin !== undefined) this.gitReviewTimeoutMin = Math.round(Math.min(60, Math.max(1, change.timeoutMin)));
    void this.persist();
  }

  setGitEditorBlame(mode: GitEditorBlame): void {
    this.gitEditorBlame = mode;
    void this.persist();
  }

  setGitEditorBlameMessage(show: boolean): void {
    this.gitEditorBlameMessage = show;
    void this.persist();
  }

  setEditorToolbarPinned(pinned: boolean): void {
    this.editorToolbarPinned = pinned;
    void this.persist();
  }

  setTabsFillWidth(fill: boolean): void {
    this.tabsFillWidth = fill;
    void this.persist();
  }

  setTabColors(mode: TabColorsMode): void {
    this.tabColors = mode;
    void this.persist();
  }

  setTabSaver(mode: TabSaverMode, minutes = this.tabSaverMinutes): void {
    this.tabSaver = mode;
    this.tabSaverMinutes = Math.max(1, Math.round(minutes));
    void this.persist();
  }

  setLastSeenVersion(version: string): void {
    this.lastSeenVersion = version;
    void this.persist();
  }

  /** Null means launching into a single console, as before. */
  setDefaultLayout(name: string | null): void {
    this.defaultLayout = name;
    void this.persist();
  }

  /** Records that `family` was downloaded to `localPath` so it can be
   * restored offline on the next launch. Pass localPath = null when the
   * user switches to a plain system font instead of a Google Font. */
  setInstalledFont(localPath: string | null): void {
    this.installedFontPath = localPath;
    void this.persist();
  }

  getEffectiveShortcut(action: ShortcutAction): string {
    return resolveKeybinding(action, this.shortcutOverridesFor(action), isMac);
  }

  getShortcutOverride(action: ShortcutAction): string | null {
    const field = SHORTCUT_FIELDS[action][isMac ? "mac" : "other"];
    return this.shortcuts[field];
  }

  /** Every action's current override, keyed by action — what `findConflict`
   * needs to check a candidate binding against all the *other* shortcuts. */
  get allShortcutOverrides(): Partial<Record<ShortcutAction, string | null>> {
    return Object.fromEntries(SHORTCUT_ACTIONS.map((action) => [action, this.getShortcutOverride(action)]));
  }

  setShortcutOverride(action: ShortcutAction, binding: string | null): void {
    const field = SHORTCUT_FIELDS[action][isMac ? "mac" : "other"];
    this.shortcuts = { ...this.shortcuts, [field]: binding };
    void this.persist();
  }

  /** `resolveKeybinding` takes a full action->binding map; build the
   * single-entry slice it needs for whichever action is being resolved. */
  private shortcutOverridesFor(action: ShortcutAction): Partial<Record<ShortcutAction, string | null>> {
    return { [action]: this.getShortcutOverride(action) };
  }

  async recordWindowSize(): Promise<void> {
    if (!this.loaded) return;
    const size = await getWindowSize();
    this.windowWidth = size.width;
    this.windowHeight = size.height;
    void this.persist();
  }

  async persist(): Promise<void> {
    if (!this.loaded) return;
    await saveConfig({
      language: this.language,
      theme: themeStore.manualTheme,
      sync_with_os: themeStore.syncWithOs,
      light_theme: themeStore.lightTheme,
      dark_theme: themeStore.darkTheme,
      default_shell_id: this.defaultShellId,
      psreadline_menu_complete: this.psreadlineMenuComplete,
      console_utf8: this.consoleUtf8,
      bash_prompt_colors: this.bashPromptColors,
      prompt_engine: this.promptEngine,
      // Still written, for an older Termo reading this config.
      oh_my_posh_enabled: this.promptEngine === "oh_my_posh",
      oh_my_posh_theme: this.ohMyPoshTheme,
      starship_preset: this.starshipPreset,
      starship_use_own_config: this.starshipUseOwnConfig,
      zsh_menu_complete: this.zshMenuComplete,
      persistent_sessions: this.persistentSessions,
      background_blur: this.backgroundBlur,
      ai_mode_enabled: this.aiModeEnabled,
      ai_notify_awaiting: this.aiNotifyAwaiting,
      ai_notify_error: this.aiNotifyError,
      ai_notify_finished: this.aiNotifyFinished,
      ai_sound_claude_enabled: this.aiSoundsEnabled.claude,
      ai_sound_codex_enabled: this.aiSoundsEnabled.codex,
      ai_sound_gemini_enabled: this.aiSoundsEnabled.gemini,
      ai_sound_copilot_enabled: this.aiSoundsEnabled.copilot,
      ai_sound_grok_enabled: this.aiSoundsEnabled.grok,
      ai_sound_opencode_enabled: this.aiSoundsEnabled.opencode,
      ai_sound_antigravity_enabled: this.aiSoundsEnabled.antigravity,
      ai_sound_antigravity_awaiting: this.aiSounds.antigravity.awaiting,
      ai_sound_antigravity_finished: this.aiSounds.antigravity.finished,
      ai_sound_claude_awaiting: this.aiSounds.claude.awaiting,
      ai_sound_claude_finished: this.aiSounds.claude.finished,
      ai_sound_codex_awaiting: this.aiSounds.codex.awaiting,
      ai_sound_codex_finished: this.aiSounds.codex.finished,
      ai_sound_gemini_awaiting: this.aiSounds.gemini.awaiting,
      ai_sound_gemini_finished: this.aiSounds.gemini.finished,
      ai_sound_copilot_awaiting: this.aiSounds.copilot.awaiting,
      ai_sound_copilot_finished: this.aiSounds.copilot.finished,
      ai_sound_grok_awaiting: this.aiSounds.grok.awaiting,
      ai_sound_grok_finished: this.aiSounds.grok.finished,
      ai_sound_opencode_awaiting: this.aiSounds.opencode.awaiting,
      ai_sound_opencode_finished: this.aiSounds.opencode.finished,
      ai_sound_volume: this.aiSoundVolume,
      ai_dock_badge: this.aiDockBadge,
      agents_in_activity_bar: this.agentsInActivityBar,
      companion_enabled: this.companionEnabled,
      companion_nudges: this.companionNudges,
      quick_ask_enabled: this.quickAskEnabled,
      quick_ask_engine: this.quickAskEngine,
      quick_ask_with_exchange: this.quickAskWithExchange,
      companion_muted: this.companionMuted,
      agents_from_any_console: this.agentsFromAnyConsole,
      codex_bypass_sandbox: this.codexBypassSandbox,
      orchestrations_from_consoles: this.orchestrationsFromConsoles,
      kanban_from_consoles: this.kanbanFromConsoles,
      agent_ask_level: this.agentAskLevel,
      background_agents: this.backgroundAgents,
      background_agents_at_login: this.backgroundAgentsAtLogin,
      marketplace_source: this.marketplaceSource,
      keep_awake_button: this.keepAwakeButton,
      remote_button: this.remoteButton,
      link_browser: this.linkBrowser,
      tabs_fill_width: this.tabsFillWidth,
      tab_colors: this.tabColors,
      tab_saver: this.tabSaver,
      tab_saver_minutes: this.tabSaverMinutes,
      git_enabled: this.gitEnabled,
      git_in_activity_bar: this.gitInActivityBar,
      git_status_bar: this.gitStatusBar,
      git_status_branch: this.gitStatusParts.branch,
      git_status_sync: this.gitStatusParts.sync,
      git_status_changes: this.gitStatusParts.changes,
      git_status_pr: this.gitStatusParts.pr,
      status_bar_layout: this.statusBarLayout,
      git_pr_enabled: this.gitPrEnabled,
      git_auto_fetch_minutes: this.gitAutoFetchMinutes,
      git_review_enabled: this.gitReviewEnabled,
      git_review_agent_id: this.gitReviewAgentId,
      git_review_fix_agent_id: this.gitReviewFixAgentId,
      git_review_scope: this.gitReviewScope,
      git_review_min_severity: this.gitReviewMinSeverity,
      git_review_before_push: this.gitReviewBeforePush,
      git_review_on_pr_create: this.gitReviewOnPrCreate,
      git_review_instructions: this.gitReviewInstructions,
      git_review_timeout_min: this.gitReviewTimeoutMin,
      git_editor_blame: this.gitEditorBlame,
      git_editor_blame_message: this.gitEditorBlameMessage,
      editor_toolbar_pinned: this.editorToolbarPinned,
      agent_install_dirs: this.agentInstallDirs,
      ollama_host: this.ollamaHost,
      ollama_dir: this.ollamaDir,
      ollama_models_dir: this.ollamaModelsDir,
      local_default_model: this.localDefaultModel,
      local_max_concurrent: this.localMaxConcurrent,
      agent_clis_known: this.agentClisKnown,
      default_layout: this.defaultLayout,
      status_line_wrapped: this.statusLineWrapped,
      last_seen_version: this.lastSeenVersion,
      font_size_override: themeStore.fontSizeOverride,
      font_family_override: themeStore.fontFamilyOverride,
      installed_font_path: this.installedFontPath,
      background_opacity: themeStore.backgroundOpacity,
      output_highlighting: themeStore.outputHighlightingEnabled,
      window: { width: this.windowWidth, height: this.windowHeight },
      shortcuts: this.shortcuts,
    });
  }
}

export const appConfigStore = new AppConfigStore();
