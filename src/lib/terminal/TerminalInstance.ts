import { Terminal, type IDisposable } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { UnicodeGraphemesAddon } from "@xterm/addon-unicode-graphemes";
import { captureGemini } from "../companion/gemini-plan";
import { aiStatusStore } from "../ai-mode/ai-status-store.svelte";
import { agentStatusStore } from "../ai-mode/agent-status-store.svelte";
import { tabAgentSessions } from "../ai-mode/tab-sessions.svelte";
import { classify, type ClassifyState } from "../ai-mode/classifier";
import { appConfigStore } from "../core/app-config.svelte";
import { isMac, isWindows } from "../core/platform";
import { openLink } from "../core/links";
import {
  attachPty,
  claimPtySize,
  killPty,
  promptRedrawPty,
  releasePty,
  resizePty,
  restoreAgentEvents,
  spawnPty,
  windowsBuild,
  writePty,
} from "../core/pty-client";
import { remoteAddress } from "../core/remote-client";
import { eventMatchesKeybinding, isCopyChord, isPasteChord, isPlainCtrlC, isPlainCtrlV } from "../core/shortcuts";
import { workspaceStore } from "../layout/workspace-store.svelte";
import { collectSessions, type AgentLaunch } from "../layout/split-tree";
import { toXtermTheme } from "../theme/theme-loader";
import { themeStore } from "../theme/theme-store.svelte";
import type { Theme } from "../theme/theme-types";
import { showsCodexComposer, WheelPager } from "./codex-scroll";
import { neutralizePaintedControls } from "./conpty-controls";
import { OutputHighlighter } from "./output-highlighter";
import { markdownLinkProvider } from "./markdown-link-provider";
import { parseOsc7 } from "./osc7";
import { tabCwd } from "./tab-cwd.svelte";
import { tabSize } from "./tab-size.svelte";
import { registerPty, unregisterPty } from "./pty-registry";
import { codexBypassTabs } from "../ai-mode/codex-bypass.svelte";
import { registerTerminal, unregisterTerminal } from "./terminal-registry";
import { copySelection, pasteClipboard } from "./terminal-clipboard";
import { tabTitleStore } from "./tab-title-store.svelte";

// How often the AI-mode classifier re-reads the terminal's rendered screen
// buffer, in ms. xterm.js's onRender can fire many times a second during a
// busy TUI redraw; this keeps that cheap without missing state changes a
// human would notice.
const CLASSIFY_THROTTLE_MS = 250;
// How many of the most recently rendered rows to feed the classifier —
// enough for a typical status line/prompt, without scanning full scrollback.
const CLASSIFY_ROW_COUNT = 20;

export function withMonospaceFallback(family: string): string {
  return family.includes(",") ? family : `"${family}", monospace`;
}

// The first Windows build whose ConPTY no longer reflows on its own and
// measures characters as current terminals do; xterm's own threshold too.
const OLD_CONPTY_BEFORE_BUILD = 21376;

// How long the container size must stay put before the PTY hears about it.
// Each PTY resize makes the shell (and ConPTY on Windows) reflow and redraw
// its whole screen, so a split drag or the 140ms zoom animation, which
// resize many times in a row, would otherwise scramble the output.
const PTY_RESIZE_SETTLE_MS = 100;

/** How often typing takes the console's size back at most (see claimSize). */
const CLAIM_EVERY_MS = 3000;

// An agent console stays covered until its CLI draws (see setStarting):
// how long after its first text, so the screen is whole, and the longest it
// stays covered if the CLI never writes any.
const STARTING_SETTLE_MS = 120;
const STARTING_LIMIT_MS = 20_000;

export interface ThemeApplyOptions {
  fontSizeOverride: number | null;
  fontFamilyOverride: string | null;
  /** 0 (fully transparent) to 100 (opaque). */
  backgroundOpacity: number;
}

export class TerminalInstance {
  readonly term: Terminal;
  private readonly fit: FitAddon;
  private sessionId: string | null = null;
  private disposed = false;
  /** What a discarded console last showed, written above the new one as it
   * mounts, with the line that separates them (see tab-saver). */
  preface: { text: string; rule: string } | null = null;
  /** Until the new console's first output: drop the reset it opens with. */
  private keepScrollback = false;
  // Streaming so a multi-byte UTF-8 character split across two PTY reads
  // decodes correctly instead of producing replacement characters.
  private readonly decoder = new TextDecoder();
  // Streaming for the same reason — an ANSI escape sequence split across
  // two PTY reads shouldn't have its fragments run through the highlight
  // rules in isolation. See OutputHighlighter's docstring.
  private readonly highlighter = new OutputHighlighter();
  onExit: ((code: number) => void) | null = null;

