// Pure computations of the sheet-bound overlay layers (grid, locks, pins, revision marks): grid steps and index ranges,
// visibility of a page in the view, sizes of marks that depend on the zoom. No canvas here.

/** Smallest distance of two grid lines on screen (CSS pixels). */
export const GRID_MIN_PX = 8;

/**
 * Distance of the drawn grid in sheet units: the set distance, at a small zoom the multiple (2, 5, 10, 20, 50 ...) that
 * brings at least `GRID_MIN_PX` onto the screen (like in CAD programs). Snapping goes on with the set distance.
 */
export function gridDisplayStep(step: number, zoom: number): number {
  if (!(step > 0) || !(zoom > 0)) return step > 0 ? step : 10;
  let m = 1;
  const ladder = [2, 5, 10];
  let i = 0;
  while (step * m * zoom < GRID_MIN_PX && m < 1e6) {
    m = ladder[i % 3] * 10 ** Math.floor(i / 3);
    i++;
  }
  return step * m;
}

/** Grid distance in sheet units: the set one, else the one of the sheet, else 10; coarser at a small zoom. */
export const gridStepFor = (setStep: number, sheetGrid: number | undefined, zoom: number) => gridDisplayStep(setStep > 0 ? setStep : sheetGrid || 10, zoom);

/** Every `every`-th grid line is a main line (also for negative indices); `every <= 1` means no main lines. */
export const isMajorLine = (k: number, every: number) => every > 1 && (((k % every) + every) % every) === 0;

/** The page (top edge `top` on screen, height `h`) is at least partly inside a view of height `vh`. */
export const pageVisible = (top: number, h: number, vh: number) => !(top > vh || top + h < 0);

/** Align the edges of a stroke to physical pixels at the current display scale. */
export function strokeCenter(at: number, width: number, dpr: number) {
  const offset = Math.round(width * dpr) % 2 ? 0.5 : 0;
  return (Math.round(at * dpr - offset) + offset) / dpr;
}

/** Rectangle for tiling the visible grid. The period is never rounded in CSS pixels. */
export function gridTileSize(pitch: number, dpr: number, every: number, count: number) {
  const period = every > 1 ? every : 1;
  const size = Math.ceil(pitch * period * dpr * 2);
  // For a sparse grid or a very large major interval it is cheaper to draw individual marks.
  if (count < 128 || count < period * period * 2 || size > 512 || size < 1) return null;
  return { period, size, span: period * pitch };
}

/** Only visit columns that can contribute a pixel. Include the largest cross and antialiasing at both edges. */
export function visibleColumns(left: number, width: number, zoom: number, paper: number, zero: number, step: number) {
  const lo = Math.max(0, (-left - 6) / zoom);
  const hi = Math.min(paper, (width - left + 6) / zoom);
  return [firstLine(lo, zero, step), lastLine(hi, zero, step)] as const;
}

/** Lowest visible y of a page in sheet units (page height `ph`, top edge `top` on screen). */
export const visibleYLow = (ph: number, vh: number, top: number, zoom: number) => Math.max(0, ph - (vh - top) / zoom);

/** Highest visible y of a page in sheet units. */
export const visibleYHigh = (ph: number, top: number, zoom: number) => Math.min(ph, ph + top / zoom);

/** Index of the first grid line at or after `lo` (zero point `zero`, distance `step`). */
export const firstLine = (lo: number, zero: number, step: number) => Math.ceil((lo - zero) / step);

/** Index of the last grid line at or before `hi`. */
export const lastLine = (hi: number, zero: number, step: number) => Math.floor((hi - zero) / step);

/** Opacity of a dot of the local grid at distance `dist` from the snap point; 0 beyond the reach. */
export function localDotAlpha(dist: number, reach: number): number {
  const a = 1 - dist / reach;
  return a <= 0.02 ? 0 : a * a;
}

/** Reach of the local grid patch: two grid steps and a bit. */
export const localGridReach = (step: number, zoom: number) => 2.7 * step * zoom;

/** Radius of a connection point dot in the "always show pins" layer. */
export const pinRadius = (zoom: number) => Math.max(2, Math.min(4, 1.6 * zoom + 1));

/** Radius of a junction dot in the wire preview. */
export const junctionRadius = (zoom: number) => Math.max(2.6, Math.min(4.5, 1.8 * zoom + 1.4));

/** Bump size of the revision cloud around a box of the given screen size. */
export const cloudBump = (w: number, h: number) => Math.max(6, Math.min(14, (w + h) / 12));

/** An axis line of a page lies inside the page and not on its edge. */
export const insideEdge = (v: number, size: number) => v > 0.5 && v < size - 0.5;

/** A column line is drawn only if it lies in the frame. */
export const inFrameSpan = (x: number, start: number, len: number) => !(x < start - 0.5 || x > start + len + 0.5);
