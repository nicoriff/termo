/**
 * Pure keyboard-shortcut logic: parsing/serializing the canonical keybinding
 * string format, matching it against a live key event, and formatting it for
 * display. Deliberately has zero dependency on `app-config.svelte.ts` (that
 * module imports from here instead) and types its event parameter as the
 * structural `KeyLike` rather than DOM's `KeyboardEvent`, so all of this can
 * be unit-tested in plain Node — no jsdom needed (same approach already used
 * by `src/lib/ai-mode/classifier.ts`).
 *
 * Canonical string format: modifiers sorted alphabetically, joined with "+",
 * followed by the key, e.g. "ctrl+shift+tab", "meta+t". The zoom/restore
 * action is the one special case — the user only ever holds a modifier while
 * pressing an arrow, and either arrow means the same thing (up = zoom, down
 * = restore) — so its binding uses the fixed placeholder key "arrow" (e.g.
 * "meta+arrow") and matches either ArrowUp or ArrowDown; which one actually
 * fired is read straight off the event by the caller, not decided here.
 */

import { normalize, scoreMatch } from "./fuzzy-match";
import type { MessageKey } from "../i18n/translate";

export type ShortcutAction =
  | "newWindow"
  | "newTab"
  | "tabMenu"
  | "newClaude"
  | "newCodex"
  | "newGemini"
  | "newCopilot"
  | "newGrok"
  | "newOpencode"
  | "newAntigravity"
  | "favoriteTab"
  | "toggleExplorer"
  | "toggleGit"
  | "toggleHarness"
  | "toggleTabGroups"
  | "toggleKanban"
  | "newKanbanTask"
  | "toggleAgents"
  | "toggleTeams"
  | "toggleOrchestration"
  | "cycleTab"
  | "zoomTile"
  | "commandPalette"
  | "marketplace"
  | "diagnostics"
  | "companion"
  | "quickAsk"
  | "copy"
  | "paste"
  | "selectAll"
  | "aiRunning"
  | "aiAwaiting"
  | "aiError"
  | "aiFinished"
  | "aiNextPending";

export const SHORTCUT_ACTIONS: ShortcutAction[] = [
  "newWindow",
  "newTab",
  "tabMenu",
  "newClaude",
  "newCodex",
  "newGemini",
  "newCopilot",
  "newGrok",
  "newOpencode",
  "newAntigravity",
  "favoriteTab",
  "toggleExplorer",
  "toggleGit",
  "toggleHarness",
  "toggleTabGroups",
  "toggleKanban",
  "newKanbanTask",
  "toggleAgents",
  "toggleTeams",
  "toggleOrchestration",
  "cycleTab",
  "zoomTile",
  "commandPalette",
  "marketplace",
  "diagnostics",
  "companion",
  "quickAsk",
  "copy",
  "paste",
  "selectAll",
  "aiRunning",
  "aiAwaiting",
  "aiError",
  "aiFinished",
  "aiNextPending",
];

/** Catalog keys (translated by the UI with `t()`), keeping this module free of
 * the reactive i18n store so it stays testable in plain Node. */
export const SHORTCUT_LABEL_KEYS: Record<ShortcutAction, MessageKey> = {
  newWindow: "shortcuts.labels.newWindow",
  newTab: "shortcuts.labels.newTab",
  tabMenu: "shortcuts.labels.tabMenu",
  newClaude: "shortcuts.labels.newClaude",
  newCodex: "shortcuts.labels.newCodex",
  newGemini: "shortcuts.labels.newGemini",
  newCopilot: "shortcuts.labels.newCopilot",
  newGrok: "shortcuts.labels.newGrok",
  newOpencode: "shortcuts.labels.newOpencode",
  newAntigravity: "shortcuts.labels.newAntigravity",
  favoriteTab: "shortcuts.labels.favoriteTab",
  toggleExplorer: "shortcuts.labels.toggleExplorer",
  toggleGit: "shortcuts.labels.toggleGit",
  toggleHarness: "shortcuts.labels.toggleHarness",
  toggleTabGroups: "shortcuts.labels.toggleTabGroups",
  toggleKanban: "shortcuts.labels.toggleKanban",
  newKanbanTask: "shortcuts.labels.newKanbanTask",
  toggleAgents: "shortcuts.labels.toggleAgents",
  toggleTeams: "shortcuts.labels.toggleTeams",
  toggleOrchestration: "shortcuts.labels.toggleOrchestration",
  cycleTab: "shortcuts.labels.cycleTab",
  zoomTile: "shortcuts.labels.zoomTile",
  commandPalette: "shortcuts.labels.commandPalette",
  marketplace: "shortcuts.labels.marketplace",
  diagnostics: "shortcuts.labels.diagnostics",
  companion: "shortcuts.labels.companion",
  quickAsk: "shortcuts.labels.quickAsk",
  copy: "shortcuts.labels.copy",
  paste: "shortcuts.labels.paste",
  selectAll: "shortcuts.labels.selectAll",
  aiRunning: "shortcuts.labels.aiRunning",
  aiAwaiting: "shortcuts.labels.aiAwaiting",
  aiError: "shortcuts.labels.aiError",
  aiFinished: "shortcuts.labels.aiFinished",
  aiNextPending: "shortcuts.labels.aiNextPending",
};

