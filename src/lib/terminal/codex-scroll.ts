/**
 * The mouse wheel over Codex, on Windows 10.
 *
 * Codex opens full screen and scrolls its conversation itself, so nothing of
 * it reaches xterm's scrollback; to do that it asks the terminal for the
 * wheel. Windows 10's ConPTY keeps that request to itself: xterm never hears
 * of it, scrolls a scrollback with nothing in it, and the wheel does nothing.
 * Handing Codex the wheel's own sequence doesn't work either. Page Up and
 * Page Down do get through, so there the wheel is turned into those.
 *
 * Pure — no runes, no xterm — so it can be unit-tested in plain Node, same
 * approach as `osc7.ts`.
 */

export const PAGE_UP = "\x1b[5~";
export const PAGE_DOWN = "\x1b[6~";

/** What one notch of a mouse wheel moves, in pixels. */
const NOTCH_PX = 100;
/** The same in lines, for a wheel that reports those. */
const NOTCH_LINES = 3;
/** A pause this long starts a new gesture: what was left of the last one
 * doesn't count towards it. */
const GESTURE_GAP_MS = 250;

type Wheel = Pick<WheelEvent, "deltaY" | "deltaMode">;

/** Adds up the wheel's movement into page keys: one per notch of a mouse,
 * and as far as a notch goes for a touchpad, which moves a few pixels per
 * event. */
export class WheelPager {
  private moved = 0;
  private lastAt = -Infinity;

  /** The key to send for this event, or null while it hasn't added up to one. */
  key(event: Wheel, at: number): string | null {
    if (event.deltaY === 0) return null;
    const perNotch = event.deltaMode === 0 ? NOTCH_PX : event.deltaMode === 1 ? NOTCH_LINES : 1;
    const notches = event.deltaY / perNotch;
    if (at - this.lastAt > GESTURE_GAP_MS || Math.sign(notches) !== Math.sign(this.moved)) this.moved = 0;
    this.lastAt = at;
    this.moved += notches;
    // Display scaling can leave a notch a hair short of its 100 pixels.
    if (Math.abs(this.moved) < 0.95) return null;
    const key = this.moved < 0 ? PAGE_UP : PAGE_DOWN;
    // One page per event at most: a fast flick would skip past everything.
    this.moved = 0;
    return key;
  }
}

/** Rows Codex writes under its composer: the model and folder, the hints. */
const FOOTER_ROWS = 3;

/**
 * Whether Codex's composer is what the screen ends with: its prompt between
 * two rules, and nothing but its footer below. For a Codex typed in a shell,
 * where nothing dependable says that it has exited: a shell prompt under
 * what Codex left behind isn't mistaken for it.
 */
export function showsCodexComposer(lines: readonly string[]): boolean {
  const rows = lines.map((line) => line.trimEnd());
  while (rows.length > 0 && rows[rows.length - 1] === "") rows.pop();
  const isRule = (row: string) => /^─{10,}/.test(row);
  const bottom = rows.findLastIndex(isRule);
  if (bottom < 0) return false;
  const footer = rows.slice(bottom + 1);
  if (footer.length === 0 || footer.length > FOOTER_ROWS || footer.some((row) => !row.startsWith("  "))) return false;
  const top = rows.slice(0, bottom).findLastIndex(isRule);
  return top >= 0 && rows[top + 1].startsWith("›");
}
