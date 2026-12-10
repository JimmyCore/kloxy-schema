// Page data of the sheet view: fetching a page from the core, dropping the rasterised images, and reloading changed pages.

import { core } from "../ipc";
import { decodePage, prepareImages } from "./decode";
import type { SheetController } from "./controller";
import type { Loaded } from "./types";

export async function loadPage(c: SheetController, num: number, force: boolean): Promise<Loaded | undefined> {
  const p = c.pages.find((q) => q.info.num === num);
  if (!p || (p.loading && !force) || (p.data && !force)) return p;
  p.loading = true;
  const tok = ++p.tok;
  try {
    const t0 = performance.now();
    const buf = await core.page(num);
    const t1 = performance.now();
    const data = decodePage(buf);
    const locks = await core.lockedFrames(num).catch(() => []);
    const loose = await core.looseMarks(num).catch(() => []);
    const pins = c.pinsAlways ? await core.pinOverlay(num).catch(() => []) : [];
    await prepareImages(data);
    // a newer request (or "refresh") overtook us: drop the result
    if (tok !== p.tok) return p;
    p.decodeMs = performance.now() - t1;
    p.fetchMs = t1 - t0;
    p.data = data;
    p.locks = locks;
    p.loose = loose;
    p.pins = pins;
    // an image made during loading with the new revision but the old data is stale
    if (force) c.cache.drop(num);
    c.dirty = true;
    c.overDirty = true;
    c.kick();
    return p;
  } finally {
    if (tok === p.tok) p.loading = false;
  }
}

export function clearCacheView(c: SheetController) {
  c.cache.clear();
  c.dirty = true;
}

/** New revision in the page list, also for pages a page tab does not show now: if it switches there, the
 * new revision counts (the revision keys the rasterised images, an old one showed the old image). */
export function noteGenView(c: SheetController, changed: number[], gen: number) {
  if (changed.some((n) => c.catalog.some((p) => p.num === n && p.gen !== gen))) c.catalog = c.catalog.map((p) => (changed.includes(p.num) ? { ...p, gen } : p));
}

/** Pages changed (command, undo): drop the cache, reload the visible ones at once. */
export function refreshView(c: SheetController, changed: number[], gen: number) {
  c.noteGen(changed, gen);
  c.cabinet.invalidate(changed);
  c.autoLinks = [];
  const vis = new Set(c.layout().filter((s) => s.top - c.scrollY < c.vh && s.top + s.h - c.scrollY > 0).map((s) => s.num));
  for (const n of changed) {
    const p = c.pages.find((q) => q.info.num === n);
    if (!p) continue;
    p.info = { ...p.info, gen };
    if (vis.has(n)) void c.load(n, true);
    else {
      p.tok++;
      p.loading = false;
      p.data = null;
    }
  }
  c.hover.clear();
  c.dirty = true;
  c.overDirty = true;
  c.kick();
}
