/**
 * Data only — no control flow here. This is the one file to edit when
 * tuning detection for either tool, especially Codex (see confidence
 * below): add/adjust regexes, don't touch classifier.ts.
 */

export type ToolId = "claude" | "codex" | "antigravity" | "copilot" | "grok" | "opencode" | "gemini";

/** Every agent CLI Termo knows, in the order they're listed everywhere. */
export const TOOL_IDS: readonly ToolId[] = ["claude", "codex", "antigravity", "copilot", "grok", "opencode", "gemini"];

/** The ones their maker replaced: Gemini CLI, by Antigravity CLI. They keep
 * working where they're installed and aren't offered anywhere else. */
const LEGACY_TOOLS: ReadonlySet<ToolId> = new Set<ToolId>(["gemini"]);

/** The agents to list, given which CLIs are here (null: not checked yet). */
export function listedTools(installed: Record<ToolId, boolean> | null): ToolId[] {
  return TOOL_IDS.filter((tool) => !LEGACY_TOOLS.has(tool) || installed?.[tool] === true);
}

/** The command an agent runs as, where it isn't its id. */
export function toolCommand(tool: ToolId): string {
  return tool === "antigravity" ? "agy" : tool;
}

export interface ToolPatternSet {
  tool: ToolId;
  /** Documents how much to trust this tool's rules — not read at runtime. */
  confidence: "high" | "low";
  /** Confirms "this session is running `tool`" once matched. */
  identity: RegExp[];
  running: RegExp[];
  awaiting: RegExp[];
  error: RegExp[];
  /**
   * Case-insensitive substrings checked against the foreground process's
   * full resolved executable path (unix only) — not an exact basename
   * match. Claude Code's installer symlinks a stable `claude` name to a
   * version-pinned binary (e.g. `~/.local/share/claude/versions/2.1.269`),
   * so the resolved path's basename is a version string, not "claude"; the
   * substring "claude" still shows up earlier in that same path, which is
   * what this actually matches against.
   */
  processPathHints: string[];
}

export const TOOL_PATTERNS: ToolPatternSet[] = [
  {
    tool: "claude",
    confidence: "high",
    processPathHints: ["claude"],
    // Not anchored to line start: the banner's first few rows share their
    // line with the mascot art rendered to its left, so "Claude Code v#.#.#"
    // starts at whatever column the art block ends at, not column 0.
    identity: [/Claude Code v\d+\.\d+\.\d+/],
    // The word before "…" is a randomized whimsical verb ("Twisting…",
    // "Caramelizing…") — anchor on the surrounding duration+token structure
    // instead, which is stable regardless of vocabulary. Deliberately does
    // NOT match on "esc to interrupt" alone: that hint sits in the footer
    // whether or not a turn is actively running, so by itself it can't
    // distinguish running from idle.
    running: [/\([\d.]+[a-z]?\s+\d+[ms]?\s*·\s*[↓↑]/, /·\s*[↓↑]\s*[\d.]+k?\s*tokens?\)/],
    // A numbered choice list with a selection marker, e.g. "❯ 1." then "2.".
    awaiting: [/❯\s*1\./],
    error: [/API Error/],
  },
  // Before Codex: its identity is any "codex" on screen, and OpenCode's
  // footer can name a model like gpt-5-codex. The first match wins.
  {
    tool: "opencode",
    // From OpenCode's interface (1.19), not yet tuned against screen
    // captures of every state; its Termo plugin (see agent_hooks.rs) is the
    // precise source and this only fills in without it.
    confidence: "low",
    // npm's wrapper runs the platform binary, named opencode too.
    processPathHints: ["opencode"],
    // Its version in the footer, and its free models' provider.
    identity: [/\bopencode\s+v?\d+\.\d+\.\d+/i, /\bOpenCode Zen\b/],
    running: [/esc (to )?interrupt/i],
    // A tool call waiting for approval.
    awaiting: [/Permission required/i, /\bAllow once\b/i],
    error: [/\bError:/],
  },
  {
    tool: "codex",
    // Placeholder — not observed from a real Codex session. Tune this once
    // real screen captures of each state are available.
    confidence: "low",
    processPathHints: ["codex"],
    identity: [/codex/i],
    running: [/[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏]/],
    awaiting: [/\(y\/n\)/i, /\[y\/N\]/, /\bAllow\b/, /\bApprove\b/, /proceed\?/i],
    error: [/\bError\b/, /\bTraceback\b/, /\bfailed\b/i],
  },
  // Before Gemini CLI: its models are called gemini-… too.
  {
    tool: "antigravity",
    // From its documentation, not yet tuned against screen captures; its
    // hooks and status line (see pty/antigravity.rs) are the precise source
    // and this only fills in without them.
    confidence: "low",
    processPathHints: ["/agy", "antigravity"],
    identity: [/Antigravity CLI/i],
    running: [/esc to (cancel|interrupt)/i],
    awaiting: [/Do you want to (run|allow|proceed)/i, /\bAllow once\b/i],
    error: [/\bAPI error/i],
  },
  {
    tool: "gemini",
    // From Gemini CLI's documented interface, not yet checked against real
    // screen captures; its hooks (see agent_hooks.rs) are the precise source
    // and this only fills in without them.
    confidence: "low",
    // Gemini CLI runs under node, so the foreground process is rarely named
    // after it; kept for installs that wrap it in a `gemini` binary.
    processPathHints: ["gemini"],
    // The input box's placeholder, and the footer's model name.
    identity: [/Type your message or @path\/to\/file/, /\bgemini-\d/i],
    // Its spinner line ends in "(esc to cancel, 12s)" while a turn runs.
    running: [/\(esc to cancel/],
    // A tool call waiting for approval.
    awaiting: [/Allow execution/i, /Apply this change\?/i, /Waiting for user confirmation/i],
    error: [/\[API Error/],
  },
  {
    tool: "copilot",
    // From Copilot CLI's documented interface, not yet checked against real
    // screen captures; its hooks (see agent_hooks.rs) are the precise source
    // and this only fills in without them.
    confidence: "low",
    processPathHints: ["copilot"],
    // Its banner, and the footer that names the model it's using.
    identity: [/GitHub Copilot/i, /Copilot CLI/i],
    running: [/Esc to cancel/i],
    // A tool call waiting for approval.
    awaiting: [/Do you want to (run|allow|proceed)/i, /Allow this/i],
    error: [/\bError:/],
  },
  {
    tool: "grok",
    // From Grok's documented interface (xAI's "Grok Build"), not yet checked
    // against real screen captures; its hooks (see agent_hooks.rs) are the
    // precise source and this only fills in without them.
    confidence: "low",
    // npm installs it under node, but its own installer leaves a `grok`
    // binary in ~/.grok/bin.
    processPathHints: ["grok"],
    // Its banner, and the footer that names the model it's using.
    identity: [/Grok Build/i, /\bgrok-\d/i],
    running: [/esc to (interrupt|cancel)/i],
    // A tool call waiting for approval.
    awaiting: [/Allow this (command|tool|edit)/i, /Do you want to (run|allow|proceed)/i],
    error: [/\bAPI error/i],
  },
];
