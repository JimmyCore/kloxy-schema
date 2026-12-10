// Paints the drawing surface: paper, grid, text fields, connection points of the symbol, shapes, pins, handles of the
// selected shape and the previews of the shape or polygon that is being drawn.

import type { Doc, Sel } from "./doc";
import { polyPreview, spanShape, withPen, type Pen, type Span } from "./canvasLogic";
import { drawField, drawGrid, drawHandles, drawPin, drawShape, readColors, sx, sy, type View } from "./draw";
import { baseShape, type P } from "./geom";

export interface SurfaceState {
  doc: Doc;
  sel: Sel;
  view: View;
  /** size of the surface in CSS pixels */
  size: [number, number];
  /** connection points of the symbol as loaded (drawn as small diamonds) */
  ports: P[];
  /** shape being dragged out */
  preview: { tool: Span; a: P; b: P } | null;
  /** polygon being drawn */
  poly: { pts: P[]; at: P } | null;
  pen: Pen;
}

export function paintSymbol(c: HTMLCanvasElement, st: SurfaceState) {
  const { doc, sel, view, size, ports, preview, poly, pen } = st;
  const dpr = window.devicePixelRatio || 1;
  c.width = Math.round(size[0] * dpr);
  c.height = Math.round(size[1] * dpr);
  const ctx = c.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const col = readColors();
  ctx.fillStyle = col.paper;
  ctx.fillRect(0, 0, size[0], size[1]);
  drawGrid(ctx, view, size[0], size[1], col);
  doc.fields.forEach((f, i) => drawField(ctx, view, f, col, sel?.t === "field" && sel.i === i));
  ctx.textAlign = "left";
  ctx.fillStyle = col.muted;
  ctx.strokeStyle = col.muted;
  ctx.lineWidth = 1;
  for (const p of ports) {
    const x = sx(view, p[0]);
    const y = sy(view, p[1]);
    ctx.beginPath();
    ctx.moveTo(x, y - 4);
    ctx.lineTo(x + 4, y);
    ctx.lineTo(x, y + 4);
    ctx.lineTo(x - 4, y);
    ctx.closePath();
    ctx.stroke();
  }
  doc.shapes.forEach((s, i) => drawShape(ctx, view, s, sel?.t === "shape" && sel.i === i ? col.select : col.ink));
  doc.pins.forEach((p, i) => drawPin(ctx, view, p, sel?.t === "pin" && sel.i === i ? col.select : col.accent, sel?.t === "pin" && sel.i === i));
  if (sel?.t === "shape" && doc.shapes[sel.i]) drawHandles(ctx, view, doc.shapes[sel.i], col);
  if (preview) {
    const s = spanShape(preview.tool, preview.a, preview.b);
    if (s) drawShape(ctx, view, withPen(s, pen), col.select);
  }
  if (poly) {
    drawShape(ctx, view, polyPreview(poly.pts, poly.at, pen), col.select);
    // first point: a click here closes the polygon
    if (poly.pts.length >= 3) drawHandles(ctx, view, { ...baseShape("poly", []), pts: [poly.pts[0]] }, col);
  }
}
