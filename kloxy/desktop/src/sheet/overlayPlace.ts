// Previews of the placing tools in the overlay: the plan of the symbol tool, the ghost images of symbols, feeders, terminals
// and typicals, and the connection proposals.

import type { PlacePlan } from "../ipc";
import type { SheetController } from "./controller";
import { drawItems, type Cam } from "./render";
import { glowOff, glowOn, type Paint } from "./overlayPaint";

/**
 * Connection proposals (dashed, green) with a dot at the target; `links` in sheet units. `faint`: only a preview (the
 * floating symbol, not acceptable yet): thin, finely dashed, without dots, so that it differs clearly from the proposals
 * that Enter takes.
 */
export function drawAutoLinks(c: SheetController, cam: Cam, links: [number, number, number, number][], faint = false) {
  const ctx = c.octx;
  ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
  ctx.strokeStyle = c.theme.ai;
  ctx.fillStyle = c.theme.ai;
  ctx.lineWidth = faint ? 1 : 1.5;
  ctx.setLineDash(faint ? [2, 3] : [6, 4]);
  ctx.beginPath();
  for (const [x0, y0, x1, y1] of links) {
    ctx.moveTo(cam.ox + x0 * cam.zoom, cam.oy + (cam.paperH - y0) * cam.zoom);
    ctx.lineTo(cam.ox + x1 * cam.zoom, cam.oy + (cam.paperH - y1) * cam.zoom);
  }
  ctx.stroke();
  ctx.setLineDash([]);
  if (faint) return;
  for (const l of links) {
    ctx.beginPath();
    ctx.arc(cam.ox + l[2] * cam.zoom, cam.oy + (cam.paperH - l[3]) * cam.zoom, 3, 0, Math.PI * 2);
    ctx.fill();
  }
}

/**
 * Plan of the symbol tool: the wires that are cut into glow in the selection colour, the gap between them is covered, the
 * shadow image is in the real colours of the symbol (60 % opacity), the pins are circles (green: gets connected, orange:
 * stays open) and the connection proposals are dashed as soon as the pointer rests. All without smoothing.
 */
function drawPlacePlan(c: SheetController, plan: PlacePlan, paint: Paint) {
  const ctx = c.octx;
  paint(c.overlayPage, (_items, cam) => {
    const X = (x: number) => cam.ox + x * cam.zoom;
    const Y = (y: number) => cam.oy + (cam.paperH - y) * cam.zoom;
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.lineCap = "butt";
    // wires that are cut into: the remaining pieces glow, the gap is covered (the device will stand there)
    if (plan.wires.length) {
      glowOn(c, c.theme.sel);
      ctx.strokeStyle = c.theme.sel;
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      plan.wires.forEach((w, i) => {
        const g = plan.gaps[i];
        if (!g) return;
        ctx.moveTo(X(w[0]), Y(w[1]));
        ctx.lineTo(X(g[0]), Y(g[1]));
        ctx.moveTo(X(g[2]), Y(g[3]));
        ctx.lineTo(X(w[2]), Y(w[3]));
      });
      ctx.stroke();
      glowOff(c);
      ctx.strokeStyle = c.look.paper;
      ctx.lineWidth = 4;
      ctx.beginPath();
      for (const g of plan.gaps) {
        ctx.moveTo(X(g[0]), Y(g[1]));
        ctx.lineTo(X(g[2]), Y(g[3]));
      }
      ctx.stroke();
    }
    // shadow image in the real colours; when it reaches over the page, in the warning colour (the click would be rejected)
    const ghost = c.placeGhostItems();
    if (ghost) {
      ctx.globalAlpha = c.offSheet ? 0.9 : 0.6;
      drawItems(ctx, ghost, cam, c.offSheet ? { offset: plan.at, tint: c.theme.danger } : { offset: plan.at, map: c.look.map });
      ctx.globalAlpha = 1;
      ctx.setLineDash([]);
    }
    // pins: green = gets connected, orange = stays open
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.lineWidth = 1.2;
    ctx.strokeStyle = c.look.paper;
    for (const p of plan.pins) {
      ctx.fillStyle = p.connected ? c.theme.ai : c.theme.accent;
      ctx.beginPath();
      ctx.arc(X(p.p[0]), Y(p.p[1]), 3.6, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    }
    if (plan.auto.length) drawAutoLinks(c, cam, plan.auto, true);
  });
}

/**
 * Symbol tool: the plan of the click (wire glows, gap, shadow image in real colours, pins, connection proposals); the other
 * placing tools show the ghost image of their object. `typical`: the core delivers the draw list around the middle.
 */
export function drawPlaceTool(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  const placing = c.tool === "place" && !!c.placePlan && c.overlayPage >= 0;
  if (placing && c.placePlan) drawPlacePlan(c, c.placePlan, paint);
  if (!placing && (c.tool === "place" || c.tool === "feeder" || c.tool === "terminal" || c.tool === "typical") && c.ghost && c.snapPt && c.overlayPage >= 0) {
    // feeder: the device stands where the core would put it (band under the terminal line), the terminals as squares;
    // without a plan (does not fit on the sheet) there is no shadow image
    const fp = c.tool === "feeder" ? c.feederPlan : null;
    const sp: [number, number] | null = c.tool === "feeder" ? (fp ? fp.device : null) : c.snapPt;
    if (sp) {
      paint(c.overlayPage, (_items, cam) => {
        glowOn(c, c.theme.preview);
        drawItems(ctx, c.ghost!, cam, { tint: c.theme.preview, offset: sp });
        glowOff(c);
        if (fp) {
          ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
          ctx.strokeStyle = c.theme.preview;
          ctx.lineWidth = 1.2;
          const s = Math.max(6, Math.min(16, 10 * cam.zoom));
          for (const t of fp.terms) ctx.strokeRect(Math.round(cam.ox + t[0] * cam.zoom - s / 2) + 0.5, Math.round(cam.oy + (cam.paperH - t[1]) * cam.zoom - s / 2) + 0.5, s, s);
        }
      });
    }
  }
}
