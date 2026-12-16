// Logic of the symbol drawing surface without React or canvas: view (fit, zoom, pan), hit tests, moving, creating shapes,
// editing the selection and the key map. Coordinates in pt, y up; the view maps them to screen pixels.

import type { DrawField, DrawShape, Pin } from "../ipcLibrary";
import { freePinName, patchPin } from "../symbolEditLogic";
import type { SymField } from "../symbolKinds";
import type { Doc, Sel } from "./doc";
import type { View } from "./draw";
import { anchorOf, baseShape, centerOf, GRID, Handle, handlesOf, hitField, hitShape, moveShape, snapV, textBox, turnField, turnPin, turnShape, type P, type Turn } from "./geom";

export type Tool = "select" | "line" | "rect" | "oval" | "circle" | "arc" | "poly" | "text" | "field" | "pin";
/** Shapes that are drawn by dragging from one point to another. */
export type Span = "line" | "rect" | "oval" | "circle" | "arc";
export interface Pen {
  width: number;
  dashed: boolean;
  filled: boolean;
}
type Sel1 = NonNullable<Sel>;

// ---------------------------------------------------------------- View

/** View that fits `bounds` (pt) into a surface of `size` pixels; null while the surface is too small. */
export function fitView(size: [number, number], bounds: [number, number, number, number]): View | null {
  const [w, h] = size;
  if (w < 40 || h < 40) return null;
  const b = bounds;
  const zoom = Math.max(0.5, Math.min(14, Math.min((w - 60) / (b[2] - b[0]), (h - 60) / (b[3] - b[1]))));
  return { zoom, ox: w / 2 - ((b[0] + b[2]) / 2) * zoom, oy: h / 2 + ((b[1] + b[3]) / 2) * zoom };
}

/** View zoomed by a wheel step around the pixel (mx, my), which stays where it is. */
export function zoomView(view: View, mx: number, my: number, deltaY: number): View {
  const k = Math.exp(-deltaY * 0.0015);
  const zoom = Math.max(0.4, Math.min(30, view.zoom * k));
  const f = zoom / view.zoom;
  return { zoom, ox: mx - (mx - view.ox) * f, oy: my - (my - view.oy) * f };
}

/** View moved by the pointer travel since the start of a pan (`start`: pointer and origin then). */
export const panView = (view: View, start: { x: number; y: number; ox: number; oy: number }, clientX: number, clientY: number): View => ({ ...view, ox: start.ox + clientX - start.x, oy: start.oy + clientY - start.y });

/** Point of the drawing under a pointer position (`left`/`top`: corner of the surface on the page). */
export const worldPoint = (view: View, left: number, top: number, clientX: number, clientY: number): P => [(clientX - left - view.ox) / view.zoom, (view.oy - (clientY - top)) / view.zoom];

/** Snaps both coordinates to the grid (or to 0.1 pt when the grid is off). */
export const snapPoint = (p: P, on: boolean): P => [snapV(p[0], on), snapV(p[1], on)];

// ---------------------------------------------------------------- Hits

/** Tolerance of a hit on a shape in pt: 6 px, at least 0.6 pt. */
export const hitTolerance = (zoom: number) => Math.max(0.6, 6 / zoom);

/** Index of the pin closest to `p` within 8 px, or -1. */
export function hitPin(doc: Doc, p: P, zoom: number): number {
  let best = -1;
  let bd = 8 / zoom;
  doc.pins.forEach((q, i) => {
    const d = Math.hypot(q.x - p[0], q.y - p[1]);
    if (d <= bd) {
      bd = d;
      best = i;
    }
  });
  return best;
}

/** What lies under `p`: pins first, then shapes and text fields, the topmost (last) of each kind. */
export function hitAny(doc: Doc, p: P, zoom: number): Sel {
  const i = hitPin(doc, p, zoom);
  if (i >= 0) return { t: "pin", i };
  const tol = hitTolerance(zoom);
  for (let k = doc.shapes.length - 1; k >= 0; k--) if (hitShape(doc.shapes[k], p, tol)) return { t: "shape", i: k };
  for (let k = doc.fields.length - 1; k >= 0; k--) if (hitField(doc.fields[k], p, 0)) return { t: "field", i: k };
  return null;
}

/** Index of the handle of the selected shape under `p`, or -1. */
export function hitHandle(doc: Doc, sel: Sel, p: P, zoom: number): number {
  if (sel?.t !== "shape" || !doc.shapes[sel.i]) return -1;
  return handlesOf(doc.shapes[sel.i]).findIndex((h) => Math.abs(h[0] - p[0]) * zoom <= Handle && Math.abs(h[1] - p[1]) * zoom <= Handle);
}

// ---------------------------------------------------------------- Moving and editing the selection

