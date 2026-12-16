// Simulation layer of the viewport: colours the sheets by voltage, shows the state of devices and short circuits.

import type { SheetController } from "./controller";
import { fitsPageBitmap, SIM_CACHE_PX } from "./pageCache";
import { pageVisible } from "./layerLogic";
import { drawItems, type Cam } from "./render";
import type { Paint } from "./overlayPaint";
import type { SimEntry } from "./simLayer";
import type { Slot } from "./types";

/** Cache the transparent layer separately so the grid stays below coloured wires.
 * While zooming or on very large pages, draw vectors without allocating a new texture. */
export function drawSim(c: SheetController, slots: Slot[], paint: Paint, zooming: boolean) {
  if (!c.sim.active) return;
  const ctx = c.bctx;
  const cache = c.sim.cache;
  for (const s of slots) {
    const top = s.top - c.scrollY;
    if (!pageVisible(top, s.h, c.vh)) continue;
    const pg = c.pages.find((q) => q.info.num === s.num);
    const e = pg?.data ? c.sim.entry(s.num, pg.data) : null;
    if (!pg || !e) continue;
    paint(s.num, (_items, cam) => {
      const width = Math.ceil(s.w * cam.dpr), height = Math.ceil(s.h * cam.dpr);
      const gen = pg.info.gen;
      let image = cache.lookup(s.num, gen, "");
      if (image?.zoom !== cam.zoom) {
        if (zooming || !fitsPageBitmap(width, height, SIM_CACHE_PX / 2)) {
          paintSimulation(ctx, c, s.num, e, cam);
          return;
        }
        const canvas = new OffscreenCanvas(width, height);
        const layer = canvas.getContext("2d");
        if (!layer) {
          paintSimulation(ctx, c, s.num, e, cam);
          return;
        }
        paintSimulation(layer, c, s.num, e, { ...cam, ox: 0, oy: 0 });
        cache.store(s.num, `${gen}|${cam.zoom}|`, canvas, cam.zoom);
        image = cache.any(s.num)!;
      }
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.drawImage(image.canvas, Math.round(cam.ox * cam.dpr), Math.round(cam.oy * cam.dpr));
    });
  }
}

function paintSimulation(ctx: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D, c: SheetController, num: number, e: SimEntry, cam: Cam) {
  // chosen potential: wide stripe under the wires, the others step back
  ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
  for (const g of e.groups) {
    if (!g.focus) continue;
    ctx.strokeStyle = c.sim.css(g.color, c.look);
    ctx.globalAlpha = 0.35;
    ctx.lineWidth = 7;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.beginPath();
    for (const it of g.items) {
      if (it.k !== 0 || it.pts.length < 4) continue;
      const q = it.pts;
      ctx.moveTo(cam.ox + q[0] * cam.zoom, cam.oy + (cam.paperH - q[1]) * cam.zoom);
      for (let i = 2; i < q.length; i += 2) ctx.lineTo(cam.ox + q[i] * cam.zoom, cam.oy + (cam.paperH - q[i + 1]) * cam.zoom);
    }
    ctx.stroke();
    ctx.lineCap = "butt";
  }
  ctx.globalAlpha = 1;
  for (const g of e.groups) {
    if (!g.items.length) continue;
    ctx.globalAlpha = c.sim.focusOn && !g.focus ? 0.3 : 1;
    drawItems(ctx, g.items, cam, { tint: c.sim.css(g.color, c.look) });
  }
  ctx.globalAlpha = 1;
  for (const d of e.devices) if (d.items.length) drawItems(ctx, d.items, cam, { tint: c.sim.css(d.color, c.look) });
  // short circuit: affected wires dashed red on top
  const shorts = c.sim.shorts.get(num);
  if (shorts?.size) {
    ctx.setTransform(cam.dpr, 0, 0, cam.dpr, 0, 0);
    ctx.strokeStyle = c.theme.danger;
    ctx.lineWidth = 2.5;
    ctx.setLineDash([6, 4]);
    ctx.lineCap = "butt";
    ctx.beginPath();
    for (const it of e.shortPaths) {
      const q = it.pts;
      ctx.moveTo(cam.ox + q[0] * cam.zoom, cam.oy + (cam.paperH - q[1]) * cam.zoom);
      for (let i = 2; i < q.length; i += 2) ctx.lineTo(cam.ox + q[i] * cam.zoom, cam.oy + (cam.paperH - q[i + 1]) * cam.zoom);
    }
    ctx.stroke();
    ctx.setLineDash([]);
  }
}

