// Dragging something from a list onto the sheet: past 8 pixels the tool is armed (as after picking it) and the ghost
// follows the pointer; releasing over the sheet places it there, elsewhere the tool stays armed.

import { store, view } from "../state";

/** Call at `pointerdown` of the source; `arm` starts the place tool. */
export function dragToPlace(e: React.PointerEvent, arm: () => Promise<void>) {
  if (e.button !== 0) return;
  const [x0, y0] = [e.clientX, e.clientY];
  let armed: Promise<void> | null = null;
  const onMove = (m: PointerEvent) => {
    if (!armed && Math.hypot(m.clientX - x0, m.clientY - y0) > 8) armed = arm();
  };
  const end = (u: PointerEvent) => {
    window.removeEventListener("pointermove", onMove, true);
    window.removeEventListener("pointerup", end, true);
    window.removeEventListener("pointercancel", end, true);
    if (armed && u.type === "pointerup") {
      const c = view.sheet;
      // the tool is being armed: click only after that. Esc or a right click while dragging ended it: then nothing is
      // placed (and no click of the select tool comes of it)
      void armed.then(() => {
        if (store.get().tool === "place") c?.clickAtClient(u.clientX, u.clientY, u.altKey);
      });
    }
  };
  window.addEventListener("pointermove", onMove, true);
  window.addEventListener("pointerup", end, true);
  window.addEventListener("pointercancel", end, true);
}
