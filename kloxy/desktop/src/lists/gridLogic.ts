// The list grid: which rows show (filter per column, sort), what is found, which cells are chosen and what copying
// gives. Pure functions, without React, so `node --test` checks them (desktop/tests/gridLogic.test.ts).

/** Where a row points: its devices and the sheet of the first (as `lists::RowRef`). */
export interface RowRef {
  syms: number[];
  page: number;
  /** the device or cable the row is, drawn or not */
  tag?: { device: number } | { cable: number };
  /** the wire pieces of a connection, on sheet `page` */
  wires?: number[];
  /** the objects of the project file the row shows (`project_article:2`, `data_point:5`) */
  objects?: string[];
}

/** Can a cell of this row be written: it points at devices, it is a cable (also one without a symbol), a connection or
 *  an object of the project file? */
export const writableRow = (r: RowRef | undefined): boolean => !!r && (r.syms.length > 0 || (!!r.tag && "cable" in r.tag) || !!r.wires?.length || !!r.objects?.length);

/** What the grid shows of a list (as `lists::ListData`; `edit` tells the bound columns). */
export interface GridData {
  headers: string[];
  rows: string[][];
  refs: RowRef[];
  edit: (unknown | null)[];
}

export interface Sort {
  col: number;
  up: boolean;
}

/** A cell: row index in `data.rows`, column. */
export interface Cell {
  row: number;
  col: number;
}

/** Chosen cells: from the anchor to the cursor, both as cells of the view (row = position in the shown rows). */
export interface Range {
  anchor: Cell;
  cursor: Cell;
}

/** Natural order: X1:2 before X1:10, case and accents ignored. */
const coll = new Intl.Collator("de-CH", { numeric: true, sensitivity: "base" });
export const naturalCompare = (a: string, b: string) => coll.compare(a, b);

/** Rows that show, as indexes into `rows`: every column filter matches (contains, case ignored), sorted naturally;
 *  equal cells keep the order of the list. */
export function visibleRows(rows: string[][], filters: string[], sort: Sort | null): number[] {
  const needles = filters.map((f) => f.trim().toLowerCase());
  let idx = rows.map((_, i) => i);
  if (needles.some(Boolean)) idx = idx.filter((i) => needles.every((n, c) => !n || (rows[i][c] ?? "").toLowerCase().includes(n)));
  if (sort) idx.sort((a, b) => (sort.up ? 1 : -1) * naturalCompare(rows[a][sort.col] ?? "", rows[b][sort.col] ?? "") || a - b);
  return idx;
}

/** Clicking a column header: ascending, then descending, then the order of the list. */
export function nextSort(cur: Sort | null, col: number): Sort | null {
  if (!cur || cur.col !== col) return { col, up: true };
  return cur.up ? { col, up: false } : null;
}

/** Cells of the shown rows that contain the text, row by row (positions in the view). */
export function findCells(rows: string[][], shown: number[], text: string): Cell[] {
  const n = text.trim().toLowerCase();
  if (!n) return [];
  const out: Cell[] = [];
  shown.forEach((r, at) => rows[r].forEach((v, col) => (v ?? "").toLowerCase().includes(n) && out.push({ row: at, col })));
  return out;
}

/** The next hit after `cur` (or the previous with `back`), in a circle; `-1` without hits. */
export function stepHit(count: number, cur: number, back = false): number {
  if (count === 0) return -1;
  if (cur < 0) return back ? count - 1 : 0;
  return (cur + (back ? -1 : 1) + count) % count;
}

/** Rows and columns a range covers, ordered. */
export function bounds(r: Range): { top: number; bottom: number; left: number; right: number } {
  return {
    top: Math.min(r.anchor.row, r.cursor.row),
    bottom: Math.max(r.anchor.row, r.cursor.row),
    left: Math.min(r.anchor.col, r.cursor.col),
    right: Math.max(r.anchor.col, r.cursor.col),
  };
}

export const inRange = (r: Range | null, row: number, col: number) => {
  if (!r) return false;
  const b = bounds(r);
  return row >= b.top && row <= b.bottom && col >= b.left && col <= b.right;
};