export type ModifierName = "alt" | "ctrl" | "meta" | "shift";

const MODIFIER_NAMES: ModifierName[] = ["alt", "ctrl", "meta", "shift"];

const ARROW_KEY = "arrow";

/** Structural stand-in for `KeyboardEvent` — anything with these fields
 * (real or synthetic) can be matched/recorded, so tests don't need jsdom. */
export interface KeyLike {
  key: string;
  /** The physical key ("KeyT"), which Option on macOS doesn't change. */
  code?: string;
  altKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}

/** The key as shortcuts name it. On macOS Option turns a letter into another
 * character (⌥T types "†", ⌥N is a dead key): with it held, the letter is
 * read off the physical key. Never with Ctrl too, which is AltGr elsewhere
 * and types characters of its own. */
function pressedKey(event: KeyLike): string {
  const typed = event.key.toLowerCase();
  if (!event.altKey || event.ctrlKey || /^[a-z0-9]$/.test(typed)) return typed;
  if (event.key.length > 1 && event.key !== "Dead") return typed;
  const physical = /^(?:Key([A-Z])|Digit([0-9]))$/.exec(event.code ?? "");
  return physical ? (physical[1] ?? physical[2]).toLowerCase() : typed;
}

interface ParsedBinding {
  modifiers: Set<ModifierName>;
  key: string;
}

function activeModifiers(event: KeyLike): Set<ModifierName> {
  const mods = new Set<ModifierName>();
  if (event.altKey) mods.add("alt");
  if (event.ctrlKey) mods.add("ctrl");
  if (event.metaKey) mods.add("meta");
  if (event.shiftKey) mods.add("shift");
  return mods;
}

export function serializeKeybinding(modifiers: Iterable<ModifierName>, key: string): string {
  const sorted = MODIFIER_NAMES.filter((m) => new Set(modifiers).has(m));
  return [...sorted, key.toLowerCase()].join("+");
}

export function parseKeybinding(binding: string): ParsedBinding {
  const parts = binding.split("+");
  const key = parts.pop() ?? "";
  const modifiers = new Set<ModifierName>();
  for (const part of parts) {
    if ((MODIFIER_NAMES as string[]).includes(part)) modifiers.add(part as ModifierName);
  }
  return { modifiers, key };
}

export interface MatchOptions {
  /** Modifiers that must NOT be active on the event, regardless of whether
   * the binding itself requires them — e.g. Alt for "newTab", so that
   * whatever the user remaps it to, an AltGr chord (reported as Ctrl+Alt)
   * can never also be interpreted as "new tab". */
  exclude?: ModifierName[];
  /** Modifiers excluded from the modifier-set comparison entirely, on both
   * sides — e.g. Shift for "cycleTab", which flips direction (forward vs.
   * backward) without changing which shortcut it is: Ctrl+Tab and
   * Ctrl+Shift+Tab both count as "the cycle-tab shortcut", and the caller
   * reads event.shiftKey itself to decide which way to cycle. */
  ignore?: ModifierName[];
}

export function eventMatchesKeybinding(event: KeyLike, binding: string, options?: MatchOptions): boolean {
  const parsed = parseKeybinding(binding);
  const eventMods = activeModifiers(event);

  if (options?.exclude?.some((mod) => eventMods.has(mod))) return false;

  for (const mod of options?.ignore ?? []) {
    eventMods.delete(mod);
    parsed.modifiers.delete(mod);
  }

  if (eventMods.size !== parsed.modifiers.size) return false;
  for (const mod of parsed.modifiers) {
    if (!eventMods.has(mod)) return false;
  }

  if (parsed.key === ARROW_KEY) {
    return event.key === "ArrowUp" || event.key === "ArrowDown";
  }
  // The typed character too: combinations recorded before `pressedKey` have it.
  return pressedKey(event) === parsed.key || event.key.toLowerCase() === parsed.key;
}

