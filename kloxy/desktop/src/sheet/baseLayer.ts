// Base layer of the sheet view: the ground, the page labels and the page images (from the cache or rasterised, stretched while zooming).

import type { SheetController } from "./controller";
import { SHARP_MS } from "./motion";
import { drawColumns, drawGrid, drawLocks, drawLoose, drawPins, drawSim, makePaint } from "./overlayLayers";
import { visibleSlots } from "./pageLayout";
import { renderPage, drawItems } from "./render";
import { CACHE_PX, fitsPageBitmap } from "./pageCache";
import { pushCapped } from "./types";

/** Hatching of the ground beside the page: a fine slant every 8 px, in the template's colour; once per template and pixel density. */
export class HatchGround {
  private last: { key: string; pat: CanvasPattern | null } | null = null;

  pattern(ctx: CanvasRenderingContext2D, color: string, dpr: number): CanvasPattern | null {
    const key = `${color}|${dpr}`;
    if (this.last?.key === key) return this.last.pat;
    const n = Math.max(4, Math.round(8 * dpr));
    const tile = document.createElement("canvas");
    tile.width = tile.height = n;
    const t = tile.getContext("2d");
    let pat: CanvasPattern | null = null;
    if (t) {
      t.strokeStyle = color;
      t.lineWidth = Math.max(1, dpr);
      t.beginPath();
      // from bottom left to top right, seamless across the tiles (the corners drawn too)
      for (const o of [-n, 0, n]) {
        t.moveTo(o, n);
        t.lineTo(o + n, 0);
      }
      t.stroke();
      pat = ctx.createPattern(tile, "repeat");
    }
    this.last = { key, pat };
    return pat;
  }
}

/** The stretched image stays: a zoom runs or was only just now. */
function holdSharp(c: SheetController, now: number): boolean {
  return c.cam.zoomBusy || now - c.zoomT < SHARP_MS;
}

/** Base layer; returns true while pages are still missing. */
export function drawBaseLayer(c: SheetController): boolean {
  c.dirty = false;
  const ctx = c.bctx;
  const hold = holdSharp(c, performance.now());
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.fillStyle = c.theme.bg;
  ctx.fillRect(0, 0, c.base.width, c.base.height);
  // there is no room beside the page: the ground is hatched grey (moves with the page, the pages cover it)
  const hatch = c.hatch.pattern(ctx, c.theme.hatch, c.dpr);
  if (hatch) {
    hatch.setTransform(new DOMMatrix().translateSelf(-c.scrollX * c.dpr, -c.scrollY * c.dpr));
    ctx.fillStyle = hatch;
    ctx.fillRect(0, 0, c.base.width, c.base.height);
  }
  let budget = c.rendersPerFrame;
  let missing = false;
  const slots = c.layout();
  const visible = visibleSlots(slots, c.scrollY, c.vh);
  // An oversized visible set must not evict itself and trigger endless rerasterisation.
  const pageBudget = CACHE_PX / Math.max(1, visible.length);
  for (const s of visible) {
    const top = s.top - c.scrollY;
    const p = c.pages.find((q) => q.info.num === s.num)!;
    // label
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.fillStyle = c.theme.label;
    ctx.font = `600 13px ${c.theme.font}`;
    ctx.textBaseline = "alphabetic";
    ctx.fillText(`${s.num}  ${p.info.title}`, s.left, top - 9);
    // paper edge, so the dark page stands out from the ground
    ctx.strokeStyle = c.theme.line;
    ctx.lineWidth = 1;
    ctx.strokeRect(s.left - 0.5, top - 0.5, s.w + 1, s.h + 1);
    if (!p.data) {
      ctx.fillStyle = c.look.paper;
      ctx.fillRect(s.left, top, s.w, s.h);
      // The loader schedules a frame on completion.
      c.perf.blank++;
      // during a camera move do not load pages it only passes
      if (c.autoLoad && !c.cam.flying) void c.load(s.num);
      continue;
    }
    c.resident.touch(s.num);
    const hidden = c.dragPage === s.num ? c.hiddenKey : "";
    // At high magnification, paint vectors into the viewport instead of allocating a huge page texture.
    if (!fitsPageBitmap(s.w * c.dpr, s.h * c.dpr, pageBudget)) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(s.left, top, s.w, s.h);
      ctx.clip();
      ctx.fillStyle = c.look.paper;
      ctx.fillRect(s.left, top, s.w, s.h);
      const hid = hidden ? new Set(c.drag?.hidden ?? []) : undefined;
      drawItems(ctx, p.data.items, { zoom: c.zoom, ox: s.left, oy: top, paperH: p.info.paper[3], dpr: c.dpr }, { hidden: hid, map: c.look.map });
      ctx.restore();
      continue;
    }
    const gen = p.info.gen;
    let img = c.cache.lookup(s.num, gen, hidden);
    const exact = !!img && Math.abs(img.zoom - c.zoom) < 1e-6;
    const have = img ?? c.cache.any(s.num);
    // when zooming stretch the existing image; rasterise sharp only after rest (only if there is an image at all)
    if (!exact && budget > 0 && !(hold && have)) {
      budget--;
      const hid = hidden ? new Set(c.drag?.hidden ?? []) : undefined;
      const r = renderPage(p.data, c.zoom, c.dpr, hid, c.look);
      pushCapped(c.metrics.renderMs, r.ms);
      c.perf.rendered++;
      c.cache.store(s.num, `${gen}|${c.zoom}|${hidden}`, r.canvas, c.zoom);
      img = c.cache.any(s.num);
    } else if (!exact && !hold) missing = true;
    const sharp = !!img && Math.abs(img.zoom - c.zoom) < 1e-6;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (img && sharp) {
      c.perf.hit++;
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(img.canvas, Math.round(s.left * c.dpr), Math.round(top * c.dpr));
    } else {
      // stretched (zoom runs, revision not rendered yet): existing image without rounding the edges, otherwise they jitter; without an image white
      const any = img ?? c.cache.any(s.num);
      if (any) {
        c.perf.scaled++;
        ctx.imageSmoothingEnabled = true;
        ctx.drawImage(any.canvas, s.left * c.dpr, top * c.dpr, s.w * c.dpr, s.h * c.dpr);
      } else {
        c.perf.blank++;
        ctx.fillStyle = c.look.paper;
        ctx.fillRect(s.left * c.dpr, top * c.dpr, s.w * c.dpr, s.h * c.dpr);
      }
    }
  }
  // Sheet decorations stay on the viewport canvas until the camera, data or appearance changes.
  // Keep the original stacking order and leave the per-page bitmap cache untouched.
  ctx.save();
  const paint = makePaint(c, visible);
  drawGrid(c, visible);
  drawColumns(c, visible);
  drawLocks(c, visible, paint);
  drawLoose(c, visible, paint);
  drawPins(c, visible, paint);
  drawSim(c, visible, paint, hold);
  ctx.restore();
  return missing;
}