  // Modo IA: keyed by the SessionTab id (what TileChrome/AiModePanel read
  // by), which is known upfront — unlike `sessionId` above (the PTY's own
  // id), which only exists once spawnPty() resolves inside mount().
  private readonly tabId: string;
  private renderSub: IDisposable | null = null;
  private oscSub: IDisposable | null = null;
  private lastClassifyAt = 0;
  private readonly classifyState: ClassifyState = { detectedTool: null };
  // Unix only — stays null forever on Windows (see PtyEvent::ForegroundProcess).
  private lastForegroundProcessPath: string | null = null;

  /** What xterm wanted to send before the PTY existed — see the onData
   * handler in the constructor. */
  private pendingInput: string[] = [];
  private container: HTMLElement | null = null;
  /** Reached through the ConPTY Windows 10 ships (see matchConPty). */
  private oldConPty = false;
  private readonly wheelPager = new WheelPager();
  private lastPtySize: { cols: number; rows: number } | null = null;
  private ptyResizeTimer: ReturnType<typeof setTimeout> | null = null;
  /** When it last took its size back (see claimSize). */
  private lastClaimAt = 0;
  /** Identifies the most recent font whose load we're waiting on, so a
   * quick succession of font changes only re-measures for the last one. */
  private fontToken = 0;

