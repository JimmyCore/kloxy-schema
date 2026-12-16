// Pointer on a symbol row: a click arms the symbol, dragging onto the sheet places it there.

import type { PointerEvent as ReactPointerEvent, RefObject } from "react";
import { runCommand } from "../../commands/registry";
import { store, symbolSet, view } from "../../state";
import type { SymEntry } from "../explorerRows";
import { addToBar, dropIndexAt, overBar } from "../parts";
import { arm } from "./arm";
import { DRAG_PX } from "./constants";
import { releaseFocus } from "./focus";
import type { SymRowData } from "./types";

export interface DragCtx {
  /** set while a drag runs (the hover preview stays away) */
  dragging: RefObject<boolean>;
  hideHover: () => void;
  setSel: (key: string) => void;
  pick: (e: SymEntry) => void;
}

export function downOnSym(ev: ReactPointerEvent, r: SymRowData, ctx: DragCtx) {
  if (ev.button !== 0) return;
  // no text selection, no focus change; the explorer stays as it is
  ev.preventDefault();
  ctx.setSel(r.key);
  const [x0, y0] = [ev.clientX, ev.clientY];
  let armed: Promise<void> | null = null;
  const root = document.documentElement;
  const onMove = (m: PointerEvent) => {
    if (!armed && Math.hypot(m.clientX - x0, m.clientY - y0) > DRAG_PX) {
      ctx.dragging.current = true;
      ctx.hideHover();
      root.classList.add("se-grabbing");
      releaseFocus();
      armed = arm(r.e.sym.id);
    }
  };
  const end = (u: PointerEvent) => {
    window.removeEventListener("pointermove", onMove, true);
    window.removeEventListener("pointerup", end, true);
    window.removeEventListener("pointercancel", end, true);
    root.classList.remove("se-grabbing");
    ctx.dragging.current = false;
    if (!armed) {
      // no movement: a click
      if (u.type === "pointerup") ctx.pick(r.e);
      return;
    }
    if (u.type !== "pointerup") return;
    // released over the parts bar in the ribbon: as a favorite at that spot, nothing on the sheet
    if (overBar(u.clientX, u.clientY)) {
      const at = dropIndexAt(u.clientX);
      void armed.then(() => {
        if (store.get().tool === "place") runCommand("tool.select");
        void addToBar(symbolSet(store.get()), r.e.sym.id, at);
      });
      return;
    }
    const c = view.sheet;
    // click only once the tool is armed. Esc or right click during the drag ended it: then place nothing.
    // Released beside the sheet (over the explorer, a bar): the tool stays armed, a click into the sheet places.
    void armed.then(() => {
      if (store.get().tool === "place") c?.clickAtClient(u.clientX, u.clientY, u.altKey);
    });
  };
  window.addEventListener("pointermove", onMove, true);
  window.addEventListener("pointerup", end, true);
  window.addEventListener("pointercancel", end, true);
}