/** Reference point of the selection that falls onto the grid when it is moved. */
export const anchorOfSel = (doc: Doc, s: Sel1): P => (s.t === "pin" ? [doc.pins[s.i].x, doc.pins[s.i].y] : s.t === "field" ? [doc.fields[s.i].rect[0], doc.fields[s.i].rect[1]] : anchorOf(doc.shapes[s.i]));

/** Offset of a move so that the anchor lands on the grid: pointer at `p`, press at `p0`. */
export const snapMove = (anchor: P, p: P, p0: P, snap: boolean): P => [snapV(anchor[0] + (p[0] - p0[0]), snap) - anchor[0], snapV(anchor[1] + (p[1] - p0[1]), snap) - anchor[1]];

/** The drawing with the selection moved by (dx, dy). */
export const moveSel = (d: Doc, s: Sel1, dx: number, dy: number): Doc =>
  s.t === "pin"
    ? { ...d, pins: d.pins.map((q, i) => (i === s.i ? { ...q, x: q.x + dx, y: q.y + dy } : q)) }
    : s.t === "field"
      ? { ...d, fields: d.fields.map((q, i) => (i === s.i ? { ...q, rect: [q.rect[0] + dx, q.rect[1] + dy, q.rect[2], q.rect[3]] as DrawField["rect"] } : q)) }
      : { ...d, shapes: d.shapes.map((q, i) => (i === s.i ? moveShape(q, dx, dy) : q)) };

/** The drawing without the selected object. */
export const removeSel = (doc: Doc, sel: Sel1): Doc => (sel.t === "pin" ? { ...doc, pins: doc.pins.filter((_, i) => i !== sel.i) } : sel.t === "field" ? { ...doc, fields: doc.fields.filter((_, i) => i !== sel.i) } : { ...doc, shapes: doc.shapes.filter((_, i) => i !== sel.i) });

/** Mirror or rotate: the selected shape around its centre, otherwise the whole drawing (shapes, pins, fields) around the insertion point. */
export function turnDoc(doc: Doc, sel: Sel, t: Turn): Doc {
  if (sel?.t === "shape" && doc.shapes[sel.i]) {
    const c = centerOf(doc.shapes[sel.i]);
    return { ...doc, shapes: doc.shapes.map((s, i) => (i === sel.i ? turnShape(s, c, t) : s)) };
  }
  const c: P = [0, 0];
  return { shapes: doc.shapes.map((s) => turnShape(s, c, t)), pins: doc.pins.map((p) => turnPin(p, c, t)), fields: doc.fields.map((f) => turnField(f, c, t)) };
}

/** The drawing with the selected text field changed (the doc itself when no field is selected). */
export const patchFieldAt = (doc: Doc, i: number, patch: Partial<DrawField>): Doc => ({ ...doc, fields: doc.fields.map((f, k) => (k === i ? { ...f, ...patch } : f)) });

/** The drawing with the shape `i` replaced by `fn(shape)`. */
export const mapShapeAt = (doc: Doc, i: number, fn: (s: DrawShape) => DrawShape): Doc => ({ ...doc, shapes: doc.shapes.map((s, k) => (k === i ? fn(s) : s)) });

/** The drawing with pin `i` changed. */
export const patchPinAt = (doc: Doc, i: number, patch: Partial<Pin>): Doc => ({ ...doc, pins: patchPin(doc.pins, i, patch) });

/** Number `idx` of a shape set to `v`. */
export const setShapeNum = (s: DrawShape, idx: number, v: number): DrawShape => ({ ...s, nums: s.nums.map((n, k) => (k === idx ? v : n)) });

/** Pen change on a shape: only closed shapes and rectangles/ovals take a fill. */
export const penPatch = (s: DrawShape, patch: Partial<Pen>): DrawShape => ({
  ...s,
  width: patch.width ?? s.width,
  dashed: patch.dashed ?? s.dashed,
  filled: s.kind === "rect" || s.kind === "oval" || (s.kind === "poly" && s.closed) ? patch.filled ?? s.filled : s.filled,
});

/** Text shape with a new text and size; its box follows the text. */
export function retext(s: DrawShape, text: string, size: number): DrawShape {
  const [w, h] = textBox(text || " ", size);
  return { ...s, text, size, nums: [s.nums[0], s.nums[1], w, h] };
}

/** Polygon opened or closed; an open one cannot be filled. */
export const setClosed = (s: DrawShape, closed: boolean): DrawShape => ({ ...s, closed, filled: closed && s.filled });

// ---------------------------------------------------------------- Creating

