// Layout queries of the sheet view: slots of the pages, content size, scroll limits and what lies under a screen spot.
// The numbers come from pageLayout.ts; here they are taken from the controller's pages, zoom and scroll.

import type { PageInfo } from "../ipc";
import type { SheetController } from "./controller";
import { LABEL_H, contentHeight, contentWidth, maxScroll, nearestSlot, sheetAt, slots } from "./pageLayout";
import type { Anchor, Slot } from "./types";

/** The pages as the layout needs them. */
export function sheetsOf(c: SheetController): PageInfo[] {
  return c.pages.map((p) => p.info);
}

export function paperHeightOf(c: SheetController, num: number): number {
  return c.pages.find((q) => q.info.num === num)?.info.paper[3] ?? 0;
}

/**
 * Slots of the pages at zoom `z` and horizontal scroll `sx` (the caller passes the drawn state by default). Pages stand one
 * below the other, narrower ones centred on the widest. The result for the drawn state is cached while nothing changes.
 */
export function layoutOf(c: SheetController, z: number, sx: number): Slot[] {
  const live = z === c.zoom && sx === c.scrollX;
  const lay = c.lay;
  if (live && lay && lay.z === z && lay.sx === sx && lay.vw === c.vw && lay.infos.length === c.pages.length && lay.infos.every((i, k) => i === c.pages[k].info)) return lay.slots;
  const out = slots(sheetsOf(c), z, sx, c.vw);
  if (live) c.lay = { z, sx, vw: c.vw, infos: c.pages.map((p) => p.info), slots: out };
  return out;
}

/** Width of the content: the widest page with margin, at least the view */
export function contentWidthOf(c: SheetController, z: number): number {
  return contentWidth(sheetsOf(c), z, c.vw);
}

export function contentHeightOf(c: SheetController, z: number): number {
  return contentHeight(sheetsOf(c), z);
}

/** Largest scroll (right, down) for the current size of content and view. */
export function maxScrollOf(c: SheetController) {
  return maxScroll(c.contentWidth(), c.contentHeight(), c.vw, c.vh);
}

export function clampScrollOf(c: SheetController) {
  const m = c.maxScroll();
  c.scrollX = Math.max(0, Math.min(c.scrollX, m.x));
  c.scrollY = Math.max(0, Math.min(c.scrollY, m.y));
}

/** Page and page point under a screen spot */
export function pageAtOf(c: SheetController, x: number, y: number): { num: number; x: number; y: number; paperH: number } | null {
  return sheetAt(c.layout(), (num) => paperHeightOf(c, num), c.scrollY, c.zoom, x, y);
}

/** Anchor for a zoom at a screen spot: the page under it (otherwise the nearest one). */
export function anchorAtOf(c: SheetController, ax: number, ay: number): Anchor | null {
  const hit = c.pageAt(ax, ay);
  if (hit) return { num: hit.num, px: hit.x, py: hit.y, ax, ay };
  const best = nearestSlot(c.layout(), c.scrollY, ay);
  const p = best && c.pages.find((q) => q.info.num === best!.num);
  if (!best || !p) return null;
  return { num: best.num, px: (ax - best.left) / c.zoom, py: p.info.paper[3] - (ay - (best.top - c.scrollY)) / c.zoom, ax, ay };
}

/** Page in the middle of the view */
export function currentPageOf(c: SheetController): number {
  const mid = c.scrollY + c.vh / 2;
  let best = c.pages[0]?.info.num ?? 0;
  for (const s of c.layout()) {
    if (s.top - LABEL_H <= mid) best = s.num;
  }
  return best;
}
