import type { KeepAwakeState } from "./keep-awake";

/** Whether the computer is being kept awake, as the title bar's button
 * follows it; the command palette names its command after it. */
class KeepAwakeSession {
  state = $state<KeepAwakeState>({ active: false, display: false, until: null });
}

export const keepAwakeSession = new KeepAwakeSession();
