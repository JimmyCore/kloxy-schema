// Grid layers of the viewport: the grid of every visible sheet and the patch of grid dots around the pointer.

import type { SheetController } from "./controller";
import { firstLine, gridStepFor, gridTileSize, insideEdge, isMajorLine, lastLine, localDotAlpha, localGridReach, pageVisible, strokeCenter, visibleColumns, visibleYHigh, visibleYLow } from "./layerLogic";
import type { Paint } from "./overlayPaint";
import type { Slot } from "./types";

// One small repeating tile per spacing and style, with a bounded cache for mixed sheet grids.
// Its corners coincide with a major intersection. Painting the last row and column too
// keeps marks crossing a tile edge complete, even for a fractional zoom or device scale.
const tiles = new WeakMap<CanvasRenderingContext2D, Map<string, CanvasPattern>>();

function gridPattern(ctx: CanvasRenderingContext2D, size: number, period: number, cross: boolean, fine: string, major: string, dpr: number) {
  const key = [size, period, cross, fine, major, dpr].join("|");
  let cache = tiles.get(ctx);
  if (!cache) tiles.set(ctx, cache = new Map());
  const hit = cache.get(key);
  if (hit) return hit;
  const tile = new OffscreenCanvas(size, size);
  const t = tile.getContext("2d");
  if (!t) return null;
  const scale = 2 * dpr;
  t.scale(scale, scale);
  const step = size / (scale * period);
  for (let j = 0; j <= period; j++) {
    for (let i = 0; i <= period; i++) {
      const main = period > 1 && !(i % period || j % period);
      const x = i * step, y = j * step;
      t.fillStyle = main ? major : fine;
      if (cross) {
        const arm = main ? 4.5 : 3;
        t.fillRect(x - arm, y - 0.5, 2 * arm, 1);
        t.fillRect(x - 0.5, y - arm, 1, 2 * arm);
      } else {
        const dot = main ? 2.5 : 1.5;
        t.fillRect(x - dot / 2, y - dot / 2, dot, dot);
      }
    }
  }
  const pattern = ctx.createPattern(tile, "repeat");
  if (pattern) {
    if (cache.size >= 4) cache.delete(cache.keys().next().value!);
    cache.set(key, pattern);
  }
  return pattern;
}

/**
 * Grid (F7): dots, crosses or lines at the grid distance (setting or width of the sheet, from the zero point of the sheet).
 * Every n-th line (setting or theme) is a main line and stronger. When the lines get too tight the grid gets coarser
 * (`gridDisplayStep`), it does not vanish. The zero point has a mark, with lines the axes run through.
 */