  constructor(tabId: string) {
    this.tabId = tabId;
    const theme = themeStore.current;
    this.term = new Terminal({
      allowProposedApi: true,
      cursorBlink: true,
      theme: toXtermTheme(theme),
      fontFamily: withMonospaceFallback(themeStore.effectiveFontFamily),
      fontSize: themeStore.effectiveFontSize,
      lineHeight: theme.font.lineHeight,
      scrollback: 5000,
      // Links a program marks (OSC 8, as `ls --hyperlink` or an agent print
      // them) open where every other link does, without xterm's confirm().
      linkHandler: { activate: (_event, uri) => void openLink(uri).catch(() => {}) },
    });
    this.fit = new FitAddon();
    this.term.loadAddon(this.fit);
    // The addon's own handler would open the link in a window of the web
    // view, not the user's browser.
    this.term.loadAddon(new WebLinksAddon((_event, uri) => void openLink(uri).catch(() => {})));
    // A Markdown file the console names opens rendered in a tab.
    this.term.registerLinkProvider(markdownLinkProvider(this.term, tabId));

    // Unicode 15 widths, and grapheme clusters taken as one character: a ZWJ
    // family (👨‍👩‍👧), a flag, a skin tone, a newer emoji (🫠) take the cells
    // the program counted, so the cursor and the columns after them line up.
    this.term.loadAddon(new UnicodeGraphemesAddon());
    this.term.unicode.activeVersion = "15-graphemes";

    // Buffered until the PTY id arrives rather than dropped. The console's
    // output channel is wired before pty_spawn's reply comes back, so its very
    // first bytes can reach xterm while `sessionId` is still null — and those
    // bytes are ConPTY's cursor-position query (ESC[6n), which blocks the
    // shell's startup until the terminal answers. Dropping that answer left
    // the shell attached to a console it never finished initializing: alive,
    // burning no CPU, printing nothing. It showed up when restoring a layout
    // spawned several consoles at once, which widens that window.
    this.term.onData((data) => {
      if (this.sessionId) void writePty(this.sessionId, data);
      else this.pendingInput.push(data);
      this.claimSize();
    });

    // Typing at a console that's still covered uncovers it: whatever the
    // CLI is waiting for is then in sight.
    this.term.onKey(() => this.setStarting(false));

    this.term.onTitleChange((title) => tabTitleStore.setProgramTitle(this.tabId, title));

    // For the status bar: fitting the console to its pane is what resizes it.
    tabSize.set(this.tabId, this.term.cols, this.term.rows);
    this.term.onResize(({ cols, rows }) => tabSize.set(this.tabId, cols, rows));

    // The shell announces its directory on every prompt (see
    // src-tauri/src/pty/cwd_report.rs) — the only way to know where a console
    // actually is, since the tab only remembers where it was opened. Returning
    // true marks the sequence handled so xterm doesn't pass it on as output.
    this.oscSub = this.term.parser.registerOscHandler(7, (payload) => {
      const dir = parseOsc7(payload);
      if (dir) tabCwd.set(this.tabId, dir);
      return true;
    });

    // Reserve tile zoom, tab cycling and new-tab ahead of xterm's own key
    // handling — some shells/apps bind these to something else, so this has
    // to intercept before xterm forwards the keystroke to the PTY, not react
    // to it after the fact via a window listener. Every TerminalInstance
    // registers this same handler; it's fine that all of them resolve
    // through the same global focusedTileId, since the terminal actually
    // receiving keystrokes is already (in practice) the one belonging to the
    // focused tile.
    //
    // The chords differ on macOS because two modifiers there already belong
    // to someone else: Ctrl carries the shell's control characters, and
    // Option is its Meta key (Option+arrows is word navigation in zsh), so
    // the platform convention of routing app commands through Cmd isn't just
    // cosmetic — it's what keeps those keys reaching the shell. Ctrl+Tab is
    // the exception kept identical everywhere: Tab isn't a control-character
    // chord, and macOS apps use Ctrl+Tab for this too.
    this.term.attachCustomKeyEventHandler((event) => {
      if (event.type !== "keydown") return true;

      // macOS: Option is the shell's Meta for these keys — Option+Backspace
      // kills the previous word, Option+arrows move by word. xterm only does
      // that with macOptionIsMeta, which would also swallow Option+letter,
      // i.e. how @, # and accents are typed on a Spanish Mac layout. So only
      // these keys are translated, and Option keeps composing characters.
      if (isMac && event.altKey && !event.ctrlKey && !event.metaKey && this.sessionId) {
        const meta: Record<string, string> = {
          Backspace: "\x1b\x7f",
          Delete: "\x1bd",
          ArrowLeft: "\x1bb",
          ArrowRight: "\x1bf",
        };
        // `code` as well as `key`: with Option held, some layouts report the
        // composed character in `key` rather than the key's own name.
        const sequence = meta[event.key] ?? meta[event.code];
        if (sequence) {
          event.preventDefault();
          void writePty(this.sessionId, sequence);
          return false;
        }
      }

      // The other half of the macOS text-editing convention: where Option is
      // "by word", Cmd is "the whole line" — Cmd+Backspace erases the line
      // being typed (^U), the same as in any native text field. No shortcut
      // uses Cmd+Backspace, so this never takes a key away from the app.
      if (
        isMac &&
        event.metaKey &&
        !event.ctrlKey &&
        !event.altKey &&
        this.sessionId &&
        (event.key === "Backspace" || event.code === "Backspace")
      ) {
        event.preventDefault();
        void writePty(this.sessionId, "\x15");
        return false;
      }

      // Copy only takes the key when there IS a selection: with none, Ctrl+C
      // has to keep reaching the shell as the interrupt. On Windows plain
      // Ctrl+C copies too (see isCopyChord), and lets go of the selection
      // as it does, so pressing it again interrupts, as in Windows Terminal.
      if (
        this.term.hasSelection() &&
        isCopyChord(event, appConfigStore.getEffectiveShortcut("copy"), isWindows)
      ) {
        event.preventDefault();
        void copySelection().then(() => {
          if (isPlainCtrlC(event)) this.term.clearSelection();
        });
        return false;
      }

      // On Windows plain Ctrl+V pastes too, as in Windows Terminal (see
      // isPasteChord): Claude Code there doesn't paste text on it. When the
      // clipboard holds no text (an image), the key still reaches the
      // program, which may take the image itself.
      if (isPasteChord(event, appConfigStore.getEffectiveShortcut("paste"), isWindows)) {
        event.preventDefault();
        const plainCtrlV = isPlainCtrlV(event);
        void pasteClipboard().then((pasted) => {
          if (!pasted && plainCtrlV && this.sessionId) void writePty(this.sessionId, "\x16");
        });
        return false;
      }

      if (eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("selectAll"))) {
        event.preventDefault();
        this.term.selectAll();
        return false;
      }

      if (eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("zoomTile"))) {
        event.preventDefault();
        if (event.key === "ArrowUp") {
          workspaceStore.zoomFocused();
        } else {
          workspaceStore.unzoom();
        }
        return false;
      }

      if (eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("cycleTab"), { ignore: ["shift"] })) {
        event.preventDefault();
        workspaceStore.cycleTab(event.shiftKey ? -1 : 1);
        return false;
      }

