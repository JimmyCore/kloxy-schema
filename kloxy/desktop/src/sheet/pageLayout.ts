// Where the pages lie in the sheet view: pages stacked top to bottom, narrower ones centred on the widest,
// with a label above each. Pure geometry in screen pixels, without canvas or state.

import type { Anchor, Slot } from "./types";

/** Height of the page label above a page */
export const LABEL_H = 30;
/** Gap between two pages */
export const GAP = 28;
/** Margin of the view */
export const MARGIN = 28;

/** A page as the layout needs it: number and paper `[x, y, width, height]` in pt. */
export interface Sheet {
  num: number;
  paper: readonly number[];
}

/** Width of the content: the widest page with margin, at least the view. */
export function contentWidth(sheets: readonly Sheet[], z: number, vw: number): number {
  let w = 0;
  for (const s of sheets) w = Math.max(w, s.paper[2]);
  return Math.max(vw, w * z + 2 * MARGIN);
}

export function contentHeight(sheets: readonly Sheet[], z: number): number {
  if (!sheets.length) return 0;
  let h = 2 * MARGIN + (sheets.length - 1) * GAP;
  for (const s of sheets) h += LABEL_H + s.paper[3] * z;
  return h;
}

/** Slots of the pages at zoom `z` and horizontal scroll `sx`. */
export function slots(sheets: readonly Sheet[], z: number, sx: number, vw: number): Slot[] {
  const out: Slot[] = [];
  const cw = contentWidth(sheets, z, vw);
  let y = MARGIN;
  for (const s of sheets) {
    const w = s.paper[2] * z;
    const h = s.paper[3] * z;
    out.push({ num: s.num, top: y + LABEL_H, left: (cw - w) / 2 - sx, w, h });
    y += LABEL_H + h + GAP;
  }
  return out;
}

/** Page and page point (pt, y up) under a screen point, with 4 px of slack around each page. */
export function sheetAt(sl: readonly Slot[], paperH: (num: number) => number, scrollY: number, z: number, x: number, y: number): { num: number; x: number; y: number; paperH: number } | null {
  for (const s of sl) {
    const top = s.top - scrollY;
    if (y >= top - 4 && y <= top + s.h + 4 && x >= s.left - 4 && x <= s.left + s.w + 4) {
      const ph = paperH(s.num);
      return { num: s.num, x: (x - s.left) / z, y: ph - (y - top) / z, paperH: ph };
    }
  }
  return null;
}

/** The slot nearest to screen height `ay` (for a zoom anchor beside the pages). */
export function nearestSlot(sl: readonly Slot[], scrollY: number, ay: number): Slot | null {
  let best: Slot | null = null;
  let bd = Infinity;
  for (const s of sl) {
    const top = s.top - scrollY;
    const d = ay < top ? top - ay : ay > top + s.h ? ay - top - s.h : 0;
    if (d < bd) {
      bd = d;
      best = s;
    }
  }
  return best;
}

/** Scroll that keeps the page point of anchor `a` at its screen spot, for the anchor page's slot at the new zoom. */
export function anchorScroll(slot: Slot, paperH: number, z: number, a: Anchor): { x: number; y: number } {
  return { x: slot.left + a.px * z - a.ax, y: slot.top + (paperH - a.py) * z - a.ay };
}

/** Largest scroll (right, down) for content and view sizes. */
export function maxScroll(cw: number, ch: number, vw: number, vh: number): { x: number; y: number } {
  return { x: Math.max(0, cw - vw), y: Math.max(0, ch - vh) };
}
