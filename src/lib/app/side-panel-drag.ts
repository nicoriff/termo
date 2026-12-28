import { dropSideAt, type SidePanelId } from "./side-panel-layout";
import { sidePanelStore, type SidePanelDrag } from "./side-panel-store.svelte";

/** How far the pointer moves before a press becomes a drag. */
const THRESHOLD_PX = 4;

function targetAt(x: number, y: number, id: SidePanelId): SidePanelDrag["target"] {
  const hit = document.elementFromPoint(x, y);
  if (!hit) return null;
  if (hit.closest("[data-side-column-drop]")) return { kind: "column" };
  const groupEl = hit.closest<HTMLElement>("[data-side-group]");
  if (!groupEl) return null;
  const group = Number(groupEl.dataset.sideGroup);
  const panels = sidePanelStore.layout.groups[group].panels;
  const strip = groupEl.querySelector<HTMLElement>("[data-side-strip]")!;
  const tabs = [...strip.querySelectorAll<HTMLElement>("[data-side-tab]")];
  if (strip.contains(hit)) {
    const before = tabs.find(tab => {
      const box = tab.getBoundingClientRect();
      return x < box.left + box.width / 2;
    });
    const box = strip.getBoundingClientRect();
    const marker = (before?.getBoundingClientRect().left ?? tabs[tabs.length - 1].getBoundingClientRect().right) - box.left;
    const position = before ? panels.indexOf(before.dataset.sideTab as SidePanelId) : panels.length;
    return { kind: "tabs", group, position, marker };
  }
  const top = strip.getBoundingClientRect().bottom;
  const height = groupEl.getBoundingClientRect().bottom - top;
  const side = dropSideAt((y - top) / height, Math.min(0.12, 36 / height));
  if (side && (tabs.length > 1 || !panels.includes(id))) return { kind: "group", group, side };
  // Dropping on the current content selects the tab without reordering it.
  const position = panels.includes(id) ? panels.indexOf(id) : panels.length;
  return { kind: "tabs", group, position };
}

/**
 * Drags a section toward the side panel from `source` (an activity bar
 * button, or a section's header), the way a tab is dragged: pointer
 * capture, a label following the pointer, and the column showing where it
 * would land. A press that doesn't move stays a click; the click a drag
 * ends in doesn't reach `source`.
 */
export function startSectionDrag(event: PointerEvent, id: SidePanelId, label: string): void {
  if (event.button !== 0) return;
  const source = event.currentTarget as HTMLElement;
  const startX = event.clientX;
  const startY = event.clientY;
  const pointerId = event.pointerId;
  let ghost: HTMLElement | null = null;

  let hover: SidePanelId | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const move = (e: PointerEvent) => {
    if (!ghost) {
      if (Math.hypot(e.clientX - startX, e.clientY - startY) <= THRESHOLD_PX) return;
      try {
        source.setPointerCapture(pointerId);
      } catch {
        // Already released: the drag still follows the window's events.
      }
      ghost = document.createElement("div");
      ghost.className = "side-panel-drag-ghost";
      ghost.textContent = label;
      document.body.appendChild(ghost);
      document.body.classList.add("termo-dragging-section");
      sidePanelStore.drag = { id, target: null };
    }
    ghost.style.transform = `translate(${e.clientX + 12}px, ${e.clientY + 10}px)`;
    const target = targetAt(e.clientX, e.clientY, id);
    const tab = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-side-tab]");
    const next = tab?.dataset.sideTab as SidePanelId | undefined;
    if (hover !== next) {
      hover = next;
      clearTimeout(timer);
      if (next && next !== id) {
        timer = setTimeout(() => {
          if (sidePanelStore.drag) sidePanelStore.drag.preview = next;
        }, 450);
      }
    }
    const preview = hover === sidePanelStore.drag?.preview ? hover : undefined;
    sidePanelStore.drag = { id, target, preview };
  };

  const end = (e: PointerEvent) => {
    clearTimeout(timer);
    window.removeEventListener("pointermove", move, true);
    window.removeEventListener("pointerup", end, true);
    window.removeEventListener("pointercancel", end, true);
    if (!ghost) return;
    ghost.remove();
    document.body.classList.remove("termo-dragging-section");
    if (e.type === "pointerup") sidePanelStore.drop();
    else sidePanelStore.drag = null;
    swallowNextClick();
  };

  window.addEventListener("pointermove", move, true);
  window.addEventListener("pointerup", end, true);
  window.addEventListener("pointercancel", end, true);
}

/** The click that follows letting go: it's the drag's end, not a press. */
function swallowNextClick(): void {
  const swallow = (e: MouseEvent) => {
    e.stopPropagation();
    e.preventDefault();
  };
  window.addEventListener("click", swallow, { capture: true, once: true });
  setTimeout(() => window.removeEventListener("click", swallow, true), 0);
}
