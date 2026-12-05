// Zeichnen der Symbolfläche: Raster, Formen, Anschlüsse, Textfelder, Griffe.

import type { DrawField, DrawShape, Pin } from "../../../ipc_catalog";
import type { Doc } from "./doc";
import { bboxOf, GRID, Handle, handlesOf, pathOf } from "./geom";

export interface View {
  zoom: number;
  ox: number;
  oy: number;
}
export interface Colors {
  paper: string;
  ink: string;
  muted: string;
  line: string;
  strong: string;
  select: string;
  selectSoft: string;
  accent: string;
}

export const readColors = (): Colors => {
  const cs = getComputedStyle(document.documentElement);
  const v = (n: string, d: string) => cs.getPropertyValue(n).trim() || d;
  return { paper: v("--paper", "#fff"), ink: v("--paper-ink", "#111"), muted: v("--ink-muted", "#666"), line: v("--line", "#ddd"), strong: v("--line-strong", "#888"), select: v("--select", "#0b62d6"), selectSoft: v("--select-soft", "#e2ecfb"), accent: v("--accent", "#ec5b13") };
};

export const sx = (v: View, x: number) => v.ox + x * v.zoom;
export const sy = (v: View, y: number) => v.oy - y * v.zoom;

function pathShape(ctx: CanvasRenderingContext2D, v: View, s: DrawShape) {
  const n = s.nums;
  ctx.beginPath();
  if (s.kind === "line" && n.length >= 4) {
    ctx.moveTo(sx(v, n[0]), sy(v, n[1]));
    ctx.lineTo(sx(v, n[2]), sy(v, n[3]));
  } else if (s.kind === "rect" && n.length >= 4) {
    ctx.rect(sx(v, n[0]), sy(v, n[1] + n[3]), n[2] * v.zoom, n[3] * v.zoom);
  } else if (s.kind === "oval" && n.length >= 4) {
    ctx.ellipse(sx(v, n[0] + n[2] / 2), sy(v, n[1] + n[3] / 2), Math.abs((n[2] * v.zoom) / 2), Math.abs((n[3] * v.zoom) / 2), 0, 0, Math.PI * 2);
  } else {
    const pts = pathOf(s);
    if (!pts.length) return;
    pts.forEach((p, i) => (i ? ctx.lineTo(sx(v, p[0]), sy(v, p[1])) : ctx.moveTo(sx(v, p[0]), sy(v, p[1]))));
    if (pts.length === 1) ctx.lineTo(sx(v, pts[0][0]) + 0.01, sy(v, pts[0][1]));
    if (s.closed && s.kind !== "arc") ctx.closePath();
  }
}

export function drawShape(ctx: CanvasRenderingContext2D, v: View, s: DrawShape, color: string) {
  if (s.kind === "text") {
    const n = s.nums;
    if (n.length < 4) return;
    ctx.fillStyle = color;
    ctx.font = `${Math.max(3, s.size * v.zoom)}px Arial`;
    ctx.textBaseline = "top";
    s.text.split("\n").forEach((l, i) => ctx.fillText(l, sx(v, n[0]), sy(v, n[1] + n[3]) + i * s.size * v.zoom));
    return;
  }
  pathShape(ctx, v, s);
  if (s.filled && s.kind !== "line" && s.kind !== "arc" && (s.kind !== "poly" || s.closed)) {
    ctx.fillStyle = color;
    ctx.fill();
  }
  ctx.strokeStyle = color;
  ctx.lineWidth = Math.min(3.5, Math.max(1, s.width * v.zoom));
  ctx.setLineDash(s.dashed ? [5 * v.zoom * 0.6, 3 * v.zoom * 0.6] : []);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.stroke();
  ctx.setLineDash([]);
}

export function drawGrid(ctx: CanvasRenderingContext2D, v: View, w: number, h: number, c: Colors) {
  const x0 = (0 - v.ox) / v.zoom;
  const x1 = (w - v.ox) / v.zoom;
  const y1 = v.oy / v.zoom;
  const y0 = (v.oy - h) / v.zoom;
  // feines Raster nur, wenn es nicht zur Fläche verschwimmt
  const step = v.zoom * GRID >= 7 ? GRID : v.zoom * 10 >= 7 ? 10 : 50;
  ctx.lineWidth = 1;
  ctx.setLineDash([]);
  ctx.strokeStyle = c.line;
  ctx.beginPath();
  for (let gx = Math.ceil(x0 / step) * step; gx <= x1; gx += step) {
    const px = Math.round(sx(v, gx)) + 0.5;
    ctx.moveTo(px, 0);
    ctx.lineTo(px, h);
  }
  for (let gy = Math.ceil(y0 / step) * step; gy <= y1; gy += step) {
    const py = Math.round(sy(v, gy)) + 0.5;
    ctx.moveTo(0, py);
    ctx.lineTo(w, py);
  }
  ctx.globalAlpha = step === GRID ? 0.5 : 1;
  ctx.stroke();
  ctx.globalAlpha = 1;
  // Achsen durch den Einfügepunkt
  ctx.strokeStyle = c.strong;
  ctx.beginPath();
  const ox = Math.round(sx(v, 0)) + 0.5;
  const oy = Math.round(sy(v, 0)) + 0.5;
  ctx.moveTo(ox, 0);
  ctx.lineTo(ox, h);
  ctx.moveTo(0, oy);
  ctx.lineTo(w, oy);
  ctx.stroke();
}