/**
 * Whether a key press copies the console's selection: the Copy shortcut, or
 * — on Windows, as in Windows Terminal — a plain Ctrl+C. Only asked while
 * there IS a selection; with none, Ctrl+C stays the shell's interrupt.
 */
export function isCopyChord(event: KeyLike, copyBinding: string, windows: boolean): boolean {
  return eventMatchesKeybinding(event, copyBinding) || (windows && isPlainCtrlC(event));
}

/** Ctrl+C and nothing else held: the chord that, copying, should also let go
 * of the selection, so the next Ctrl+C interrupts again. */
export function isPlainCtrlC(event: KeyLike): boolean {
  return eventMatchesKeybinding(event, "ctrl+c");
}

/**
 * Whether a key press pastes into the console: the Paste shortcut, or — on
 * Windows, as in Windows Terminal — a plain Ctrl+V. Programs there (Claude
 * Code among them) don't paste text on Ctrl+V themselves.
 */
export function isPasteChord(event: KeyLike, pasteBinding: string, windows: boolean): boolean {
  return eventMatchesKeybinding(event, pasteBinding) || (windows && isPlainCtrlV(event));
}

/** Ctrl+V and nothing else held: the chord that, with no text to paste,
 * still goes on to the program (which may paste an image itself). */
export function isPlainCtrlV(event: KeyLike): boolean {
  return eventMatchesKeybinding(event, "ctrl+v");
}

/** Keys that produce a visible character on their own — recording one of
 * these with no modifier held is almost always the user just typing, not
 * trying to set a shortcut, so `normalizeEventToBinding` rejects it. */
function isPrintableKey(key: string): boolean {
  return key.length === 1;
}

const NON_RECORDABLE_KEYS = new Set(["Control", "Alt", "Meta", "Shift", "AltGraph"]);

/** Turns a keydown event into a canonical binding string for the shortcut
 * recorder, or `null` if the event shouldn't be captured at all (a bare
 * modifier press, or an unmodified printable key that's more likely typing
 * than an attempt to record a shortcut). */
export function normalizeEventToBinding(event: KeyLike): string | null {
  if (NON_RECORDABLE_KEYS.has(event.key)) return null;
  const mods = activeModifiers(event);
  if (mods.size === 0 && isPrintableKey(event.key)) return null;
  return serializeKeybinding(mods, pressedKey(event));
}

/** Like `normalizeEventToBinding`, but for the zoom/restore row: only an
 * arrow key is a legal recording (any other key is rejected with a message
 * key the recorder UI translates), and at least one modifier is required so
 * plain arrow keys keep doing whatever they already do (e.g. scrollback). */
export function normalizeEventToZoomBinding(event: KeyLike): { binding: string } | { errorKey: MessageKey } {
  if (event.key !== "ArrowUp" && event.key !== "ArrowDown") {
    return { errorKey: "shortcuts.zoomNeedsArrow" };
  }
  const mods = activeModifiers(event);
  if (mods.size === 0) {
    return { errorKey: "shortcuts.zoomNeedsModifier" };
  }
  return { binding: serializeKeybinding(mods, ARROW_KEY) };
}

