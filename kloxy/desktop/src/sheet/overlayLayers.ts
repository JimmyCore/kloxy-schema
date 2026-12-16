// Layers of the overlay that are bound to the sheet: path columns, locks, connection points, revision marks and the check
// area. Static marks draw on the base, revision marks and the check area on the overlay. This file is also the entry for the other overlay layers
// (grid, marks at the pointer, simulation, paint helpers).

import { REV_COLORS } from "./checkState";
import { cloudPath } from "./cloud";
import type { SheetController } from "./controller";
import { cloudBump, inFrameSpan, pageVisible, pinRadius } from "./layerLogic";
import type { Paint } from "./overlayPaint";
import type { Slot } from "./types";

export { GRID_MIN_PX, gridDisplayStep } from "./layerLogic";
export { drawGrid, drawLocalGrid } from "./overlayGrid";
export { drawAcquired, drawHoverMarks, drawLineMarks } from "./overlayMarks";
export { glowOff, glowOn, makePaint, type Paint } from "./overlayPaint";
export { drawSim } from "./overlaySim";

/** Path division (setting): the columns of the form as dashed guide lines in the frame. */
export function drawColumns(c: SheetController, slots: Slot[]) {
  const ctx = c.bctx;
  if (c.showPaths) {
    for (const s of slots) {
      const p = c.pages.find((q) => q.info.num === s.num);
      const top = s.top - c.scrollY;
      if (!p?.data || !p.info.columns || !pageVisible(top, s.h, c.vh)) continue;
      const [x0, dx, n] = p.info.columns;
      const [fx, fy, fw, fh] = p.data.frame;
      const ph = p.info.paper[3];
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.columns.color;
      ctx.lineWidth = c.theme.columns.width;
      ctx.setLineDash(c.theme.columns.dash);
      ctx.beginPath();
      for (let k = 0; k <= n; k++) {
        const x = x0 + k * dx;
        if (!inFrameSpan(x, fx, fw)) continue;
        const sxp = Math.round(s.left + x * c.zoom) + 0.5;
        ctx.moveTo(sxp, top + (ph - (fy + fh)) * c.zoom);
        ctx.lineTo(sxp, top + (ph - fy) * c.zoom);
      }
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }
}

/** Locked objects: dashed frame and a small lock at the upper right corner. */
export function drawLocks(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.bctx;
  for (const s of slots) {
    const p = c.pages.find((q) => q.info.num === s.num);
    if (!p?.locks.length || !pageVisible(s.top - c.scrollY, s.h, c.vh)) continue;
    paint(s.num, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.label;
      ctx.fillStyle = c.theme.label;
      ctx.lineWidth = 1;
      for (const b of p.locks) {
        const x0 = cam.ox + b[0] * cam.zoom - 2, x1 = cam.ox + b[2] * cam.zoom + 2;
        const y0 = cam.oy + (cam.paperH - b[3]) * cam.zoom - 2, y1 = cam.oy + (cam.paperH - b[1]) * cam.zoom + 2;
        ctx.setLineDash([3, 3]);
        ctx.strokeRect(x0, y0, x1 - x0, y1 - y0);
        ctx.setLineDash([]);
        // lock: shackle and body
        const gx = x1 - 4, gy = y0 - 3;
        ctx.beginPath();
        ctx.arc(gx, gy - 3, 2.6, Math.PI, 0);
        ctx.stroke();
        ctx.fillRect(gx - 4.5, gy - 3, 9, 6.5);
      }
    });
  }
}

/** Symbols that belong to no device: a "?" at the upper right corner. */
export function drawLoose(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.bctx;
  for (const s of slots) {
    const p = c.pages.find((q) => q.info.num === s.num);
    if (!p?.loose.length || !pageVisible(s.top - c.scrollY, s.h, c.vh)) continue;
    paint(s.num, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.fillStyle = c.theme.accent;
      ctx.font = `700 13px ${c.theme.font}`;
      ctx.textAlign = "left";
      ctx.textBaseline = "bottom";
      for (const b of p.loose) ctx.fillText("?", cam.ox + b[2] * cam.zoom + 2, cam.oy + (cam.paperH - b[3]) * cam.zoom);
    });
  }
}

/** Always show connection points: free orange, occupied green. */
export function drawPins(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.bctx;
  if (c.pinsAlways) {
    for (const s of slots) {
      const p = c.pages.find((q) => q.info.num === s.num);
      if (!p?.pins.length || !pageVisible(s.top - c.scrollY, s.h, c.vh)) continue;
      paint(s.num, (_items, cam) => {
        ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
        const r = pinRadius(cam.zoom);
        for (const d of p.pins) {
          const x = cam.ox + d.pt[0] * cam.zoom, y = cam.oy + (cam.paperH - d.pt[1]) * cam.zoom;
          ctx.fillStyle = d.connected ? c.theme.ai : c.theme.accent;
          ctx.beginPath();
          ctx.arc(x, y, r, 0, Math.PI * 2);
          ctx.fill();
        }
      });
    }
  }
}


/** Changes of the revision: clouds in the colour of their kind (new green, changed orange, moved blue, removed red). */
export function drawRevMarks(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.octx;
  if (c.revMarks.size) {
    for (const s of slots) {
      const list = c.revMarks.get(s.num);
      const top = s.top - c.scrollY;
      if (!list || !pageVisible(top, s.h, c.vh)) continue;
      paint(s.num, (_items, cam) => {
        ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
        ctx.lineWidth = 1.6;
        for (const k of list) {
          const b = (k.new_box ?? k.old_box)!;
          const m = 5;
          const x0 = cam.ox + (b[0] - m) * cam.zoom, x1 = cam.ox + (b[2] + m) * cam.zoom;
          const y0 = cam.oy + (cam.paperH - (b[3] + m)) * cam.zoom, y1 = cam.oy + (cam.paperH - (b[1] - m)) * cam.zoom;
          ctx.strokeStyle = c.theme.rev[k.kind] ?? c.theme.rev["geändert"] ?? REV_COLORS["geändert"];
          ctx.setLineDash(k.new_box ? [] : [5, 3]);
          cloudPath(ctx, x0, y0, x1, y1, cloudBump(x1 - x0, y1 - y0));
          ctx.stroke();
        }
        ctx.setLineDash([]);
      });
    }
  }
}

/** Check area: the frame of the area under review. */
export function drawAreaBox(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.areaBox) {
    const a = c.areaBox;
    paint(a.page, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      const x0 = cam.ox + a.rect[0] * cam.zoom, x1 = cam.ox + a.rect[2] * cam.zoom;
      const y0 = cam.oy + (cam.paperH - a.rect[3]) * cam.zoom, y1 = cam.oy + (cam.paperH - a.rect[1]) * cam.zoom;
      ctx.strokeStyle = c.theme.sel;
      ctx.lineWidth = 1.5;
      ctx.setLineDash([8, 5]);
      ctx.strokeRect(x0, y0, x1 - x0, y1 - y0);
      ctx.setLineDash([]);
    });
  }
}
