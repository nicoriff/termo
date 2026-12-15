/**
 * Which consoles were started while Preferences said Codex runs without
 * approvals or sandbox (`--dangerously-bypass-approvals-and-sandbox`),
 * keyed by tab id like the other Modo IA stores.
 *
 * The backend reads the setting when it starts a console: an agent tab gets
 * the flag on its command line, a shell the variable its `codex` stand-in
 * adds it on (see pty/console_shims.rs). Either way it's the console's from
 * then on, so turning the setting off later doesn't make one safe, and
 * turning it on doesn't reach the consoles already open. This mirrors that
 * for the status bar's warning (statusbar/CodexBypassAlert.svelte).
 */
class CodexBypassTabs {
  byTab = $state<Record<string, boolean>>({});

  /** A console just started in `tabId` with the setting as it was then. */
  started(tabId: string, bypass: boolean): void {
    if (this.byTab[tabId] === bypass) return;
    this.byTab = { ...this.byTab, [tabId]: bypass };
  }

  /** A console the sessions daemon kept running, attached to again. What it
   * was started with is only known if this window saw it start; otherwise
   * the setting as it is now is the best guess. */
  attached(tabId: string, bypass: boolean): void {
    if (tabId in this.byTab) return;
    this.started(tabId, bypass);
  }

  has(tabId: string): boolean {
    return this.byTab[tabId] ?? false;
  }

  remove(tabId: string): void {
    if (!(tabId in this.byTab)) return;
    const next = { ...this.byTab };
    delete next[tabId];
    this.byTab = next;
  }
}

export const codexBypassTabs = new CodexBypassTabs();