const DEFAULT_KEYBINDINGS: Record<ShortcutAction, { mac: string; other: string }> = {
  // Shift elsewhere: plain Ctrl+N belongs to the shell (next history line).
  newWindow: { mac: "meta+n", other: "ctrl+shift+n" },
  newTab: { mac: "meta+t", other: "ctrl+t" },
  // T with Shift: the menu of everything a new tab can be (Ctrl+T opens one
  // like the active tab right away).
  tabMenu: { mac: "meta+shift+t", other: "ctrl+shift+t" },
  // Not Ctrl+Alt: on Spanish and other layouts that's AltGr, which types @,
  // # and friends.
  newClaude: { mac: "meta+shift+l", other: "ctrl+shift+l" },
  newCodex: { mac: "meta+shift+x", other: "ctrl+shift+x" },
  // Not G (Agents has it) nor I (the dev tools in debug builds).
  newGemini: { mac: "meta+shift+j", other: "ctrl+shift+j" },
  newCopilot: { mac: "meta+shift+o", other: "ctrl+shift+o" },
  // K, the letter Grok ends in: G is the agents panel.
  newGrok: { mac: "meta+shift+k", other: "ctrl+shift+k" },
  // A function key: Ctrl+Shift has no letter left (Z is redo, I the dev
  // tools in debug builds).
  newOpencode: { mac: "meta+shift+f2", other: "ctrl+shift+f2" },
  newAntigravity: { mac: "meta+shift+f3", other: "ctrl+shift+f3" },
  // F for favorite: adds the focused tab's conversation, or edits it.
  favoriteTab: { mac: "meta+shift+f", other: "ctrl+shift+f" },
  // Not plain Ctrl+B: the shell uses it to move the cursor back.
  toggleExplorer: { mac: "meta+shift+b", other: "ctrl+shift+b" },
  // S, from source control: G is the agents panel's.
  toggleGit: { mac: "meta+shift+s", other: "ctrl+shift+s" },
  // W, the first free letter: H is the quick question's, R orchestration's.
  toggleHarness: { mac: "meta+shift+w", other: "ctrl+shift+w" },
  // Q, one of the few left: U opens a Unicode prompt on Linux, Z is redo.
  toggleTabGroups: { mac: "meta+shift+q", other: "ctrl+shift+q" },
  // U, one of the last letters left (on Linux, IBus may take it for its
  // Unicode prompt: remappable).
  toggleKanban: { mac: "meta+shift+u", other: "ctrl+shift+u" },
  // Alt+Shift: no Ctrl+Shift letter is left. Not Ctrl+Alt, which is AltGr.
  newKanbanTask: { mac: "meta+alt+n", other: "alt+shift+n" },
  toggleAgents: { mac: "meta+shift+g", other: "ctrl+shift+g" },
  // Like newKanbanTask: no Ctrl+Shift letter is left.
  toggleTeams: { mac: "meta+alt+t", other: "alt+shift+t" },
  // R, from oRchestration: O is Copilot's.
  toggleOrchestration: { mac: "meta+shift+r", other: "ctrl+shift+r" },
  cycleTab: { mac: "ctrl+tab", other: "ctrl+tab" },
  zoomTile: { mac: serializeKeybinding(["meta"], ARROW_KEY), other: serializeKeybinding(["alt"], ARROW_KEY) },
  commandPalette: { mac: "meta+shift+p", other: "ctrl+shift+p" },
  marketplace: { mac: "meta+shift+m", other: "ctrl+shift+m" },
  diagnostics: { mac: "meta+shift+d", other: "ctrl+shift+d" },
  companion: { mac: "meta+shift+y", other: "ctrl+shift+y" },
  quickAsk: { mac: "meta+shift+h", other: "ctrl+shift+h" },
  // Ctrl+C/Ctrl+V belong to the shell everywhere but macOS, hence the Shift.
  copy: { mac: "meta+c", other: "ctrl+shift+c" },
  paste: { mac: "meta+v", other: "ctrl+shift+v" },
  // Not Ctrl+Shift+A, the usual pick: aiNextPending already has it.
  selectAll: { mac: "meta+a", other: "ctrl+shift+e" },
  aiRunning: { mac: "meta+1", other: "ctrl+1" },
  aiAwaiting: { mac: "meta+2", other: "ctrl+2" },
  aiError: { mac: "meta+3", other: "ctrl+3" },
  aiFinished: { mac: "meta+4", other: "ctrl+4" },
  aiNextPending: { mac: "meta+shift+a", other: "ctrl+shift+a" },
};

export function getDefaultKeybinding(action: ShortcutAction, isMacPlatform: boolean): string {
  return isMacPlatform ? DEFAULT_KEYBINDINGS[action].mac : DEFAULT_KEYBINDINGS[action].other;
}

export function resolveKeybinding(
  action: ShortcutAction,
  overrides: Partial<Record<ShortcutAction, string | null>>,
  isMacPlatform: boolean,
): string {
  return overrides[action] ?? getDefaultKeybinding(action, isMacPlatform);
}

/** Returns the action whose EFFECTIVE binding (override or default) already
 * uses `binding`, if any other than `except`. Two bindings "conflict" iff
 * their canonical strings are equal — canonicalization (sorted modifiers)
 * already makes that a safe check, no separate normalization needed. */
export function findConflict(
  binding: string,
  except: ShortcutAction,
  overrides: Partial<Record<ShortcutAction, string | null>>,
  isMacPlatform: boolean,
): ShortcutAction | null {
  for (const action of SHORTCUT_ACTIONS) {
    if (action === except) continue;
    if (resolveKeybinding(action, overrides, isMacPlatform) === binding) return action;
  }
  return null;
}

const MAC_MODIFIER_SYMBOLS: Record<ModifierName, string> = {
  ctrl: "⌃",
  alt: "⌥",
  shift: "⇧",
  meta: "⌘",
};

