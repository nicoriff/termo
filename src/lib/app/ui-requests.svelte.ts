import type { AiSessionStatus } from "$lib/ai-mode/classifier";

/** Something the command palette asks of the piece of the window that knows
 * how to do it, and that shows what comes of it (an error, a box to fill). */
export type UiRequest =
  /** The list of the tabs in a state, as Ctrl+1..4 opens it. */
  | { kind: "aiList"; status: AiSessionStatus }
  | { kind: "keepAwake" }
  | { kind: "remoteAccess"; on: boolean }
  | { kind: "importAgents" }
  /** A run that couldn't start: shown on its agent or team in the panel. */
  | { kind: "runError"; agentId?: string; projectId?: string; text: string }
  | { kind: "newBranch" }
  /** The Harness panel's section where an agent helps, unfolded. */
  | { kind: "harnessAssist" };

class UiRequests {
  private current = $state<UiRequest | null>(null);

  ask(request: UiRequest): void {
    this.current = request;
  }

  /** The request of that kind waiting, if any. It waits for a panel that's
   * only now opening. */
  waiting<K extends UiRequest["kind"]>(kind: K): Extract<UiRequest, { kind: K }> | null {
    return this.current?.kind === kind ? (this.current as Extract<UiRequest, { kind: K }>) : null;
  }

  done(): void {
    this.current = null;
  }
}

export const uiRequests = new UiRequests();
