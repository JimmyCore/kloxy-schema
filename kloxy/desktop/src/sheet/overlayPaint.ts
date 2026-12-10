// Shared helpers of the overlay layers: painting with the camera of one sheet and the glow of the sheet theme.

import type { SheetController } from "./controller";
import type { Item } from "./decode";
import type { Cam } from "./render";
import type { Slot } from "./types";

export type Paint = (num: number, f: (items: Item[], cam: Cam) => void) => void;

/** Paints `f` with the camera of sheet `num` (nothing when the sheet is missing or not loaded). */
export function makePaint(c: SheetController, slots: Slot[]): Paint {
  return (num, f) => {
    const s = slots.find((q) => q.num === num);
    const p = c.pages.find((q) => q.info.num === num);
    if (!s || !p?.data) return;
    f(p.data.items, { zoom: c.zoom, ox: s.left, oy: s.top - c.scrollY, paperH: p.info.paper[3], dpr: c.dpr });
  };
}

/** Switches the glow on in the overlay (only when the theme wants it); `glowOff` resets it. Never on the base image. */
export function glowOn(c: SheetController, color: string) {
  if (c.theme.glow > 0) {
    c.octx.shadowColor = color;
    c.octx.shadowBlur = c.theme.glow * c.dpr;
  }
}

export function glowOff(c: SheetController) {
  if (c.theme.glow > 0) {
    c.octx.shadowBlur = 0;
    c.octx.shadowColor = "rgba(0,0,0,0)";
  }
}
