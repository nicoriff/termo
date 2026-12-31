export type PtyEvent =
  | { type: "data"; data: string }
  | { type: "exit"; code: number }
  | { type: "foreground_process"; path: string | null };

export interface ShellInfo {
  id: string;
  display_name: string;
  path: string;
  args: string[];
}

export interface WindowConfig {
  width: number;
  height: number;
}

export interface ShortcutsConfig {
  new_tab_mac: string | null;
  new_tab_other: string | null;
  tab_menu_mac: string | null;
  tab_menu_other: string | null;
  new_claude_mac: string | null;
  new_claude_other: string | null;
  new_codex_mac: string | null;
  new_codex_other: string | null;
  new_gemini_mac: string | null;
  new_gemini_other: string | null;
  new_copilot_mac: string | null;
  new_copilot_other: string | null;
  new_grok_mac: string | null;
  new_grok_other: string | null;
  new_opencode_mac: string | null;
  new_opencode_other: string | null;
  new_antigravity_mac: string | null;
  new_antigravity_other: string | null;
  favorite_tab_mac: string | null;
  favorite_tab_other: string | null;
  new_window_mac: string | null;
  new_window_other: string | null;
  toggle_explorer_mac: string | null;
  toggle_explorer_other: string | null;
  toggle_git_mac: string | null;
  toggle_git_other: string | null;
  toggle_harness_mac: string | null;
  toggle_harness_other: string | null;
  toggle_tab_groups_mac: string | null;
  toggle_tab_groups_other: string | null;
  toggle_kanban_mac: string | null;
  toggle_kanban_other: string | null;
  new_kanban_task_mac: string | null;
  new_kanban_task_other: string | null;
  toggle_agents_mac: string | null;
  toggle_agents_other: string | null;
  toggle_teams_mac: string | null;
  toggle_teams_other: string | null;
  toggle_orchestration_mac: string | null;
  toggle_orchestration_other: string | null;
  cycle_tab_mac: string | null;
  cycle_tab_other: string | null;
  zoom_tile_mac: string | null;
  zoom_tile_other: string | null;
  command_palette_mac: string | null;
  command_palette_other: string | null;
  marketplace_mac: string | null;
  marketplace_other: string | null;
  diagnostics_mac: string | null;
  diagnostics_other: string | null;
  companion_mac: string | null;
  companion_other: string | null;
  quick_ask_mac: string | null;
  quick_ask_other: string | null;
  copy_mac: string | null;
  copy_other: string | null;
  paste_mac: string | null;
  paste_other: string | null;
  select_all_mac: string | null;
  select_all_other: string | null;
  ai_running_mac: string | null;
  ai_running_other: string | null;
  ai_awaiting_mac: string | null;
  ai_awaiting_other: string | null;
  ai_error_mac: string | null;
  ai_error_other: string | null;
  ai_finished_mac: string | null;
  ai_finished_other: string | null;
  ai_next_pending_mac: string | null;
  ai_next_pending_other: string | null;
}

/** The tool that draws new sessions' prompt; only one at a time. */
export type PromptEngine = "none" | "oh_my_posh" | "starship";

/** What becomes of the tabs of a tab group collapsed for a while. */
export type TabSaverMode = "off" | "sleep" | "discard";

