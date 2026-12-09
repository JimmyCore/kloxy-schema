// Pure computations of the overlay layer: readout text and box placement, pointer calm/fade, hit-free geometry of marks and
// the timing of the jump-target frame. No canvas and no controller here; `overlay.ts` draws with these results.

import type { DragOut } from "../ipc";
import type { Item, PathItem } from "./decode";

/** Pointer speed (px/ms) under which the pointer counts as calm and the labels fade in. */
export const CALM_V = 0.45;
/** Label at the pointer when the preview reaches over the page (the sheet is the page, there is no room beside it). */
export const OFF_SHEET = "ausserhalb des Blatts";
/** Lines with less opacity than this are not drawn at all. */
export const READOUT_MIN_ALPHA = 0.02;
/** Duration (ms) of the jump-target frame fading out. */
export const FLASH_MS = 1200;
/** A jump target whose page never loads is dropped after this many ms. */
export const FLASH_TIMEOUT_MS = 5000;
/** The pointer counts as moving for this long (ms) after its last event, the overlay keeps redrawing meanwhile. */
export const POINTER_LIVE_MS = 140;
/** Speed is only trusted for this long (ms) after the last pointer event. */
export const SPEED_FRESH_MS = 90;

export interface ReadoutLine {
  t: string;
  a: number;
}

/** Number with one decimal, decimal comma and a real minus sign. */
export const num1 = (v: number) => (Math.round(v * 10) / 10).toFixed(1).replace(".", ",").replace("-", "−");

/** Text of the offset line, `Δx 1,0  Δy 2,5`. */
export const deltaText = (d: [number, number]) => `Δx ${num1(d[0])}  Δy ${num1(d[1])}`;

/**
 * Offset of the running action in sheet units: a move gives its drag (`dragD`), a wire the way from its start to the pointer.
 * The feeder and kit tools have no offset.
 */
export function deltaOf(dragD: [number, number] | null, preview: [number, number, number, number][], tool: string): [number, number] | null {
  if (dragD) return dragD;
  if (preview.length && tool !== "feeder" && tool !== "kit") {
    const a = preview[0];
    const b = preview[preview.length - 1];
    return [b[2] - a[0], b[3] - a[1]];
  }
  return null;
}

/** Opacity of a line that stays visible while the pointer moves and gets full when it is calm. */
export const fadeAlpha = (calm: number) => 0.55 + 0.45 * calm;

/** Calm (1) or moving (0) pointer: the speed counts only shortly after the last pointer event. */
export function calmTarget(now: number, ptrT: number, ptrSpeed: number): number {
  const speed = now - ptrT < SPEED_FRESH_MS ? ptrSpeed : 0;
  return speed < CALM_V ? 1 : 0;
}

/** Lines of the readout at the snap point: kind of the snap, hint of the core, offset. A wire shows kind, length and angle in one line. */
export function snapReadoutLines(offSheet: boolean, tool: string, label: string, hint: string, d: [number, number] | null, calm: number): ReadoutLine[] {
  // wire: kind, length and angle in one line (calmer than three); the offset drops out, length and angle say the same
  if (offSheet) return [{ t: OFF_SHEET, a: 1 }];
  if (tool === "line" && hint) return [{ t: label ? `${label}, ${hint}` : hint, a: fadeAlpha(calm) }];
  return [
    { t: label, a: label ? calm : 0 },
    { t: hint, a: hint ? fadeAlpha(calm) : 0 },
    { t: d ? deltaText(d) : "", a: d ? fadeAlpha(calm) : 0 },
  ];
}

/** Width of the readout box for the widest text, in steps so that the box does not tremble while typing or dragging. */
export const readoutBoxWidth = (textW: number) => Math.ceil((textW + 12) / 12) * 12;

export const readoutBoxHeight = (lines: number) => lines * 15 + 6;

/** Start of the readout box on one axis: right/below the point, flipped to the other side when it would leave the view. */
export function readoutOrigin(p: number, size: number, limit: number): number {
  const b = p + 14;
  return b + size > limit - 4 ? p - 14 - size : b;
}

/** Pixel position on a device pixel centre: thin and sharp lines. */
export const crispPx = (v: number, dpr: number) => Math.round(v * dpr) / dpr + 0.5 / dpr;

/** Arm length of the crosshair: across the whole view or a short cross; `gap` stays free in the middle. */
export const crosshairArm = (full: boolean, vw: number, vh: number, gap: number) => (full ? Math.max(vw, vh) : 12 + gap);

/** Arm length of a corner bracket of a selected device, between 5 and 10 px and at most a quarter of the frame. */
export const cornerArm = (x0: number, x1: number, y0: number, y1: number) => Math.max(5, Math.min(10, (x1 - x0) / 4, (y0 - y1) / 4));

/** Length of a tracking line; never 0 so that dividing by it is safe. */
export const trackLength = (x0: number, y0: number, x1: number, y1: number) => Math.hypot(x1 - x0, y1 - y0) || 1;

/** End of a tracking line on one axis: the line from `from` to `to` (length `len`) goes on for `ext` units beyond the pointer. */
export const trackEnd = (from: number, to: number, len: number, ext: number) => to + ((to - from) / len) * ext;

/** Objects under the pointer without the selected ones (the selection keeps its colour); only on the page of the selection. */
export function hoverWithoutSelection(hover: Set<number>, selection: Set<number>, samePage: boolean): Set<number> {
  return samePage && selection.size ? new Set([...hover].filter((k) => !selection.has(k))) : hover;
}

/** Style of the first stroked path of an object, the look of a moved piece. */
function strokeOf(items: Item[], obj: number) {
  return items.find((i): i is PathItem => i.k === 0 && i.obj === obj && !!i.stroke)?.stroke ?? { width: 1, color: "rgb(0,0,0)", dash: [] };
}

/** Wire pieces of a running drag as drawable lines in the style of their object: changed pieces and new ones. */
export function dragLines(items: Item[], dr: Pick<DragOut, "change" | "add">): Item[] {
  const segs: { seg: [number, number, number, number]; obj: number }[] = [
    ...dr.change.map(([obj, seg]) => ({ seg, obj })),
    ...dr.add.map(([seg, obj]) => ({ seg, obj })),
  ];
  return segs.map(({ seg, obj }) => ({ k: 0, obj: -2, closed: false, pts: new Float32Array(seg), stroke: strokeOf(items, obj), fill: null }));
}

/** Progress (0 to 1) of the jump-target frame; 0 while its page is not drawable yet (`t0 < 0`). */
export const flashProgress = (t0: number, now: number) => (t0 < 0 ? 0 : (now - t0) / FLASH_MS);

/** The frame is done: faded out, or its page did not load for too long. */
export const flashDone = (e: number, t0: number, born: number, now: number) => e >= 1 || (t0 < 0 && now - born > FLASH_TIMEOUT_MS);
