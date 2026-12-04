// Geometrie der Symbolzeichnung: Rasterung, Umfassungsrechteck, Treffer, Verschieben und Griffe. Koordinaten in pt, y nach oben.

import type { DrawShape } from "../../../ipc_catalog";
import { cloneShape } from "./doc";

export const GRID = 2.5;
/** Seitenlänge der Griffe in Bildpunkten */
export const Handle = 6;

export type P = [number, number];

export const snapV = (v: number, on: boolean) => (on ? Math.round(v / GRID) * GRID : Math.round(v * 10) / 10);
const round2 = (v: number) => Math.round(v * 100) / 100;
export const fmt = (n: number) => String(round2(n)).replace(".", ",");
export const toNum = (s: string): number | null => {
  const t = s.trim().replace(",", ".");
  if (!t) return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
};

const KIND_LABEL: Record<string, string> = { line: "Linie", rect: "Rechteck", oval: "Oval", text: "Text", other: "Form" };
const OTHER_LABEL: Record<string, string> = { Arc: "Bogen", Poly: "Vieleck", CPath: "Kurve", RRect: "Abgerundetes Rechteck", Point: "Punkt" };
export const shapeLabel = (s: DrawShape) => (s.kind === "other" ? OTHER_LABEL[s.other] ?? "Form" : KIND_LABEL[s.kind] ?? s.kind);

/** Umfassendes Rechteck [x0, y0, x1, y1]; null: die Form hat keine Lage (Änderungszeilen ohne Befehl). */
export function bboxOf(s: DrawShape): [number, number, number, number] | null {
  const n = s.nums;
  if (s.kind === "line" && n.length >= 4) return [Math.min(n[0], n[2]), Math.min(n[1], n[3]), Math.max(n[0], n[2]), Math.max(n[1], n[3])];
  if ((s.kind === "rect" || s.kind === "oval" || s.kind === "text") && n.length >= 4) return [Math.min(n[0], n[0] + n[2]), Math.min(n[1], n[1] + n[3]), Math.max(n[0], n[0] + n[2]), Math.max(n[1], n[1] + n[3])];
  if (s.kind === "other" && s.pts.length) {
    const xs = s.pts.map((p) => p[0]);
    const ys = s.pts.map((p) => p[1]);
    return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
  }
  return null;
}

function distSeg(p: P, a: P, b: P): number {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const l2 = dx * dx + dy * dy;
  const t = l2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2));
  return Math.hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dy));
}

function inPoly(p: P, pts: P[]): boolean {
  let inside = false;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    if (pts[i][1] > p[1] !== pts[j][1] > p[1] && p[0] < ((pts[j][0] - pts[i][0]) * (p[1] - pts[i][1])) / (pts[j][1] - pts[i][1]) + pts[i][0]) inside = !inside;
  }
  return inside;
}

export function hitShape(s: DrawShape, p: P, tol: number): boolean {
  const b = bboxOf(s);
  if (!b) return false;
  const n = s.nums;
  switch (s.kind) {
    case "line":
      return distSeg(p, [n[0], n[1]], [n[2], n[3]]) <= tol;
    case "rect": {
      if (p[0] < b[0] - tol || p[0] > b[2] + tol || p[1] < b[1] - tol || p[1] > b[3] + tol) return false;
      return s.filled || Math.abs(p[0] - b[0]) <= tol || Math.abs(p[0] - b[2]) <= tol || Math.abs(p[1] - b[1]) <= tol || Math.abs(p[1] - b[3]) <= tol;
    }
    case "oval": {
      const rx = Math.max((b[2] - b[0]) / 2, 0.5);
      const ry = Math.max((b[3] - b[1]) / 2, 0.5);
      const d = Math.hypot((p[0] - (b[0] + b[2]) / 2) / rx, (p[1] - (b[1] + b[3]) / 2) / ry);
      return s.filled ? d <= 1 + tol / Math.min(rx, ry) : Math.abs(d - 1) * Math.min(rx, ry) <= tol;
    }
    case "text":
      return p[0] >= b[0] - tol && p[0] <= b[2] + tol && p[1] >= b[1] - tol && p[1] <= b[3] + tol;
    default: {
      const pts = s.pts as P[];
      if (pts.length === 0) return false;
      if (s.filled && s.closed && pts.length > 2 && inPoly(p, pts)) return true;
      for (let i = 0; i + 1 < pts.length; i++) if (distSeg(p, pts[i], pts[i + 1]) <= tol) return true;
      return s.closed && pts.length > 2 ? distSeg(p, pts[pts.length - 1], pts[0]) <= tol : pts.length === 1 && Math.hypot(p[0] - pts[0][0], p[1] - pts[0][1]) <= tol;
    }
  }
}