/** A cell for Excel: tabs, line breaks and quotes put it in quotes. */
function tsvCell(v: string): string {
  return /[\t\n\r"]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v;
}

/** The chosen cells as text for Excel (tab between cells, line break between rows); with `headers` the column titles
 *  come first. */
export function copyText(data: GridData, shown: number[], r: Range, headers = false): string {
  const b = bounds(r);
  const lines: string[] = [];
  const cols = Array.from({ length: b.right - b.left + 1 }, (_, i) => b.left + i);
  if (headers) lines.push(cols.map((c) => tsvCell(data.headers[c] ?? "")).join("\t"));
  for (let at = b.top; at <= b.bottom && at < shown.length; at++) {
    const row = data.rows[shown[at]];
    lines.push(cols.map((c) => tsvCell(row[c] ?? "")).join("\t"));
  }
  return lines.join("\r\n");
}

/** The whole view: every column, every shown row. */
export const wholeView = (data: GridData, shown: number[]): Range => ({ anchor: { row: 0, col: 0 }, cursor: { row: Math.max(0, shown.length - 1), col: Math.max(0, data.headers.length - 1) } });

/** The rows of the chosen cells that are objects of their own (a cable, an object of the project file), each once, top
 *  to bottom. */
export function rangeRefs(data: GridData, shown: number[], r: Range): RowRef[] {
  const [a, b] = [Math.min(r.anchor.row, r.cursor.row), Math.max(r.anchor.row, r.cursor.row)];
  const out: RowRef[] = [];
  for (let at = a; at <= b; at++) {
    const ref = data.refs[shown[at]];
    if ((ref?.tag || ref?.objects?.length) && !out.includes(ref)) out.push(ref);
  }
  return out;
}

/** The lists whose rows are objects of the project file, added and deleted there. */
export const PROJECT_ROW_LISTS = ["projektartikel", "datenpunkte"];

/** The question before deleting objects of the project file. */
export function objectsText(touch: { tag: string }[]): string {
  return `Löschen: ${touch.map((t) => t.tag).join("; ")}?`;
}

/** The question before deleting rows: which cables, with which symbols and cores on the sheets. */
export function touchText(touch: { tag: string; symbols: string[]; cores: string[] }[]): string {
  const one = (t: { tag: string; symbols: string[]; cores: string[] }) => {
    const parts = [t.symbols.length ? `Kabelsymbol ${t.symbols.join(", ")}` : "", t.cores.length === 1 ? "1 Ader" : t.cores.length ? `${t.cores.length} Adern` : ""].filter(Boolean);
    return parts.length ? `-${t.tag} mit ${parts.join(" und ")}` : `-${t.tag} (ohne Symbol)`;
  };
  return `Kabel löschen: ${touch.map(one).join("; ")}?`;
}

/** Moving the cursor with the keyboard: one cell, or to the edge with Ctrl; Shift keeps the anchor. */
export function moveCursor(r: Range, key: string, rows: number, cols: number, page: number, opts: { shift: boolean; ctrl: boolean }): Range {
  let { row, col } = r.cursor;
  const last = { row: Math.max(0, rows - 1), col: Math.max(0, cols - 1) };
  switch (key) {
    case "ArrowUp":
      row = opts.ctrl ? 0 : row - 1;
      break;
    case "ArrowDown":
      row = opts.ctrl ? last.row : row + 1;
      break;
    case "ArrowLeft":
      col = opts.ctrl ? 0 : col - 1;
      break;
    case "ArrowRight":
      col = opts.ctrl ? last.col : col + 1;
      break;
    case "PageUp":
      row -= page;
      break;
    case "PageDown":
      row += page;
      break;
    case "Home":
      col = 0;
      if (opts.ctrl) row = 0;
      break;
    case "End":
      col = last.col;
      if (opts.ctrl) row = last.row;
      break;
    default:
      return r;
  }
  const cursor = { row: Math.min(last.row, Math.max(0, row)), col: Math.min(last.col, Math.max(0, col)) };
  return { anchor: opts.shift ? r.anchor : cursor, cursor };
}

/** A key for a row that stays when the list is read again: its devices, else its text. */
export const rowKey = (data: GridData, row: number) => (data.refs[row]?.syms.length ? `s${data.refs[row].syms.join(",")}` : `t${data.rows[row].join("\u0001")}`);

/** The chosen cells after the list was read again: the rows are found by their key, so a new or removed row
 *  above does not move the choice to another device. */
export function keepRange(old: GridData, oldShown: number[], r: Range | null, now: GridData, nowShown: number[]): Range | null {
  if (!r) return null;
  const at = (row: number) => {
    const k = oldShown[row] === undefined ? null : rowKey(old, oldShown[row]);
    if (k === null) return -1;
    return nowShown.findIndex((i) => rowKey(now, i) === k);
  };
  const a = at(r.anchor.row);
  const c = at(r.cursor.row);
  if (a < 0 || c < 0) return null;
  const cols = Math.max(0, now.headers.length - 1);
  return { anchor: { row: a, col: Math.min(r.anchor.col, cols) }, cursor: { row: c, col: Math.min(r.cursor.col, cols) } };
}

/** What a cell is: bound (an attribute of the object; edited later in the grid) or derived (from the sheet, read-only,
 *  jumps to its source). */
export const cellKind = (data: GridData, col: number): "bound" | "derived" => (data.edit[col] ? "bound" : "derived");

/** Rows that fit in the visible height, and the slice to draw with some rows ahead and behind. */
export function windowRows(scrollTop: number, height: number, rowH: number, total: number, ahead = 8): { from: number; to: number } {
  const from = Math.max(0, Math.floor(scrollTop / rowH) - ahead);
  const to = Math.min(total, Math.ceil((scrollTop + height) / rowH) + ahead);
  return { from, to };
}

/** Column widths in pixels from the relative widths of the definition (equal without them). */
export function colWidths(widths: number[], cols: number): number[] {
  return Array.from({ length: cols }, (_, i) => {
    const w = widths[i];
    return w && w > 0 ? Math.round(Math.max(64, Math.min(420, w * 48))) : 120;
  });
}