      // The exclude guard keeps AltGr chords (reported as Ctrl+Alt on
      // Spanish/Latin keyboard layouts) from also opening a tab, no matter
      // what the user remaps "new tab" to.
      if (eventMatchesKeybinding(event, appConfigStore.getEffectiveShortcut("newTab"), { exclude: ["alt"] })) {
        event.preventDefault();
        workspaceStore.newTabLikeFocused();
        return false;
      }

      return true;
    });

    // Modo IA: re-classify this session's state from whatever is actually
    // on screen after each repaint, rather than scanning raw incoming PTY
    // bytes — Claude Code/Codex redraw in place (a spinner rewrites the same
    // row), so the relevant line may have been drawn several chunks ago and
    // not touched since. xterm has already done the cursor/clear-line
    // interpretation for us; reading its buffer back gives the true current
    // screen. Subscribed unconditionally (cheap: one flag check per render
    // when the mode is off) rather than attached/detached on toggle.
    this.renderSub = this.term.onRender(() => {
      if (!appConfigStore.aiModeEnabled || !this.sessionId) return;
      const now = performance.now();
      if (now - this.lastClassifyAt < CLASSIFY_THROTTLE_MS) return;
      this.lastClassifyAt = now;

      const buf = this.term.buffer.active;
      const rowCount = Math.min(CLASSIFY_ROW_COUNT, buf.length);
      // baseY (not buf.length - rowCount) is the top of the *live* screen —
      // using it keeps classification pinned to the current state even
      // while the user has scrolled back through history.
      const startY = Math.max(0, buf.baseY + this.term.rows - rowCount);
      const lines: string[] = [];
      for (let y = startY; y < startY + rowCount; y++) {
        lines.push(buf.getLine(y)?.translateToString(true) ?? "");
      }
      const result = classify(lines, this.classifyState, this.lastForegroundProcessPath);
      aiStatusStore.set(this.tabId, result);
      if (result.tool === "gemini" && appConfigStore.companionEnabled) captureGemini(lines);
    });
  }

  /** Told when an agent console starts, and again once its CLI has drawn
   * something: Terminal.svelte covers the console in between. */
  onStarting: ((starting: boolean) => void) | null = null;
  private starting = false;
  private startingTimer: ReturnType<typeof setTimeout> | null = null;

  private setStarting(starting: boolean): void {
    if (this.startingTimer) clearTimeout(this.startingTimer);
    this.startingTimer = null;
    if (this.disposed || this.starting === starting) return;
    this.starting = starting;
    if (starting) {
      // A CLI that never draws anything still gets its console back.
      this.startingTimer = setTimeout(() => this.setStarting(false), STARTING_LIMIT_MS);
    }
    this.onStarting?.(starting);
  }

  /** Whether the CLI has put anything on screen yet. The first bytes of a
   * console are ConPTY's own (clearing, the cursor's position), not text. */
  private hasText(): boolean {
    const buffer = this.term.buffer.active;
    for (let y = 0; y < this.term.rows; y++) {
      if (buffer.getLine(buffer.baseY + y)?.translateToString(true).trim()) return true;
    }
    return false;
  }

  /** Uncovers the console once there's text on it — a moment later, so
   * what shows is its first screen and not that screen half drawn. */
  private uncoverWhenDrawn(): void {
    if (!this.starting || this.startingTimer === null || !this.hasText()) return;
    clearTimeout(this.startingTimer);
    this.startingTimer = null;
    setTimeout(() => this.setStarting(false), STARTING_SETTLE_MS);
  }

  async mount(
    container: HTMLElement,
    shellPath?: string,
    shellArgs?: string[],
    cwd?: string,
    agent?: AgentLaunch,
    attach?: string,
    /** With `attach`: the tailnet address of the computer whose console it is. */
    attachHost?: string,
  ): Promise<void> {
    this.container = container;
    this.term.open(container);
    // Ahead of xterm, which would scroll its own scrollback.
    container.addEventListener("wheel", this.pageCodex, { capture: true, passive: false });
    // Taken up again — its tab chosen, the window back in front, clicked
    // into: the size a phone may have taken meanwhile comes back.
    this.term.textarea?.addEventListener("focus", () => this.claimSize({ now: true }));
    this.fit.fit();
    if (this.preface) {
      // Pushed into the scrollback whole: the new console paints its screen
      // from the top, over anything left on it.
      const { text, rule } = this.preface;
      this.preface = null;
      this.keepScrollback = true;
      this.term.write(`\x1b[2m${text.replace(/\n/g, "\r\n")}\r\n── ${rule} ──\x1b[0m${"\r\n".repeat(this.term.rows)}\x1b[H`);
    }
    void this.remeasureWhenFontLoads(
      `${themeStore.effectiveFontSize}px ${withMonospaceFallback(themeStore.effectiveFontFamily)}`,
    );
    await this.matchConPty();
    if (this.disposed) return;

    // A console the sessions daemon kept running: shown again as it is. If
    // it's gone by now, the tab starts its shell anew, in its folder.
    if (attach && (await this.start({ shellPath, shellArgs, cwd, attach, attachHost }))) return;
    if (this.disposed) return;

    if (agent) {
      // Known from the start, rather than waiting for its banner or its first
      // hook: the status bar and the tab show the agent right away.
      this.classifyState.detectedTool = agent.tool;
      this.setStarting(true);
      // The agent as the console's own process: once it exits, its tab goes
      // with it. The window's only tab can't close, so there the shell takes
      // its place, at a prompt in that folder.
      const started = await this.start({ shellPath, shellArgs, cwd, agent }, () => {
        if (!workspaceStore.closeSession(this.tabId)) void this.fallBackToShell(shellPath, shellArgs, cwd);
      });
      if (started || this.disposed) return;
      // It couldn't start (uninstalled since): the shell, under the reason.
    }
    await this.start({ shellPath, shellArgs, cwd });
  }

  /** On Windows every console reaches xterm through ConPTY, which lays the
   * screen out itself, so xterm has to read it ConPTY's way. Told it's
   * ConPTY, xterm leaves reflowing on a resize to it. And the one Windows 10
   * ships (before build 21376) measures characters with an older table:
   * newer emoji (🟢) are one column to it, two to Unicode 15. A line it
   * fills to the edge — Claude Code's status line, Oh My Posh's right-hand
   * prompt — then runs one column past xterm's edge, wraps, and scrolls
   * the screen, after which everything ConPTY places lands a row off:
   * duplicated footers and prompts, the cursor beside its line. So there
   * xterm measures with its own classic table, the one that agrees. */
  private async matchConPty(): Promise<void> {
    if (!isWindows) return;
    const buildNumber = await windowsBuild();
    if (this.disposed) return;
    this.term.options.windowsPty = { backend: "conpty", ...(buildNumber ? { buildNumber } : {}) };
    this.oldConPty = !buildNumber || buildNumber < OLD_CONPTY_BEFORE_BUILD;
    if (this.oldConPty) this.term.unicode.activeVersion = "6";
  }

  /** The wheel over Codex, where ConPTY keeps from xterm that Codex wants it
   * (see codex-scroll). Shift+wheel, and a view already scrolled back into
   * what came before Codex, stay xterm's. */
  private readonly pageCodex = (event: WheelEvent): void => {
    if (!this.oldConPty || !this.sessionId || event.shiftKey || event.ctrlKey || event.deltaY === 0) return;
    const buffer = this.term.buffer.active;
    if (buffer.viewportY !== buffer.baseY || this.term.modes.mouseTrackingMode !== "none") return;
    if (!this.runsCodex()) return;
    event.preventDefault();
    event.stopPropagation();
    const key = this.wheelPager.key(event, event.timeStamp);
    if (key) void writePty(this.sessionId, key);
  };

  /** Codex is what's on screen: the tab was opened as Codex — it stops being
   * one when Codex exits —, or Codex reported from its shell and is still up. */
  private runsCodex(): boolean {
    const root = workspaceStore.root;
    const session = root && collectSessions(root).find((candidate) => candidate.session.id === this.tabId)?.session;
    if (session?.agent) return session.agent.tool === "codex";
    if (tabAgentSessions.byTab[this.tabId]?.tool !== "codex") return false;
    const buffer = this.term.buffer.active;
    const lines: string[] = [];
    for (let y = 0; y < this.term.rows; y++) {
      lines.push(buffer.getLine(buffer.baseY + y)?.translateToString(true) ?? "");
    }
    return showsCodexComposer(lines);
  }

  /** After the agent a console started with exits and its tab has to stay
   * (the window's only one): its shell, in the same tab and the same xterm,
   * so what the agent left on screen stays above. */
  private async fallBackToShell(shellPath?: string, shellArgs?: string[], cwd?: string): Promise<void> {
    if (this.disposed) return;
    this.setStarting(false);
    await this.restartShell(shellPath, shellArgs, cwd);
  }

  /** A fresh shell in this same tab and xterm, once the process it was
   * running has exited. */
  async restartShell(shellPath?: string, shellArgs?: string[], cwd?: string): Promise<void> {
    if (this.disposed) return;
    unregisterPty(this.tabId);
    // Its process is gone, but the console it ran in is still open: on
    // Windows that's a conhost.exe that stays until the session is killed.
    if (this.sessionId) void killPty(this.sessionId);
    this.sessionId = null;
    workspaceStore.dropAgent(this.tabId);
    // A shell now: nothing of the agent's state or usage applies any more.
    this.classifyState.detectedTool = null;
    aiStatusStore.remove(this.tabId);
    agentStatusStore.remove(this.tabId);
    this.term.write("\r\n");
    await this.start({ shellPath, shellArgs, cwd });
  }

  /** Spawns the console's process — or, with `attach`, shows one the
   * sessions daemon kept running. False when an agent couldn't be started,
   * with the reason written to the console, or the console to attach to is
   * gone. `afterExit` replaces `onExit`. */
  private async start(
    opts: {
      shellPath?: string;
      shellArgs?: string[];
      cwd?: string;
      agent?: AgentLaunch;
      attach?: string;
      attachHost?: string;
    },
    afterExit?: () => void,
  ): Promise<boolean> {
    const { shellPath } = opts;
    const spawnSize = { cols: this.term.cols, rows: this.term.rows };
    // Every callback below bails once this instance is gone. A console being
    // torn down keeps producing output (and finally an exit) for a moment,
    // and writing that into an already-disposed xterm throws — inside the
    // Tauri channel's message handler, which is the same dispatch every
    // other console's output rides on. Restoring a layout is exactly when
    // that matters: consoles are created while others are being killed.
    const handlers = {
      onForegroundProcess: (path: string | null) => {
        if (this.disposed) return;
        this.lastForegroundProcessPath = path;
        tabTitleStore.setForegroundProcess(this.tabId, path, shellPath);
      },
      onData: (bytes: Uint8Array) => {
        if (this.disposed) return;
        let decoded = this.decoder.decode(bytes, { stream: true });
        // A new console opens with a full reset (ESC c), which would wipe
        // the scrollback — and with it a discarded console's last screen,
        // kept above. On a fresh xterm it has nothing else to reset.
        if (this.keepScrollback) {
          this.keepScrollback = false;
          if (decoded.startsWith("\x1bc")) decoded = decoded.slice(2);
        }
        const text = isWindows ? neutralizePaintedControls(decoded) : decoded;
        this.term.write(
          themeStore.outputHighlightingEnabled ? this.highlighter.feed(text) : text,
          this.starting ? () => this.uncoverWhenDrawn() : undefined,
        );
      },
      onExit: (code: number) => {
        if (this.disposed) return;
        if (afterExit) afterExit();
        else this.onExit?.(code);
      },
    };
    let spawned: string;
    // The size the console has: the one it was started with, or the one the
    // console being attached to was left at.
    let consoleSize = spawnSize;
    let exitedMeanwhile: number | null = null;
    try {
      if (opts.attach) {
        const kept = await attachPty(
          opts.attach,
          handlers,
          opts.attachHost ? remoteAddress(opts.attachHost) : undefined,
        );
        spawned = kept.id;
        consoleSize = { cols: kept.cols, rows: kept.rows };
        exitedMeanwhile = kept.exitCode;
      } else {
        spawned = await spawnPty({ ...opts, ...spawnSize, ...handlers });
      }
    } catch (err) {
      this.setStarting(false);
      if (opts.attach) return false;
      if (!opts.agent || this.disposed) throw err;
      this.term.write(`\x1b[31m${err instanceof Error ? err.message : String(err)}\x1b[0m\r\n`);
      return false;
    }
    // Disposed while the spawn was in flight (a layout restore replaces tiles
    // faster than a console starts): adopt the session only to kill it, or it
    // would outlive its terminal as an orphan shell. One that was attached
    // to keeps running: it was never this tab's to end.
    if (this.disposed) {
      if (!opts.attach) void killPty(spawned);
      return true;
    }
    this.sessionId = spawned;
    // Whatever xterm produced while the spawn was in flight goes out now, in
    // order — ConPTY's cursor-position query arrives that early, and the shell
    // does not finish starting until it is answered.
    for (const data of this.pendingInput) {
      void writePty(this.sessionId, data);
    }
    this.pendingInput = [];
    registerPty(this.tabId, this.sessionId);
    // Whether a Codex in it runs without approvals or sandbox: the backend
    // read the same setting as it started it. Another machine's console
    // goes by that machine's settings, which aren't known here.
    if (!opts.attach) codexBypassTabs.started(this.tabId, appConfigStore.codexBypassSandbox);
    else if (!opts.attachHost) codexBypassTabs.attached(this.tabId, appConfigStore.codexBypassSandbox);
    // What the Edit menu and the editing shortcuts act on (terminal-registry).
    registerTerminal(this.tabId, {
      hasSelection: () => this.term.hasSelection(),
      selection: () => this.term.getSelection(),
      // xterm wraps it in the bracketed-paste markers when the program turned
      // them on (Claude Code, PSReadLine do) and hands it to onData — the PTY.
      paste: (text) => this.term.paste(text),
      selectAll: () => this.term.selectAll(),
      clear: () => this.term.clear(),
      focus: () => this.focus(),
      recentText: (lines) => {
        const buffer = this.term.buffer.active;
        const text: string[] = [];
        for (let y = 0; y < buffer.length; y++) text.push(buffer.getLine(y)?.translateToString(true) ?? "");
        while (text.length > 0 && text[text.length - 1].trim() === "") text.pop();
        return text.slice(-lines).join("\n");
      },
    });
    this.lastPtySize = consoleSize;
    if (opts.attach) {
      // What its agent did while no window showed it — this computer's
      // consoles only: another's report there.
      if (!opts.attachHost) void restoreAgentEvents(spawned).catch(() => {});
      // Its process ended meanwhile: the tab does what it does on an exit.
      if (exitedMeanwhile !== null) handlers.onExit(exitedMeanwhile);
    }

    // resize() no-ops while sessionId is still null, so a ResizeObserver
    // tick landing during the spawnPty() await above (e.g. surrounding
    // chrome/layout still settling) gets its correction silently dropped —
    // xterm.js ends up at the container's final size while the child
    // process stays spawned at whatever cols/rows were true at the start
    // of mount(). That mismatch is invisible for plain line-output shells
    // but shows up as misplaced/overlapping redraws in full-screen TUIs
    // (e.g. claude) that position output based on their believed terminal
    // size. Re-sync once a session exists to correct any such drift.
    this.resize({ immediate: true });
    return true;
  }

  applyTheme(theme: Theme, options: ThemeApplyOptions): void {
    if (this.disposed) return;
    const fontFamily = withMonospaceFallback(options.fontFamilyOverride ?? theme.font.family);
    const fontSize = options.fontSizeOverride ?? theme.font.size;
    this.term.options.theme = toXtermTheme(theme);
    this.term.options.fontFamily = fontFamily;
    this.term.options.fontSize = fontSize;
    this.term.options.lineHeight = theme.font.lineHeight;
    this.resize();
    void this.remeasureWhenFontLoads(`${fontSize}px ${fontFamily}`);
  }

  /** xterm measures the character cell as soon as the font options are set and
   * caches that one measurement. A font from the picker arrives through an
   * @font-face with `font-display: swap` (see theme/google-fonts.ts), so the
   * measurement can land on the fallback face and then never be revisited:
   * every cell afterwards is drawn at a width the shell doesn't share, which
   * is what leaves the cursor a few columns off and characters on screen that
   * the shell believes it already erased. */
  private async remeasureWhenFontLoads(fontSpec: string): Promise<void> {
    const token = ++this.fontToken;
    try {
      await document.fonts.load(fontSpec);
      await document.fonts.ready;
    } catch {
      // An unloadable family just keeps the fallback metrics, which are
      // already what's on screen.
      return;
    }
    if (this.disposed || token !== this.fontToken) return;
    // OptionsService drops a write that equals the current value, so the cell
    // is only re-measured if the family actually changes — hence the detour
    // through a face that is never the configured one.
    const family = this.term.options.fontFamily ?? "monospace";
    this.term.options.fontFamily = family === "serif" ? "monospace" : "serif";
    this.term.options.fontFamily = family;
    this.resize({ immediate: true });
  }

  /** Fits xterm to its container and, once the size settles, tells the PTY.
   * Skipped while the pane is hidden: an inactive tab is `display: none`, so
   * its container measures nothing and fitting would shrink the session to a
   * few columns, making the shell reflow its whole screen into garbage by
   * the time the tab is shown again. */
  resize(options?: { immediate?: boolean }): void {
    if (this.disposed) return;
    if (this.container && (this.container.clientWidth === 0 || this.container.clientHeight === 0)) return;
    this.fit.fit();
    if (!this.sessionId) return;
    if (this.ptyResizeTimer) clearTimeout(this.ptyResizeTimer);
    this.ptyResizeTimer = null;
    if (options?.immediate) {
      this.syncPtySize();
      return;
    }
    this.ptyResizeTimer = setTimeout(() => {
      this.ptyResizeTimer = null;
      this.syncPtySize();
    }, PTY_RESIZE_SETTLE_MS);
  }

  /** Only a real change in cols/rows reaches the PTY: re-showing a tab or a
   * repaint at the same size must not make the shell redraw. */
  private syncPtySize(): void {
    if (this.disposed || !this.sessionId) return;
    const { cols, rows } = this.term;
    if (this.lastPtySize?.cols === cols && this.lastPtySize.rows === rows) return;
    this.lastPtySize = { cols, rows };
    // A prompt drawn against the old width doesn't move on its own — the
    // console just reflows the cells it already has, which is how
    // oh-my-posh's right-hand block ends up wrapped onto a second row. The
    // backend decides whether this shell needs (and can take) the nudge.
    const id = this.sessionId;
    void resizePty(id, cols, rows)
      .then(() => promptRedrawPty(id))
      .catch(() => {});
  }

  /** A console has one size wherever it's shown: someone on the tailnet
   * (a phone) may have sized it to their screen. Taken up again here, it
   * gets this tab's back — on focus, and on typing, for when the window
   * never lost it; that one at most every few seconds. */
  private claimSize(options?: { now?: boolean }): void {
    if (this.disposed || !this.sessionId || !this.lastPtySize || this.ptyResizeTimer) return;
    const { cols, rows } = this.term;
    // A resize of its own on the way: that one sizes it.
    if (this.lastPtySize.cols !== cols || this.lastPtySize.rows !== rows) return;
    const at = Date.now();
    if (!options?.now && at - this.lastClaimAt < CLAIM_EVERY_MS) return;
    this.lastClaimAt = at;
    const id = this.sessionId;
    void claimPtySize(id, cols, rows)
      .then((changed) => (changed ? promptRedrawPty(id) : undefined))
      .catch(() => {});
  }

  focus(): void {
    this.term.focus();
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    if (this.startingTimer) clearTimeout(this.startingTimer);
    if (this.ptyResizeTimer) clearTimeout(this.ptyResizeTimer);
    this.container?.removeEventListener("wheel", this.pageCodex, { capture: true });
    this.renderSub?.dispose();
    this.renderSub = null;
    this.oscSub?.dispose();
    this.oscSub = null;
    tabCwd.remove(this.tabId);
    tabSize.remove(this.tabId);
    // Also covers teardown paths that don't go through workspaceStore's
    // closeTab (e.g. closing the whole window/tile) — remove() is an
    // idempotent no-op if that already fired.
    aiStatusStore.remove(this.tabId);
    agentStatusStore.remove(this.tabId);
    tabAgentSessions.remove(this.tabId);
    codexBypassTabs.remove(this.tabId);
    unregisterPty(this.tabId);
    unregisterTerminal(this.tabId);
    tabTitleStore.remove(this.tabId);
    if (this.sessionId) void killPty(this.sessionId);
    this.term.dispose();
  }

  /** Lets go of the view and leaves the console running in the sessions
   * daemon, for the tab to attach to again (a tab put to sleep, see
   * tab-saver). What the tab knows of it — its folder, title, agent and
   * conversation — stays, as the tab does. False when the daemon doesn't
   * run it: then nothing changed, and the caller disposes as usual. */
  async release(): Promise<boolean> {
    if (this.disposed || !this.sessionId) return false;
    if (!(await releasePty(this.sessionId).catch(() => false))) return false;
    this.disposed = true;
    if (this.startingTimer) clearTimeout(this.startingTimer);
    if (this.ptyResizeTimer) clearTimeout(this.ptyResizeTimer);
    this.container?.removeEventListener("wheel", this.pageCodex, { capture: true });
    this.renderSub?.dispose();
    this.renderSub = null;
    this.oscSub?.dispose();
    this.oscSub = null;
    tabSize.remove(this.tabId);
    unregisterPty(this.tabId);
    unregisterTerminal(this.tabId);
    this.term.dispose();
    return true;
  }
}
