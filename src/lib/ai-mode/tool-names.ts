import type { ToolId } from "./pattern-table";

/** Product names, shown as-is in both languages (see CLAUDE.md's i18n rule:
 * brands are the exception). Shared by the notifications and the status bar. */
export const TOOL_DISPLAY_NAMES: Record<ToolId, string> = {
  claude: "Claude Code",
  codex: "Codex",
  antigravity: "Antigravity CLI",
  gemini: "Gemini CLI",
  copilot: "Copilot CLI",
  grok: "Grok",
  opencode: "OpenCode",
};

/** Which agents report their plan's usage: Claude Code and Antigravity CLI
 * through their status line, Codex through its rollout. Gemini CLI and Copilot CLI have no such
 * source, so the status bar doesn't wait for a reading that would never come. */
export const REPORTS_PLAN_USAGE: Record<ToolId, boolean> = {
  claude: true,
  codex: true,
  antigravity: true,
  gemini: false,
  copilot: false,
  grok: false,
  opencode: false,
};