export function drawPin(ctx: CanvasRenderingContext2D, v: View, p: Pin, color: string, selected: boolean) {
  const x = sx(v, p.x);
  const y = sy(v, p.y);
  const r = selected ? 5 : 4;
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = selected ? 2 : 1.5;
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.moveTo(x - r - 3, y);
  ctx.lineTo(x + r + 3, y);
  ctx.moveTo(x, y - r - 3);
  ctx.lineTo(x, y + r + 3);
  ctx.stroke();
  if (p.name) {
    ctx.font = "11px Arial";
    ctx.textBaseline = "alphabetic";
    ctx.fillText(p.name, x + r + 4, y - r - 1);
  }
}

export function drawField(ctx: CanvasRenderingContext2D, v: View, f: DrawField, c: Colors, selected = false) {
  const [x, y, w, h] = f.rect;
  ctx.strokeStyle = selected ? c.select : c.strong;
  ctx.fillStyle = selected ? c.select : c.muted;
  ctx.lineWidth = selected ? 1.5 : 1;
  ctx.setLineDash([3, 3]);
  ctx.strokeRect(Math.round(sx(v, x)) + 0.5, Math.round(sy(v, y + h)) + 0.5, w * v.zoom, h * v.zoom);
  ctx.setLineDash([]);
  const label = f.sample || FIELD_LABEL[f.kind] || f.kind;
  ctx.font = `${Math.max(8, Math.min(11, f.size * v.zoom * 0.8))}px Arial`;
  ctx.textBaseline = "middle";
  ctx.textAlign = "left";
  ctx.save();
  ctx.beginPath();
  ctx.rect(sx(v, x), sy(v, y + h), w * v.zoom, h * v.zoom);
  ctx.clip();
  ctx.fillText(label, sx(v, x) + 3, sy(v, y + h / 2));
  ctx.restore();
}

export const FIELD_LABEL: Record<string, string> = { sKen: "BMK", sTx1: "Text 1", sBez: "Bezeichnung", sTyp: "Typ", sTx2: "Text 2", sTx3: "Text 3", sTx4: "Text 4", sBem: "Bemerkung", sOrt: "Ort", sLge: "Lage" };

export function drawHandles(ctx: CanvasRenderingContext2D, v: View, s: DrawShape, c: Colors) {
  const b = bboxOf(s);
  if (!b) return;
  // Auswahlrahmen
  ctx.strokeStyle = c.select;
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 3]);
  const x = sx(v, b[0]) - 3;
  const y = sy(v, b[3]) - 3;
  ctx.strokeRect(Math.round(x) + 0.5, Math.round(y) + 0.5, (b[2] - b[0]) * v.zoom + 6, (b[3] - b[1]) * v.zoom + 6);
  ctx.setLineDash([]);
  for (const h of handlesOf(s)) {
    ctx.fillStyle = c.paper;
    ctx.strokeStyle = c.select;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.rect(sx(v, h[0]) - Handle / 2, sy(v, h[1]) - Handle / 2, Handle, Handle);
    ctx.fill();
    ctx.stroke();
  }
}

export function boundsOf(doc: Doc, frame: [number, number, number, number] | null, fields: DrawField[]): [number, number, number, number] {
  let b: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
  const add = (x0: number, y0: number, x1: number, y1: number) => (b = [Math.min(b[0], x0), Math.min(b[1], y0), Math.max(b[2], x1), Math.max(b[3], y1)]);
  for (const s of doc.shapes) {
    const sb = bboxOf(s);
    if (sb) add(...sb);
  }
  for (const p of doc.pins) add(p.x - 3, p.y - 3, p.x + 3, p.y + 3);
  for (const f of fields) add(f.rect[0], f.rect[1], f.rect[0] + f.rect[2], f.rect[1] + f.rect[3]);
  if (frame && frame[2] > 0 && frame[3] > 0) add(frame[0], frame[1], frame[0] + frame[2], frame[1] + frame[3]);
  // leere Zeichnung: Platz für ein übliches Symbol (rund 60 × 40 pt) um den Einfügepunkt
  if (b[0] === Infinity) b = [-30, -40, 30, 10];
  add(0, 0, 0, 0);
  if (b[2] - b[0] < 20) b = [b[0] - 10, b[1], b[2] + 10, b[3]];
  if (b[3] - b[1] < 20) b = [b[0], b[1] - 10, b[2], b[3] + 10];
  return b;
}
