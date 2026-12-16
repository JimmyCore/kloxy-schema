// Pure logic of the effect dialog and the samples of the settings window: when a change must be shown first, the words
// of the dialog, the list of what is touched, and the geometry of the small sample drawings. No React, no DOM.

import type { EffectPreview, SettingDef, SettingScope, Touched } from "./ipc";

// ---------------------------------------------------------------- what a change touches

/** Whether a change of the setting in this scope may reach sheets that exist: only the project holds sheets. */
export const touchesSheets = (d: SettingDef, scope: SettingScope): boolean => scope === "project" && d.touches !== null;

/** What the window does with the look of the core: ask when something that exists is touched, else write at once. */
export const needsAnswer = (effect: EffectPreview | null): boolean => effect !== null && effect.count > 0;

/** "1 Kennzeichen", "14 Kennzeichen": the count with its noun. */
export const countText = (n: number, noun: [string, string]): string => `${n} ${n === 1 ? noun[0] : noun[1]}`;

/** "1 Blatt", "3 Blättern" in the dative, as the headline needs it. */
const sheetsText = (n: number): string => (n === 1 ? "1 Blatt" : `${n} Blättern`);

/** The headline of the dialog: what the change touches and where. */
export function headline(e: EffectPreview): string {
  const sheets = e.sheets.length;
  return sheets > 0 ? `betrifft ${countText(e.count, e.noun)} auf ${sheetsText(sheets)}` : `betrifft ${countText(e.count, e.noun)}`;
}

/** The sheets as a short line: "101, 102, 104". */
export function sheetList(sheets: readonly number[], max = 8): string {
  const shown = sheets.slice(0, max).join(", ");
  return sheets.length > max ? `${shown} und ${sheets.length - max} weitere` : shown;
}

export interface EffectRow {
  key: string;
  /** the change in one line: old, arrow, new */
  text: string;
  sheet: string;
  /** what a click jumps to; none for an entry without a place */
  jump: Pick<Touched, "page" | "objs"> | null;
}

/** The first `limit` things touched, as rows of the list, and how many more there are. */
export function effectRows(e: EffectPreview, limit = 8): { rows: EffectRow[]; more: number } {
  const rows = e.items.slice(0, limit).map((t, i) => ({ key: `${i}:${t.page}:${t.from}`, text: `${t.from} → ${t.to}`, sheet: t.page > 0 ? `Blatt ${t.page}` : "", jump: t.page > 0 ? { page: t.page, objs: t.objs } : null }));
  return { rows, more: Math.max(0, e.items.length - rows.length) };
}

/** What the buttons say, and what each does with the sheets that exist. */
export const EFFECT_ACTIONS = [
  { id: "keep", existing: "keep", label: "Nur für Neues", title: "Der Wert gilt ab jetzt, vorhandene Kennzeichen bleiben" },
  { id: "follow", existing: "follow", label: "Übernehmen und anwenden", title: "Alles Vorhandene folgt dem Wert, ein Schritt zum Rückgängigmachen" },
] as const;

// ---------------------------------------------------------------- samples

export const SAMPLE = { width: 96, height: 28 } as const;

export type GridStyle = "punkte" | "kreuze" | "linien";

/** What a sample draws: marks (dots, crosses) and lines, in the pixels of the sample box. */
export interface Drawing {
  dots: [number, number][];
  crosses: [number, number][];
  /** thin lines of a grid */
  lines: [number, number, number, number][];
  /** wires, drawn `stroke` pixels wide */
  wires: [number, number, number, number][];
  stroke: number;
  box: [number, number, number, number] | null;
}

const empty = (): Drawing => ({ dots: [], crosses: [], lines: [], wires: [], stroke: 1, box: null });
const clamp = (n: number, lo: number, hi: number): number => Math.min(hi, Math.max(lo, n));
/** A value of the sample as a number; anything else is the fallback. */
const num = (v: unknown, fallback: number): number => (typeof v === "number" && Number.isFinite(v) && v > 0 ? v : fallback);

export const gridStep = (spacing: unknown) => clamp(num(spacing, 10), 3, 48);

/** The grid of a sheet: one point of the sample is one point of the sheet; "like the sheet" (0) shows 10. */
export function gridDrawing(spacing: unknown, style: unknown, w = SAMPLE.width, h = SAMPLE.height): Drawing {
  const step = gridStep(spacing);
  const d = empty();
  const form: GridStyle = style === "kreuze" || style === "linien" ? style : "punkte";
  const xs: number[] = [];
  const ys: number[] = [];
  for (let x = step / 2; x < w; x += step) xs.push(x);
  for (let y = step / 2; y < h; y += step) ys.push(y);
  if (form === "linien") {
    for (const x of xs) d.lines.push([x, 0, x, h]);
    for (const y of ys) d.lines.push([0, y, w, y]);
  } else {
    for (const x of xs) for (const y of ys) (form === "kreuze" ? d.crosses : d.dots).push([x, y]);
  }
  return d;
}

/** A wire of the given width in points on its own: a line with a bend. The width is shown as it is, at most 10. */
export function wireDrawing(width: unknown, w = SAMPLE.width, h = SAMPLE.height): Drawing {
  const d = empty();
  d.stroke = clamp(num(width, 1), 1, 10);
  const y = h / 2;
  d.wires.push([6, y, w * 0.6, y], [w * 0.6, y, w * 0.6, y - 8], [w * 0.6, y - 8, w - 6, y - 8]);
  return d;
}

/** The connection points of a device on their grid: the pins sit at multiples of the grid along its edge. */
export function pinsDrawing(grid: unknown, w = SAMPLE.width, h = SAMPLE.height): Drawing {
  const step = clamp(num(grid, 10), 4, 24);
  const d = empty();
  const x = w / 2 - 14;
  d.box = [x, 3, 28, h - 6];
  for (let y = 3 + step; y < h - 3; y += step) d.dots.push([x, y], [x + 28, y]);
  return d;
}

/** What the sample of a setting shows, from its value and, where the sample needs more, the value of another setting. */
export function sampleDrawing(d: Pick<SettingDef, "key" | "preview">, own: unknown, other: (key: string) => unknown): Drawing | null {
  switch (d.preview) {
    case "grid":
      return d.key === "sheet.grid_style" ? gridDrawing(other("sheet.grid"), own) : gridDrawing(own, other("sheet.grid_style"));
    case "wire":
      return wireDrawing(own);
    case "pins":
      return pinsDrawing(own);
    default:
      return null;
  }
}
