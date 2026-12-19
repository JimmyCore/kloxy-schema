// Navigation of the sheet view: which pages are shown, jumps to a page or a spot, and the jump to an AI proposal.

import type { PageInfo } from "../ipc";
import type { SheetController } from "./controller";
import { releasePages } from "./pageLoader";
import { LABEL_H } from "./pageLayout";

/** Jumps to the page: as a short camera move, with `smooth = false` at once. A page tab switches its page for it. */
export function scrollToPageView(c: SheetController, num: number, smooth: boolean) {
  if (c.only !== null && num !== c.only && c.catalog.some((p) => p.num === num)) {
    c.showOnly(num);
    smooth = false;
  }
  const s = c.layout().find((q) => q.num === num);
  if (!s) return;
  const y = s.top - LABEL_H - 8;
  if (smooth) c.flyTo(c.scrollX, y);
  else c.scrollTo(y);
  c.onChange();
}

/** Moves the view so that page point `at` is in the middle (camera move); `rect` lights up briefly. */
export function focusOnView(c: SheetController, page: number, at: [number, number], rect: [number, number, number, number] | null) {
  const s = c.layout().find((q) => q.num === page);
  const p = c.pages.find((q) => q.info.num === page);
  if (!s || !p) return;
  const y = s.top + (p.info.paper[3] - at[1]) * c.zoom - c.vh / 2;
  // horizontally only when the content is wider than the view
  const x = c.contentWidth() > c.vw ? s.left + c.scrollX + at[0] * c.zoom - c.vw / 2 : c.scrollX;
  c.flyTo(x, y);
  c.flash = rect ? { page, rect, t0: -1, born: performance.now() } : null;
  c.onChange();
  c.overDirty = true;
  c.kick();
}

export function stepPageView(c: SheetController, delta: number) {
  const nums = c.catalog.map((p) => p.num);
  const i = nums.indexOf(c.currentPage());
  const next = nums[Math.min(nums.length - 1, Math.max(0, i + delta))];
  if (next !== undefined) c.scrollToPage(next);
}

/** All pages of the project; a page tab takes only its page of them. */
export function setPagesView(c: SheetController, pages: PageInfo[]) {
  c.cam.cancel();
  releasePages(c);
  c.catalog = pages;
  const shown = c.only === null ? pages : pages.filter((p) => p.num === c.only);
  c.pages = shown.map((info) => ({ info, data: null, locks: [], loose: [], pins: [], tok: 0, loading: false, fetchMs: 0, decodeMs: 0 }));
  c.clampScroll();
  c.dirty = true;
  c.kick();
}

/** Shows only this page (page tab), fitted whole; `null`: all pages. */
export function showOnlyView(c: SheetController, num: number | null) {
  const changed = num !== c.only;
  c.only = num;
  c.setPages(c.catalog);
  if (num !== null) c.fitPage();
  if (changed && num !== null) c.onOnly(num);
}

/** Frame of the objects `ids` on page `page` (what an AI proposal added); `null` if there are none. */
export function proposalBoxOf(c: SheetController, page: number, ids: number[]): [number, number, number, number] | null {
  const want = new Set(ids);
  const items = c.pages.find((q) => q.info.num === page)?.data?.items;
  if (!items) return null;
  let b: [number, number, number, number] | null = null;
  const add = (x0: number, y0: number, x1: number, y1: number) => {
    b = b ? [Math.min(b[0], x0), Math.min(b[1], y0), Math.max(b[2], x1), Math.max(b[3], y1)] : [x0, y0, x1, y1];
  };
  for (const it of items) {
    if (!want.has(it.obj)) continue;
    if (it.k === 0) {
      for (let i = 0; i + 1 < it.pts.length; i += 2) add(it.pts[i], it.pts[i + 1], it.pts[i], it.pts[i + 1]);
    } else if (it.k === 1) add(it.ox, it.oy, it.ox + it.w, it.oy + it.h);
    else add(it.rect[0], it.rect[1], it.rect[2], it.rect[3]);
  }
  return b;
}

/** Jumps to the AI proposal: load the page, put the view on its objects, light up the area. */
export async function focusProposalView(c: SheetController, page: number, ids: number[]): Promise<boolean> {
  await c.load(page);
  const b = c.proposalBox(page, ids);
  if (!b) {
    c.scrollToPage(page);
    return false;
  }
  const pad = 12;
  c.focusOn(page, [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2], [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad]);
  return true;
}
