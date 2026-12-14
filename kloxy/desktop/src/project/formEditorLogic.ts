// Pure logic of the form editor dialogs: the field list, presets, path grid and list areas. No React, no DOM.

import type { AreaFor, FieldChoice, FormPreset } from "../ipc";

/** The fields whose name, key or group holds every word of `query` (any case), in their order. */
export function filterFields(fields: FieldChoice[], query: string): FieldChoice[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return fields;
  return fields.filter((f) => {
    const hay = `${f.label} ${f.code} ${f.group}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

/** The path count of a preset or a grid: 1 to 40, else null. */
export function pathCount(s: string): number | null {
  const n = Number(s.trim());
  return Number.isInteger(n) && n >= 1 && n <= 40 ? n : null;
}

/** The preset a new form starts from: A3 landscape with 10 paths from 0, A4 portrait with 4 paths from 1. */
export function defaultPreset(paper: FormPreset["paper"]): FormPreset {
  return paper === "a4_portrait" ? { paper, title: "Block", first: 1, count: 4 } : { paper, title: "Band", first: 0, count: 10 };
}

/** A list area as the editor rows show it. */
export interface AreaRow {
  x0: string;
  y0: string;
  x1: string;
  y1: string;
  row: string;
  list: string;
}

export const areaRow = (a: AreaFor): AreaRow => ({
  x0: String(a.area.rect[0]),
  y0: String(a.area.rect[1]),
  x1: String(a.area.rect[2]),
  y1: String(a.area.rect[3]),
  row: String(a.area.row_height),
  list: a.lists?.[0] ?? "",
});

/** The areas of the rows, or the reason they are not valid. */
export function areasOf(rows: AreaRow[]): AreaFor[] | string {
  const out: AreaFor[] = [];
  for (const [i, r] of rows.entries()) {
    const v = [r.x0, r.y0, r.x1, r.y1, r.row].map((s) => Number(s.replace(",", ".")));
    if (v.some((x) => !Number.isFinite(x))) return `Fläche ${i + 1}: nur Zahlen.`;
    const [x0, y0, x1, y1, row] = v;
    if (x1 <= x0 || y1 <= y0) return `Fläche ${i + 1}: rechts und oben müssen grösser sein als links und unten.`;
    if (row < 6 || row > 60) return `Fläche ${i + 1}: Zeilenhöhe 6 bis 60.`;
    out.push({ area: { rect: [x0, y0, x1, y1], header_size: 10, size: 9, header_gap: 20, row_height: row }, ...(r.list ? { lists: [r.list] } : {}) });
  }
  return out;
}