export function drawGrid(c: SheetController, slots: Slot[]) {
  const ctx = c.bctx;
  if (!c.showGrid) return;
  const g = c.theme.grid;
  const every = g.majorOn ? g.every : 0;
  const isMajor = (k: number) => isMajorLine(k, every);
  for (const s of slots) {
    const p = c.pages.find((q) => q.info.num === s.num);
    const top = s.top - c.scrollY;
    if (!p || !pageVisible(top, s.h, c.vh)) continue;
    const step = gridStepFor(c.gridStep, p.data?.grid, c.zoom);
    // the shown distance is never tighter than GRID_MIN_PX: the grid does not vanish when zooming out, it gets coarser
    const major = every > 1;
    const [pw, ph] = [p.info.paper[2], p.info.paper[3]];
    const [zx, zy] = p.data?.zero ?? [0, 0];
    const sx = (x: number) => s.left + x * c.zoom;
    const sy = (y: number) => top + (ph - y) * c.zoom;
    // visible part of the sheet in sheet units
    const yLo = visibleYLow(ph, c.vh, top, c.zoom);
    const yHi = visibleYHigh(ph, top, c.zoom);
    const [kx0, kx1] = visibleColumns(s.left, c.vw, c.zoom, pw, zx, step);
    const ky0 = firstLine(yLo, zy, step), ky1 = lastLine(yHi, zy, step);
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    if (c.gridStyle === "linien") {
      // first the fine grid without the main lines, then those in their colour (no double opacity)
      for (const lvl of [false, true]) {
        if (lvl && !major) continue;
        const st = lvl ? g.major : g.fine;
        ctx.strokeStyle = st.line;
        ctx.lineWidth = st.width;
        ctx.beginPath();
        for (let kx = kx0; kx <= kx1; kx++) {
          if (isMajor(kx) !== lvl) continue;
          const x = strokeCenter(sx(zx + kx * step), st.width, c.dpr);
          ctx.moveTo(x, sy(yHi));
          ctx.lineTo(x, sy(yLo));
        }
        for (let ky = ky0; ky <= ky1; ky++) {
          if (isMajor(ky) !== lvl) continue;
          const y = strokeCenter(sy(zy + ky * step), st.width, c.dpr);
          ctx.moveTo(sx(0), y);
          ctx.lineTo(sx(pw), y);
        }
        ctx.stroke();
      }
    } else {
      const cross = c.gridStyle === "kreuze";
      const pitch = step * c.zoom;
      const nx = kx1 - kx0 + 1, ny = ky1 - ky0 + 1;
      const tile = gridTileSize(pitch, c.dpr, every, nx * ny);
      const pattern = tile && gridPattern(ctx, tile.size, tile.period, cross, g.fine.dot, g.major.dot, c.dpr);
      if (tile && pattern) {
        const scale = tile.span / tile.size;
        pattern.setTransform(new DOMMatrix([scale, 0, 0, scale, sx(zx), sy(zy)]));
        ctx.imageSmoothingEnabled = true;
        ctx.fillStyle = pattern;
        ctx.fillRect(sx(zx + kx0 * step) - pitch / 2, sy(zy + ky1 * step) - pitch / 2, nx * pitch, ny * pitch);
      } else for (const lvl of [false, true]) {
        if (lvl && !major) continue;
        ctx.fillStyle = lvl ? g.major.dot : g.fine.dot;
        // main dot: crossing of two main lines, a bit bigger
        const arm = lvl ? 4.5 : 3;
        const dot = lvl ? 2.5 : 1.5;
        for (let ky = ky0; ky <= ky1; ky++) {
          const y = sy(zy + ky * step);
          const my = isMajor(ky);
          if (lvl && !my) continue;
          for (let kx = kx0; kx <= kx1; kx++) {
            if ((my && isMajor(kx)) !== lvl) continue;
            const x = sx(zx + kx * step);
            if (cross) {
              ctx.fillRect(x - arm, y - 0.5, 2 * arm, 1);
              ctx.fillRect(x - 0.5, y - arm, 1, 2 * arm);
            } else ctx.fillRect(x - dot / 2, y - dot / 2, dot, dot);
          }
        }
      }
    }
    // zero point: axes (lines) and mark
    const ax = insideEdge(zx, pw);
    const ay = insideEdge(zy, ph);
    if (c.gridStyle === "linien") {
      ctx.strokeStyle = c.theme.axes.color;
      ctx.lineWidth = c.theme.axes.width;
      ctx.beginPath();
      if (ax) {
        const x = strokeCenter(sx(zx), c.theme.axes.width, c.dpr);
        ctx.moveTo(x, sy(yHi));
        ctx.lineTo(x, sy(yLo));
      }
      if (ay && zy >= yLo && zy <= yHi) {
        const y = strokeCenter(sy(zy), c.theme.axes.width, c.dpr);
        ctx.moveTo(sx(0), y);
        ctx.lineTo(sx(pw), y);
      }
      ctx.stroke();
    }
    if (ax && ay && zy >= yLo && zy <= yHi) {
      const x = strokeCenter(sx(zx), 1, c.dpr), y = strokeCenter(sy(zy), 1, c.dpr);
      ctx.strokeStyle = c.theme.accent;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(x - 6, y);
      ctx.lineTo(x + 6, y);
      ctx.moveTo(x, y - 6);
      ctx.lineTo(x, y + 6);
      ctx.stroke();
    }
  }
}

/**
 * Grid at the pointer: when the grid (F7) is off, drawing tools show a patch of 5 x 5 grid dots around the snap point, fading
 * out towards the edge. You see where it snaps without the whole grid. The patch is a pure function of the snap point (no gliding).
 */
export function drawLocalGrid(c: SheetController, paint: Paint) {
  if (!c.localGrid || c.showGrid || c.tool === "select" || !c.snapPt || c.overlayPage < 0 || c.altDown) return;
  const sp = c.snapPt;
  const p = c.pages.find((q) => q.info.num === c.overlayPage);
  if (!p?.data) return;
  const step = gridStepFor(c.gridStep, p.data.grid, c.zoom);
  const [zx, zy] = p.data.zero;
  const ctx = c.octx;
  paint(c.overlayPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    const kx = Math.round((sp[0] - zx) / step), ky = Math.round((sp[1] - zy) / step);
    const sx = cam.ox + sp[0] * cam.zoom, sy = cam.oy + (cam.paperH - sp[1]) * cam.zoom;
    const reach = localGridReach(step, cam.zoom);
    ctx.fillStyle = c.theme.grid.major.dot;
    for (let i = -2; i <= 2; i++) {
      for (let j = -2; j <= 2; j++) {
        const x = cam.ox + (zx + (kx + i) * step) * cam.zoom;
        const y = cam.oy + (cam.paperH - (zy + (ky + j) * step)) * cam.zoom;
        const a = localDotAlpha(Math.hypot(x - sx, y - sy), reach);
        if (a === 0) continue;
        ctx.globalAlpha = a;
        ctx.fillRect(Math.round(x) - 1, Math.round(y) - 1, 2, 2);
      }
    }
    ctx.globalAlpha = 1;
  });
}
