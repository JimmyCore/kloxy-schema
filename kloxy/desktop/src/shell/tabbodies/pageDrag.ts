// After a drag the browser still fires a click: that one must not jump to the sheet.
let dragged = false;

export const wasDragged = () => dragged;

/** Marks the end of a drag until the click that follows it has passed. */
export function markDragged() {
  dragged = true;
  window.setTimeout(() => (dragged = false), 0);
}

/** Nearest ancestor with its own scroll bar (the tab content). */
export function scrollParent(el: HTMLElement | null): HTMLElement | null {
  for (let p = el?.parentElement; p; p = p.parentElement) {
    const o = getComputedStyle(p).overflowY;
    if ((o === "auto" || o === "scroll") && p.scrollHeight > p.clientHeight) return p;
  }
  return null;
}
