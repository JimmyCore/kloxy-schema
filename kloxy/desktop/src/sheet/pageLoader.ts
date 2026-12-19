// Page data of the sheet view: fetching a page from the core, dropping the rasterised images, and reloading changed pages.

import { visibleSlots } from "./pageLayout";
import { core } from "../ipc";
import { decodePage, prepareImages } from "./decode";
import type { SheetController } from "./controller";
import type { Loaded } from "./types";

function release(c: SheetController, p: Loaded) {
  const num = p.info.num;
  p.tok++;
  p.loading = false;
  p.data = null;
  p.locks = [];
  p.loose = [];
  p.pins = [];
  c.resident.drop(num);
  c.cache.drop(num);
  c.sim.drop(num);
}

export function releasePages(c: SheetController) {
  for (const p of c.pages) release(c, p);
  c.clearCache();
}

function visiblePages(c: SheetController) {
  return new Set(visibleSlots(c.layout(), c.scrollY, c.vh).map(s => s.num));
}

export async function loadPage(c: SheetController, num: number, force: boolean): Promise<Loaded | undefined> {
  const p = c.pages.find((q) => q.info.num === num);
  if (c.suspended || !p || (p.loading && !force) || (p.data && !force)) return p;
  p.loading = true;
  const tok = ++p.tok;
  try {
    const t0 = performance.now();
    const buf = await core.page(num);
    if (tok !== p.tok) return p;
    const t1 = performance.now();
    const data = decodePage(buf);
    const [locks, loose, pins] = await Promise.all([
      core.lockedFrames(num).catch(() => []),
      core.looseMarks(num).catch(() => []),
      c.pinsAlways ? core.pinOverlay(num).catch(() => []) : [],
      prepareImages(data),
    ]);
    // a newer request (or "refresh") overtook us: drop the result
    if (tok !== p.tok) return p;
    p.decodeMs = performance.now() - t1;
    p.fetchMs = t1 - t0;
    for (const id of c.resident.add(num, data.bytes, () => visiblePages(c))) {
      const old = c.pages.find(q => q.info.num === id);
      if (old) release(c, old);
    }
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
  const ids = new Set(changed);
  if (c.catalog.some(p => ids.has(p.num) && p.gen !== gen)) {
    c.catalog = c.catalog.map(p => ids.has(p.num) ? { ...p, gen } : p);
  }
}

/** Pages changed (command, undo): drop the cache, reload the visible ones at once. */
export function refreshView(c: SheetController, changed: number[], gen: number) {
  c.noteGen(changed, gen);
  c.cabinet.invalidate(changed);
  c.autoLinks = [];
  const vis = c.suspended ? new Set<number>() : visiblePages(c);
  const ids = new Set(changed);
  for (const p of c.pages) {
    const n = p.info.num;
    if (!ids.has(n)) continue;
    p.info = { ...p.info, gen };
    if (vis.has(n)) void c.load(n, true);
    else release(c, p);
  }
  c.hover.clear();
  c.dirty = true;
  c.overDirty = true;
  c.kick();
}
