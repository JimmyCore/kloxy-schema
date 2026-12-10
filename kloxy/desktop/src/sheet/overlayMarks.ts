// Pointer-related marks of the overlay: acquired tracking points, the marks of the wire preview and the pins or wire ends
// under the pointer.

import type { SheetController } from "./controller";
import { junctionRadius } from "./layerLogic";
import type { Paint } from "./overlayPaint";

/** Acquired tracking points: a small cross while the tool runs (tracks run from there to the pointer). */
export function drawAcquired(c: SheetController, paint: Paint) {
  if (!c.acquired.length || c.overlayPage < 0 || c.tool === "select") return;
  const ctx = c.octx;
  paint(c.overlayPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.strokeStyle = c.theme.track.color;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const [x0, y0] of c.acquired) {
      const x = Math.round(cam.ox + x0 * cam.zoom) + 0.5, y = Math.round(cam.oy + (cam.paperH - y0) * cam.zoom) + 0.5;
      ctx.moveTo(x - 4, y - 4);
      ctx.lineTo(x + 4, y + 4);
      ctx.moveTo(x + 4, y - 4);
      ctx.lineTo(x - 4, y + 4);
    }
    ctx.stroke();
  });
}

/**
 * Marks of the wire preview (from the core, same rule as drawing): dot = a junction is set, double ring = the wire ends here
 * at a pin, ring = start of the running wire, arc = crosses another without connection. No smoothing.
 */
export function drawLineMarks(c: SheetController, paint: Paint) {
  if (!c.lineMarks.length || c.overlayPage < 0 || c.tool !== "line") return;
  const ctx = c.octx;
  paint(c.overlayPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.setLineDash([]);
    for (const m of c.lineMarks) {
      const x = cam.ox + m.p[0] * cam.zoom;
      const y = cam.oy + (cam.paperH - m.p[1]) * cam.zoom;
      ctx.beginPath();
      switch (m.kind) {
        case "dot":
          ctx.fillStyle = c.theme.preview;
          ctx.arc(x, y, junctionRadius(cam.zoom), 0, Math.PI * 2);
          ctx.fill();
          break;
        case "start":
          ctx.strokeStyle = c.theme.preview;
          ctx.lineWidth = 1.2;
          ctx.arc(x, y, 6, 0, Math.PI * 2);
          ctx.stroke();
          break;
        case "end":
          ctx.strokeStyle = c.theme.snap;
          ctx.lineWidth = 1.5;
          ctx.arc(x, y, 5, 0, Math.PI * 2);
          ctx.moveTo(x + 8.5, y);
          ctx.arc(x, y, 8.5, 0, Math.PI * 2);
          ctx.stroke();
          break;
        case "cross":
          // the spot under the arc is covered: the other wire runs underneath
          ctx.fillStyle = c.look.paper;
          ctx.arc(x, y, 4.2, 0, Math.PI * 2);
          ctx.fill();
          ctx.beginPath();
          ctx.strokeStyle = c.theme.preview;
          ctx.lineWidth = 1.4;
          ctx.arc(x, y, 4.2, Math.PI, 0);
          ctx.stroke();
          break;
        default:
          break;
      }
    }
  });
}

/**
 * Hover in the select tool: ends of the wire and pins of the device. Open (free) ones in the accent colour, occupied
 * (connected) ones green, like the connection points of the sheet. `alpha` is the opacity of the hover.
 */
export function drawHoverMarks(c: SheetController, paint: Paint, alpha: number) {
  // wire tool: pins of the device near the pointer (no outline, so no fading in: immediate and full)
  if (c.tool === "line" && c.hoverMarks.length && c.hoverPage >= 0 && !c.sim.active) alpha = 1;
  else if (!c.hoverMarks.length || c.hoverPage < 0 || c.tool !== "select" || c.sim.active || alpha < 0.02) return;
  const ctx = c.octx;
  paint(c.hoverPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.setLineDash([]);
    ctx.globalAlpha = alpha;
    for (const m of c.hoverMarks) {
      const x = cam.ox + m.p[0] * cam.zoom;
      const y = cam.oy + (cam.paperH - m.p[1]) * cam.zoom;
      const open = m.kind === "end_open" || m.kind === "pin_open";
      ctx.beginPath();
      if (m.kind === "end_open" || m.kind === "end_joined") {
        // wire end: ring (open: accent, connected: green)
        ctx.lineWidth = 1.6;
        ctx.strokeStyle = open ? c.theme.accent : c.theme.ai;
        ctx.arc(x, y, 5, 0, Math.PI * 2);
        ctx.stroke();
      } else {
        // device pin: filled dot with an edge in paper colour
        ctx.lineWidth = 1.2;
        ctx.strokeStyle = c.look.paper;
        ctx.fillStyle = open ? c.theme.accent : c.theme.ai;
        ctx.arc(x, y, 3.8, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      }
    }
    ctx.globalAlpha = 1;
  });
}

