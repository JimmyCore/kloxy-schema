// Simulation layer of the overlay: colours the sheets by voltage, shows the state of devices and short circuits.

import type { SheetController } from "./controller";
import { pageVisible } from "./layerLogic";
import { drawItems } from "./render";
import type { Paint } from "./overlayPaint";
import type { Slot } from "./types";

/** Schema switched on: wires in the colour of their voltage (dead = grey), devices live, actuated, tripped. */
export function drawSim(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.octx;
  if (c.sim.active) {
    for (const s of slots) {
      const top = s.top - c.scrollY;
      if (!pageVisible(top, s.h, c.vh)) continue;
      const pg = c.pages.find((q) => q.info.num === s.num);
      const e = pg?.data ? c.sim.entry(s.num, pg.data) : null;
      if (!e) continue;
      paint(s.num, (_items, cam) => {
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
        const shorts = c.sim.shorts.get(s.num);
        if (shorts?.size) {
          ctx.strokeStyle = "#e5252a";
          ctx.lineWidth = 2.5;
          ctx.setLineDash([6, 4]);
          ctx.lineCap = "butt";
          ctx.beginPath();
          for (const it of pg!.data!.items) {
            if (it.k !== 0 || it.pts.length < 4 || !shorts.has(it.obj)) continue;
            const q = it.pts;
            ctx.moveTo(cam.ox + q[0] * cam.zoom, cam.oy + (cam.paperH - q[1]) * cam.zoom);
            for (let i = 2; i < q.length; i += 2) ctx.lineTo(cam.ox + q[i] * cam.zoom, cam.oy + (cam.paperH - q[i + 1]) * cam.zoom);
          }
          ctx.stroke();
          ctx.setLineDash([]);
        }
      });
    }
  }
}

