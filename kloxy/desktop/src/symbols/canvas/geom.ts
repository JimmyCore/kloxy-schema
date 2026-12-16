// Geometrie der Symbolzeichnung: Rasterung, Umfassungsrechteck, Treffer, Verschieben und Griffe. Koordinaten in pt, y nach oben.

import type { DrawField, DrawShape, Pin } from "../ipcLibrary";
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

const KIND_LABEL: Record<string, string> = { line: "Linie", rect: "Rechteck", oval: "Oval", text: "Text", poly: "Vieleck", arc: "Bogen", other: "Form" };
const OTHER_LABEL: Record<string, string> = { round_rect: "Abgerundetes Rechteck", bezier: "Kurve", spline: "Kurve", dot: "Punkt", component: "Bauteil" };
export const shapeLabel = (s: DrawShape) => (s.kind === "other" ? OTHER_LABEL[s.other] ?? "Form" : s.kind === "oval" && Math.abs(s.nums[2] - s.nums[3]) < 1e-6 ? "Kreis" : KIND_LABEL[s.kind] ?? s.kind);

/** Punkte eines Bogens wie der Kern (`x y b h Anfang Winkel`, Grad, 0 = oben, im Uhrzeigersinn). */
export function arcPts(n: number[]): P[] {
  const [x, y, w, h, start, sweep] = n;
  const cx = x + w / 2;
  const cy = y + h / 2;
  const k = Math.max(4, Math.min(90, Math.floor(Math.abs(sweep) / 6)));
  const out: P[] = [];
  for (let i = 0; i <= k; i++) {
    const a = ((start + (sweep * i) / k) * Math.PI) / 180;
    out.push([cx + (Math.abs(w) / 2) * Math.sin(a), cy + (Math.abs(h) / 2) * Math.cos(a)]);
  }
  return out;
}

/** Linienzug einer Form, die aus Punkten besteht (Vieleck, Bogen, andere Formen); sonst leer. */
export const pathOf = (s: DrawShape): P[] => (s.kind === "arc" && s.nums.length >= 6 ? arcPts(s.nums) : s.kind === "poly" || s.kind === "other" ? (s.pts as P[]) : []);

/** Umfassendes Rechteck [x0, y0, x1, y1]; null: die Form hat keine Lage (Änderungszeilen ohne Befehl). */
export function bboxOf(s: DrawShape): [number, number, number, number] | null {
  const n = s.nums;
  if (s.kind === "line" && n.length >= 4) return [Math.min(n[0], n[2]), Math.min(n[1], n[3]), Math.max(n[0], n[2]), Math.max(n[1], n[3])];
  if ((s.kind === "rect" || s.kind === "oval" || s.kind === "text") && n.length >= 4) return [Math.min(n[0], n[0] + n[2]), Math.min(n[1], n[1] + n[3]), Math.max(n[0], n[0] + n[2]), Math.max(n[1], n[1] + n[3])];
  const path = pathOf(s);
  if (path.length) {
    const xs = path.map((p) => p[0]);
    const ys = path.map((p) => p[1]);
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
      const pts = pathOf(s);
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
  } else if (o.kind === "other" || o.kind === "poly") {
    o.pts = s.pts.map((p) => [p[0] + dx, p[1] + dy] as [number, number]);
    if (o.kind === "other") {
      o.dx = s.dx + dx;
      o.dy = s.dy + dy;
    }
  } else if (o.nums.length >= 4) {
    o.nums = [s.nums[0] + dx, s.nums[1] + dy, ...s.nums.slice(2)];
  }
  return o;
}

/** Bezugspunkt einer Form, der beim Verschieben aufs Raster fällt. */
export function anchorOf(s: DrawShape): P {
  const b = bboxOf(s);
  if (s.kind === "line" || s.kind === "poly") return s.kind === "line" ? [s.nums[0], s.nums[1]] : (s.pts[0] as P) ?? [0, 0];
  // Kreis und Bogen: der Mittelpunkt fällt aufs Raster
  if ((s.kind === "arc" || s.kind === "oval") && s.nums.length >= 4) return [s.nums[0] + s.nums[2] / 2, s.nums[1] + s.nums[3] / 2];
  return b ? [b[0], b[1]] : [0, 0];
}

