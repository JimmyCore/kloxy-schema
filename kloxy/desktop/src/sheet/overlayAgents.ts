// Agent pointers and the cabinet drag on top of the overlay.

import type { Place } from "./agentPointer";
import type { SheetController } from "./controller";
import type { Slot } from "./types";

/** Pointers of the agents on top of everything else (while they move every frame redraws), then the cabinet drag. */
export function drawAgents(c: SheetController, slots: Slot[]) {
  const ctx = c.octx;
  if (c.agentPtrs.any) {
    const place = (num: number): Place | null => {
      const s = slots.find((q) => q.num === num);
      const p = c.pages.find((q) => q.info.num === num);
      if (!s || !p) return null;
      const top = s.top - c.scrollY;
      return { zoom: c.zoom, ox: s.left, oy: top, paperH: p.info.paper[3], on: top < c.vh && top + s.h > 0 };
    };
    if (c.agentPtrs.draw(ctx, c.dpr, place, c.vw, c.vh, c.theme.font, performance.now())) {
      c.overDirty = true;
      c.kick();
    }
  }
  c.cabinet.draw(ctx, (n, f) => {
    const s = slots.find((q) => q.num === n);
    const p = c.pages.find((q) => q.info.num === n);
    if (s && p) f({ zoom: c.zoom, ox: s.left, oy: s.top - c.scrollY, paperH: p.info.paper[3], dpr: c.dpr });
  });
}
