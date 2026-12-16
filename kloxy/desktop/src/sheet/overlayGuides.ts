// Guide layers of the overlay while drawing: the wire preview, tracking lines and alignment guides.

import type { SheetController } from "./controller";
import { trackEnd, trackLength } from "./overlayLogic";
import { glowOff, glowOn, type Paint } from "./overlayPaint";

/** Wire preview (the pieces the next click would draw). */
export function drawWirePreview(c: SheetController, paint: Paint, pvTint: string) {
  const ctx = c.octx;
  if (c.preview.length && c.overlayPage >= 0) {
    paint(c.overlayPage, (_items, cam) => {
      // The live preview consists solely of straight segments. Batch them without allocating drawing items.
      const scale = cam.dpr * cam.zoom;
      ctx.setTransform(scale, 0, 0, -scale, cam.dpr * cam.ox, cam.dpr * (cam.oy + cam.paperH * cam.zoom));
      ctx.strokeStyle = pvTint;
      ctx.lineWidth = Math.max(1, 1.5 / cam.zoom);
      ctx.lineCap = "butt";
      ctx.setLineDash([]);
      ctx.beginPath();
      for (const [x0, y0, x1, y1] of c.preview) {
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
      }
      glowOn(c, pvTint);
      ctx.stroke();
      glowOff(c);
    });
  }
}

/** Tracking lines from the acquired points, extended beyond the pointer. */
export function drawTracks(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.tracks.length && c.overlayPage >= 0 && c.tool !== "select") {
    paint(c.overlayPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.track.color;
      ctx.lineWidth = c.theme.track.width;
      ctx.setLineDash(c.theme.track.dash);
      glowOn(c, c.theme.track.color);
      ctx.beginPath();
      for (const t of c.tracks) {
        // extend the track from its source beyond the pointer
        const [x0, y0, x1, y1] = t;
        const L = trackLength(x0, y0, x1, y1);
        const ex = trackEnd(x0, x1, L, 40);
        const ey = trackEnd(y0, y1, L, 40);
        ctx.moveTo(cam.ox + x0 * cam.zoom, cam.oy + (cam.paperH - y0) * cam.zoom);
        ctx.lineTo(cam.ox + ex * cam.zoom, cam.oy + (cam.paperH - ey) * cam.zoom);
      }
      ctx.stroke();
      ctx.setLineDash([]);
      glowOff(c);
    });
  }
}

/** Guides while placing and moving: same height or alignment as a pin of another device, path middle. Immediate and without fading (they belong to the position, not to a label); a small cross at both ends. */
export function drawGuides(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.guides.length && c.overlayPage >= 0) {
    paint(c.overlayPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.snap;
      ctx.lineWidth = 1;
      ctx.setLineDash([5, 3]);
      ctx.beginPath();
      for (const g of c.guides) {
        ctx.moveTo(Math.round(cam.ox + g[0] * cam.zoom) + 0.5, Math.round(cam.oy + (cam.paperH - g[1]) * cam.zoom) + 0.5);
        ctx.lineTo(Math.round(cam.ox + g[2] * cam.zoom) + 0.5, Math.round(cam.oy + (cam.paperH - g[3]) * cam.zoom) + 0.5);
      }
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.beginPath();
      for (const g of c.guides) {
        for (const [x, y] of [[g[0], g[1]], [g[2], g[3]]]) {
          const sx = cam.ox + x * cam.zoom;
          const sy = cam.oy + (cam.paperH - y) * cam.zoom;
          ctx.moveTo(sx - 3.5, sy - 3.5);
          ctx.lineTo(sx + 3.5, sy + 3.5);
          ctx.moveTo(sx - 3.5, sy + 3.5);
          ctx.lineTo(sx + 3.5, sy - 3.5);
        }
      }
      ctx.stroke();
    });
  }
}