/** Griffpunkte einer gewählten Form (Weltkoordinaten): Linie zwei Enden, Rechteck und Oval vier Ecken, Vieleck seine Punkte. */
export function handlesOf(s: DrawShape): P[] {
  const n = s.nums;
  if (s.kind === "poly") return s.pts as P[];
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
  } else if (s.kind === "poly") {
    o.pts = s.pts.map((q, i) => (i === h ? [p[0], p[1]] : [q[0], q[1]]) as [number, number]);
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

// ---------------------------------------------------------------- Spiegeln und Drehen

/** Spiegeln an der senkrechten Achse durch `c` oder um 90° im Uhrzeigersinn um `c` drehen. Texte und Felder bleiben waagrecht. */
export type Turn = "mirror" | "rotate";

export function turnPoint(p: P, c: P, t: Turn): P {
  return t === "mirror" ? [2 * c[0] - p[0], p[1]] : [c[0] + (p[1] - c[1]), c[1] - (p[0] - c[0])];
}

/** Rechteck x y b h: die gedrehte Box mit gleichem Mittelpunkt-Bezug (Ecken drehen, neu umfassen). */
function turnBox(n: number[], c: P, t: Turn): number[] {
  const a = turnPoint([n[0], n[1]], c, t);
  const b = turnPoint([n[0] + n[2], n[1] + n[3]], c, t);
  return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1])];
}

/** Box, die waagrecht bleibt (Text, Feld): nur ihr Mittelpunkt wandert. */
function keepBox(n: number[], c: P, t: Turn): number[] {
  const m = turnPoint([n[0] + n[2] / 2, n[1] + n[3] / 2], c, t);
  return [m[0] - n[2] / 2, m[1] - n[3] / 2, n[2], n[3]];
}

export function turnShape(s: DrawShape, c: P, t: Turn): DrawShape {
  const o = cloneShape(s);
  const n = s.nums;
  switch (s.kind) {
    case "line": {
      const a = turnPoint([n[0], n[1]], c, t);
      const b = turnPoint([n[2], n[3]], c, t);
      o.nums = [a[0], a[1], b[0], b[1]];
      break;
    }
    case "rect":
    case "oval":
      o.nums = turnBox(n, c, t);
      break;
    case "text":
      o.nums = keepBox(n, c, t);
      break;
    case "poly":
      o.pts = s.pts.map((p) => turnPoint(p as P, c, t));
      break;
    case "arc": {
      const box = turnBox(n, c, t);
      // gespiegelt läuft der Bogen andersherum: Anfang = −(Anfang + Winkel); gedreht: +90°
      const start = t === "mirror" ? -(n[4] + n[5]) : n[4] + 90;
      o.nums = [...box, ((start % 360) + 360) % 360, n[5]];
      break;
    }
    default: {
      // andere Formen (Kurven) lassen sich nur verschieben: ihr Mittelpunkt wandert
      const b = bboxOf(s);
      if (!b) return o;
      const m = turnPoint([(b[0] + b[2]) / 2, (b[1] + b[3]) / 2], c, t);
      return moveShape(s, m[0] - (b[0] + b[2]) / 2, m[1] - (b[1] + b[3]) / 2);
    }
  }
  return o;
}

export const turnPin = (p: Pin, c: P, t: Turn): Pin => {
  const q = turnPoint([p.x, p.y], c, t);
  return { ...p, x: q[0], y: q[1] };
};

export const turnField = (f: DrawField, c: P, t: Turn): DrawField => {
  const r = keepBox(f.rect, c, t);
  return { ...f, rect: [r[0], r[1], r[2], r[3]] };
};

/** Mittelpunkt einer Form, aufs Raster gelegt (Drehpunkt einer gewählten Form). */
export function centerOf(s: DrawShape): P {
  const b = bboxOf(s);
  if (!b) return [0, 0];
  return [snapV((b[0] + b[2]) / 2, true), snapV((b[1] + b[3]) / 2, true)];
}

/** Treffer auf ein Textfeld (Kasten). */
export const hitField = (f: DrawField, p: P, tol: number) => p[0] >= f.rect[0] - tol && p[0] <= f.rect[0] + f.rect[2] + tol && p[1] >= f.rect[1] - tol && p[1] <= f.rect[1] + f.rect[3] + tol;