const OTHER_MODIFIER_LABELS: Record<ModifierName, string> = {
  ctrl: "Ctrl",
  alt: "Alt",
  shift: "Shift",
  meta: "Meta",
};

function formatKeyLabel(key: string): string {
  if (key === "tab") return "Tab";
  if (key.length === 1) return key.toUpperCase();
  return key.charAt(0).toUpperCase() + key.slice(1);
}

export function formatKeybindingLabel(binding: string, isMacPlatform: boolean): string {
  const { modifiers, key } = parseKeybinding(binding);
  const ordered = MODIFIER_NAMES.filter((m) => modifiers.has(m));

  if (key === ARROW_KEY) {
    const prefix = isMacPlatform
      ? ordered.map((m) => MAC_MODIFIER_SYMBOLS[m]).join("")
      : ordered.map((m) => OTHER_MODIFIER_LABELS[m]).join("+") + (ordered.length ? "+" : "");
    return isMacPlatform ? `${prefix}↑ / ${prefix}↓` : `${prefix}↑ / ${prefix}↓`;
  }

  if (isMacPlatform) {
    return ordered.map((m) => MAC_MODIFIER_SYMBOLS[m]).join("") + formatKeyLabel(key);
  }
  return [...ordered.map((m) => OTHER_MODIFIER_LABELS[m]), formatKeyLabel(key)].join("+");
}

/** Every shortcut, grouped the way Preferences lists them. A test checks that
 * each action in `SHORTCUT_ACTIONS` appears in exactly one group, so a new
 * action can't be added without showing up in the list. */
export const SHORTCUT_GROUPS: { id: string; titleKey: MessageKey; actions: ShortcutAction[] }[] = [
  {
    id: "tabs",
    titleKey: "preferences.shortcuts.groups.tabs",
    actions: ["newWindow", "newTab", "tabMenu", "cycleTab", "zoomTile", "favoriteTab"],
  },
  {
    id: "agents",
    titleKey: "preferences.shortcuts.groups.agents",
    actions: ["newClaude", "newCodex", "newAntigravity", "newCopilot", "newGrok", "newOpencode", "newGemini"],
  },
  {
    id: "panels",
    titleKey: "preferences.shortcuts.groups.panels",
    actions: [
      "commandPalette",
      "toggleExplorer",
      "toggleGit",
      "toggleHarness",
      "toggleTabGroups",
      "toggleKanban",
      "newKanbanTask",
      "toggleAgents",
      "toggleTeams",
      "toggleOrchestration",
      "marketplace",
      "diagnostics",
      "companion",
      "quickAsk",
    ],
  },
  {
    id: "editing",
    titleKey: "preferences.shortcuts.groups.editing",
    actions: ["copy", "paste", "selectAll"],
  },
  {
    id: "aiMode",
    titleKey: "preferences.shortcuts.groups.aiMode",
    actions: ["aiRunning", "aiAwaiting", "aiError", "aiFinished", "aiNextPending"],
  },
];

/** What the shortcut search matches a key combination against: its label
 * ("⌘⇧T", "Ctrl+Shift+T") plus, on macOS where the label is only symbols, the
 * names people type for those modifiers. */
export function keybindingSearchText(binding: string, isMacPlatform: boolean): string {
  const label = formatKeybindingLabel(binding, isMacPlatform);
  if (!isMacPlatform) return label;
  const names: Record<ModifierName, string> = { ctrl: "ctrl control", alt: "alt option", shift: "shift", meta: "cmd command" };
  const { modifiers } = parseKeybinding(binding);
  return [label, ...MODIFIER_NAMES.filter((m) => modifiers.has(m)).map((m) => names[m])].join(" ");
}

/** The actions whose label or key combination matches every word of `query`,
 * in the order given. The label matches like the command palette's
 * (`scoreMatch`: accent- and case-insensitive, and letters in order, so
 * "aime" finds "AI Mode"); the combination only by substring, since it is
 * short and full of letters that a loose match would hit almost everywhere.
 * An empty query keeps them all. Labels arrive translated, so this stays free
 * of the i18n store. */
export function filterShortcutActions(
  actions: ShortcutAction[],
  query: string,
  labelOf: (action: ShortcutAction) => string,
  bindingOf: (action: ShortcutAction) => string,
): ShortcutAction[] {
  const words = query.split(/\s+/).filter(Boolean);
  if (words.length === 0) return actions;
  return actions.filter((action) => {
    const label = labelOf(action);
    const binding = normalize(bindingOf(action));
    return words.every((word) => scoreMatch(label, word) !== null || binding.includes(normalize(word)));
  });
}