export interface AppConfig {
  language: "system" | "es" | "en";
  /** User-selected theme, restored when OS synchronization is disabled. */
  theme: string;
  sync_with_os: boolean;
  light_theme: string | null;
  dark_theme: string | null;
  default_shell_id: string | null;
  font_size_override: number | null;
  font_family_override: string | null;
  installed_font_path: string | null;
  background_opacity: number;
  background_blur: boolean;
  output_highlighting: boolean;
  psreadline_menu_complete: boolean;
  console_utf8: boolean;
  bash_prompt_colors: boolean;
  /** Absent in configs from before Starship. */
  prompt_engine?: PromptEngine | null;
  oh_my_posh_enabled: boolean;
  oh_my_posh_theme: string;
  starship_preset?: string;
  starship_use_own_config?: boolean;
  zsh_menu_complete: boolean;
  persistent_sessions: boolean;
  ai_mode_enabled: boolean;
  ai_notify_awaiting: boolean;
  ai_notify_error: boolean;
  ai_notify_finished: boolean;
  ai_sound_claude_enabled: boolean;
  ai_sound_codex_enabled: boolean;
  ai_sound_gemini_enabled: boolean;
  ai_sound_copilot_enabled: boolean;
  ai_sound_grok_enabled: boolean;
  ai_sound_opencode_enabled?: boolean;
  ai_sound_antigravity_enabled?: boolean;
  ai_sound_claude_awaiting: string;
  ai_sound_claude_finished: string;
  ai_sound_codex_awaiting: string;
  ai_sound_codex_finished: string;
  ai_sound_gemini_awaiting: string;
  ai_sound_gemini_finished: string;
  ai_sound_copilot_awaiting: string;
  ai_sound_copilot_finished: string;
  ai_sound_grok_awaiting: string;
  ai_sound_grok_finished: string;
  ai_sound_opencode_awaiting?: string;
  ai_sound_opencode_finished?: string;
  ai_sound_antigravity_awaiting?: string;
  ai_sound_antigravity_finished?: string;
  ai_sound_volume: number;
  ai_dock_badge: boolean;
  agents_in_activity_bar: boolean;
  companion_enabled?: boolean;
  companion_nudges?: boolean;
  quick_ask_enabled?: boolean;
  quick_ask_engine?: string;
  quick_ask_with_exchange?: boolean;
  companion_muted?: string[];
  agents_from_any_console?: boolean;
  codex_bypass_sandbox?: boolean;
  orchestrations_from_consoles?: boolean;
  kanban_from_consoles?: boolean;
  agent_ask_level?: "never" | "essential" | "unsure";
  marketplace_source?: string;
  keep_awake_button: boolean;
  remote_button?: boolean;
  /** The browser links open with; absent or null for the system's. */
  link_browser?: string | null;
  /** The agents run in their own process, with Termo closed too. */
  background_agents?: boolean;
  /** That process starts at sign-in. */
  background_agents_at_login?: boolean;
  /** Where the user installed an agent's CLI when not npm's own folder, by
   * agent. Absent in configs from before Termo could install them. */
  agent_install_dirs?: Record<string, string>;
  agent_clis_known?: Record<string, string>;
  /** The Ollama Termo uses for local models; empty is this computer's. The
   * five below are absent in configs from before local models. */
  ollama_host?: string;
  /** The folder Ollama was installed into from Termo. */
  ollama_dir?: string;
  /** The folder chosen for Ollama's models (empty: Ollama's default). */
  ollama_models_dir?: string;
  /** "ollama/<model>": what "OpenCode · local" opens with. */
  local_default_model?: string;
  /** Agent runs on local models at once. */
  local_max_concurrent?: number;
  tabs_fill_width: boolean;
  /** Whether tabs take colors (see theme/theme-paint.ts tabPalette). Absent
   * in configs from before it: "theme". */
  tab_colors?: "theme" | "always" | "never";
  /** What becomes of a collapsed tab group's tabs (see tab-saver.svelte.ts).
   * Absent in configs from before it. */
  tab_saver?: TabSaverMode;
  tab_saver_minutes?: number;
  /** Everything git (see src-tauri/src/git). Absent in configs from before it. */
  git_enabled?: boolean;
  git_in_activity_bar?: boolean;
  git_status_bar?: boolean;
  git_status_branch?: boolean;
  git_status_sync?: boolean;
  git_status_changes?: boolean;
  git_status_pr?: boolean;
  /** The status bar as arranged in Preferences; absent or null for the
   * default (see statusbar/layout.ts). */
  status_bar_layout?: StatusBarLayoutConfig | null;
  git_pr_enabled?: boolean;
  git_auto_fetch_minutes?: number;
  git_review_enabled?: boolean;
  git_review_agent_id?: string;
  git_review_fix_agent_id?: string;
  git_review_scope?: string;
  git_review_min_severity?: string;
  git_review_before_push?: string;
  git_review_on_pr_create?: boolean;
  git_review_instructions?: string;
  git_review_timeout_min?: number;
  git_editor_blame?: string;
  git_editor_blame_message?: boolean;
  editor_toolbar_pinned?: boolean;
  /** The user's own Claude Code statusLine command, saved when Termo chained
   * onto it. Never edited here — carried through so saving doesn't drop it. */
  status_line_wrapped: string | null;
  /** The version that last ran (see WhatsNewDialog). */
  last_seen_version: string | null;
  /** Saved layout to open on launch, or null for a single console. */
  default_layout: string | null;
  window: WindowConfig;
  shortcuts: ShortcutsConfig;
}

/** As stored: the frontend checks the ids and options on reading. */
export interface StatusBarLayoutConfig {
  left: { id: string; options?: Record<string, string> }[];
  right: { id: string; options?: Record<string, string> }[];
}