/** Shape that dragging from `a` to `b` gives (circle and arc: `a` is the centre); null when it would be too small. */
export function spanShape(tool: Span, a: P, b: P): DrawShape | null {
  const w = Math.abs(a[0] - b[0]);
  const h = Math.abs(a[1] - b[1]);
  if (tool === "line") return w + h < 0.5 ? null : baseShape("line", [a[0], a[1], b[0], b[1]]);
  if (tool === "circle" || tool === "arc") {
    const r = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (r < 0.5) return null;
    const box = [a[0] - r, a[1] - r, 2 * r, 2 * r];
    // arc: upper half, from left over the top to the right
    return tool === "arc" ? baseShape("arc", [...box, 270, 180]) : baseShape("oval", box);
  }
  return w < 0.5 || h < 0.5 ? null : baseShape(tool, [Math.min(a[0], b[0]), Math.min(a[1], b[1]), w, h]);
}

/** Fill only counts for shapes that have an inside. */
const fillable = (s: DrawShape) => s.kind !== "line" && s.kind !== "arc";

/** The shape in the current pen (width, dash, fill). */
export const withPen = (s: DrawShape, pen: Pen): DrawShape => ({ ...s, width: pen.width, dashed: pen.dashed, filled: pen.filled && fillable(s) });

/** Polygon being drawn: the points set so far and the pointer as its last corner. */
export const polyPreview = (pts: P[], at: P, pen: Pen): DrawShape => ({ ...baseShape("poly", []), pts: [...pts, at], width: pen.width, dashed: pen.dashed });

/** Finished polygon (`closed`: with the closing edge, otherwise an open polyline). */
export const polyShape = (pts: P[], closed: boolean, pen: Pen): DrawShape => ({ ...baseShape("poly", []), pts, closed: closed && pts.length > 2, width: pen.width, dashed: pen.dashed, filled: pen.filled && closed && pts.length > 2 });

/** What a click does while drawing a polygon: on the first point it closes, twice on one point (or a double click) it ends open. */
export function polyClick(pts: P[], q: P, detail: number, zoom: number): "close" | "finish" | "add" {
  if (pts.length >= 3 && Math.hypot(q[0] - pts[0][0], q[1] - pts[0][1]) * zoom <= Handle + 2) return "close";
  if (pts.length >= 2 && (detail >= 2 || (q[0] === pts[pts.length - 1][0] && q[1] === pts[pts.length - 1][1]))) return "finish";
  return "add";
}

/** The drawing with a new text field whose top left corner is `q`; it takes the size of the other fields, else 10 pt. */
export function withNewField(doc: Doc, field: SymField, q: P): Doc {
  const size = doc.fields[0]?.size ?? 10;
  const h = Math.ceil(size);
  const f: DrawField = { field, rect: [q[0], q[1] - h, 40, h], size, just: 0, sample: "", src: null };
  return { ...doc, fields: [...doc.fields, f] };
}

/** The drawing with a new pin at `q`; its name is the smallest free number (deleting a middle pin would otherwise make doubles). */
export function withNewPin(doc: Doc, q: P): Doc {
  const name = freePinName(doc.pins.map((p) => ({ name: p.name.trim() })));
  return { ...doc, pins: [...doc.pins, { name, x: q[0], y: q[1], src: null }] };
}

/** Text shape with its top left corner at `at`. */
export function textShape(at: P, text: string): DrawShape {
  const size = 12;
  const [w, h] = textBox(text, size);
  return { ...baseShape("text", [at[0], at[1] - h, w, h]), text, size };
}

// ---------------------------------------------------------------- Keys

export type KeyAction = { k: "undo" } | { k: "redo" } | { k: "finishPoly" } | { k: "remove" } | { k: "escape" } | { k: "nudge"; dx: number; dy: number } | { k: "space" } | null;

/** Offset of an arrow key: one grid step, four with Shift. */
export function nudgeDelta(key: string, shift: boolean): [number, number] {
  const st = shift ? GRID * 4 : GRID;
  return [key === "ArrowLeft" ? -st : key === "ArrowRight" ? st : 0, key === "ArrowUp" ? st : key === "ArrowDown" ? -st : 0];
}

/** What a key press means on the surface; null when it is not ours. */
export function keyAction(key: string, ctrl: boolean, shift: boolean, hasSel: boolean, hasPoly: boolean): KeyAction {
  const k = key.toLowerCase();
  if (ctrl && k === "z" && !shift) return { k: "undo" };
  if (ctrl && (k === "y" || (k === "z" && shift))) return { k: "redo" };
  if (key === "Enter" && hasPoly) return { k: "finishPoly" };
  if (key === "Delete" || key === "Backspace") return { k: "remove" };
  if (key === "Escape") return { k: "escape" };
  if (key.startsWith("Arrow") && hasSel && !ctrl) {
    const [dx, dy] = nudgeDelta(key, shift);
    return { k: "nudge", dx, dy };
  }
  if (key === " ") return { k: "space" };
  return null;
}

/** Escape leaves the current tool, selection, text entry or polygon; with nothing of these active it closes the window instead. */
export const escapeCancels = (tool: Tool, hasSel: boolean, hasText: boolean, hasPoly: boolean) => tool !== "select" || hasSel || hasText || hasPoly;