/** Form um (dx, dy) verschoben. */
export function moveShape(s: DrawShape, dx: number, dy: number): DrawShape {
  const o = cloneShape(s);
  if (o.kind === "line" && o.nums.length >= 4) {
    o.nums = [s.nums[0] + dx, s.nums[1] + dy, s.nums[2] + dx, s.nums[3] + dy];
  } else if (o.kind === "other") {
    o.pts = s.pts.map((p) => [p[0] + dx, p[1] + dy] as [number, number]);
    o.dx = s.dx + dx;
    o.dy = s.dy + dy;
  } else if (o.nums.length >= 4) {
    o.nums = [s.nums[0] + dx, s.nums[1] + dy, s.nums[2], s.nums[3]];
  }
  return o;
}

/** Bezugspunkt einer Form, der beim Verschieben aufs Raster fällt. */
export function anchorOf(s: DrawShape): P {
  const b = bboxOf(s);
  return s.kind === "line" ? [s.nums[0], s.nums[1]] : b ? [b[0], b[1]] : [0, 0];
}

/** Griffpunkte einer gewählten Form (Weltkoordinaten): Linie zwei Enden, Rechteck und Oval vier Ecken. */
export function handlesOf(s: DrawShape): P[] {
  const n = s.nums;
  if (s.kind === "line" && n.length >= 4) return [[n[0], n[1]], [n[2], n[3]]];
  if ((s.kind === "rect" || s.kind === "oval") && n.length >= 4) {
    const [x0, y0, x1, y1] = bboxOf(s)!;
    return [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
  }
  return [];
}

/** Griff `h` auf `p` ziehen. */
export function dragHandle(s: DrawShape, h: number, p: P): DrawShape {
  const o = cloneShape(s);
  if (s.kind === "line") {
    o.nums = h === 0 ? [p[0], p[1], s.nums[2], s.nums[3]] : [s.nums[0], s.nums[1], p[0], p[1]];
  } else {
    const hs = handlesOf(s);
    const fix = hs[(h + 2) % 4];
    o.nums = [Math.min(fix[0], p[0]), Math.min(fix[1], p[1]), Math.abs(p[0] - fix[0]), Math.abs(p[1] - fix[1])];
  }
  return o;
}

let measureCtx: CanvasRenderingContext2D | null = null;
/** Breite und Höhe der Textbox eines Textes (wie der Kern: Breite der Zeichen + 2, Höhe = Zeilen × Grösse). */
export function textBox(text: string, size: number): [number, number] {
  measureCtx ??= document.createElement("canvas").getContext("2d");
  const lines = text.split("\n");
  let w = 0;
  if (measureCtx) {
    measureCtx.font = "100px Arial";
    w = Math.max(...lines.map((l) => (measureCtx!.measureText(l).width / 100) * size));
  } else {
    w = Math.max(...lines.map((l) => l.length * size * 0.5));
  }
  return [Math.ceil(w) + 2, Math.ceil(size * lines.length)];
}

export const baseShape = (kind: DrawShape["kind"], nums: number[]): DrawShape => ({ src: null, kind, other: "", nums, text: "", size: 0, width: 1, dashed: false, filled: false, pts: [], closed: false, dx: 0, dy: 0 });
