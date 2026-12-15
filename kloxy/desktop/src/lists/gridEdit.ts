// Editing in the list grid: what a typed value, a paste from Excel, a fill down, a replace or a delete would write.
// Each gives the cells to set (bound cells only) and the cells it cannot write with the reason. Pure functions, tested in
// node (desktop/tests/gridEdit.test.ts).

import type { ListField } from "../cabinet/ipc";
import { bounds, writableRow, type GridData, type Range, type RowRef } from "./gridLogic";

/** A cell to set: its place in the view, the field of its column, the devices of its row, the cable or device the
 *  row is, the new value. */
export interface Write {
  at: number;
  col: number;
  field: ListField;
  syms: number[];
  tag?: RowRef["tag"];
  wires?: number[];
  /** the objects of the project file the row shows */
  objects?: string[];
  page?: number;
  value: string;
}

/** A cell that cannot be written, with the reason (one line). */
export interface Block {
  at: number;
  col: number;
  reason: string;
}

export interface Plan {
  writes: Write[];
  blocked: Block[];
}

/** Text from Excel or another table: rows by line break, cells by tab, quoted cells with tabs, breaks or quotes. */
export function parseTsv(text: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  const t = text.replace(/\r\n?/g, "\n").replace(/\n$/, "");
  for (let i = 0; i < t.length; i++) {
    const c = t[i];
    if (quoted) {
      if (c === '"' && t[i + 1] === '"') {
        cell += '"';
        i++;
      } else if (c === '"') quoted = false;
      else cell += c;
    } else if (c === '"' && cell === "") quoted = true;
    else if (c === "\t") {
      row.push(cell);
      cell = "";
    } else if (c === "\n") {
      row.push(cell);
      rows.push(row);
      row = [];
      cell = "";
    } else cell += c;
  }
  row.push(cell);
  rows.push(row);
  return rows;
}

/** One cell of the view with its new value: a write when its column is bound and its row points at devices, else a
 *  block with the reason. An unchanged value writes nothing. */
function cell(data: GridData, shown: number[], at: number, col: number, value: string, plan: Plan) {
  const r = shown[at];
  if (r === undefined || col >= data.headers.length) return;
  const field = data.edit[col] as ListField | null;
  if (!field) {
    plan.blocked.push({ at, col, reason: `«${data.headers[col]}» kommt aus dem Schema und lässt sich hier nicht ändern.` });
    return;
  }
  const ref = data.refs[r];
  if (!writableRow(ref)) {
    plan.blocked.push({ at, col, reason: "Diese Zeile zeigt auf kein Gerät." });
    return;
  }
  if ((data.rows[r][col] ?? "") === value) return;
  plan.writes.push({
    at,
    col,
    field,
    syms: ref?.syms ?? [],
    ...(ref?.tag ? { tag: ref.tag } : {}),
    ...(ref?.wires?.length ? { wires: ref.wires, page: ref.page } : {}),
    ...(ref?.objects?.length ? { objects: ref.objects } : {}),
    value,
  });
}

/** A typed value in one cell. */
export function typeIn(data: GridData, shown: number[], at: number, col: number, value: string): Plan {
  const plan: Plan = { writes: [], blocked: [] };
  cell(data, shown, at, col, value.trim(), plan);
  return plan;
}

/** Pasting `text` at the range: a single value fills the whole range, a block of cells goes in from its top left
 *  corner (and is cut at the last row and column of the view). */
export function paste(data: GridData, shown: number[], range: Range, text: string): Plan {
  const plan: Plan = { writes: [], blocked: [] };
  const grid = parseTsv(text);
  const b = bounds(range);
  if (grid.length === 1 && grid[0].length === 1) {
    for (let at = b.top; at <= b.bottom; at++) for (let col = b.left; col <= b.right; col++) cell(data, shown, at, col, grid[0][0].trim(), plan);
    return plan;
  }
  grid.forEach((line, i) => line.forEach((v, j) => cell(data, shown, b.top + i, b.left + j, v.trim(), plan)));
  return plan;
}

/** Fill down: the top cell of each column of the range goes into the rows below it. */
export function fillDown(data: GridData, shown: number[], range: Range): Plan {
  const plan: Plan = { writes: [], blocked: [] };
  const b = bounds(range);
  for (let col = b.left; col <= b.right; col++) {
    const top = data.rows[shown[b.top]]?.[col] ?? "";
    for (let at = b.top + 1; at <= b.bottom; at++) cell(data, shown, at, col, top, plan);
  }
  return plan;
}

/** Empties the bound cells of the range. */
export function clear(data: GridData, shown: number[], range: Range): Plan {
  const plan: Plan = { writes: [], blocked: [] };
  const b = bounds(range);
  for (let at = b.top; at <= b.bottom; at++) for (let col = b.left; col <= b.right; col++) if (data.edit[col]) cell(data, shown, at, col, "", plan);
  return plan;
}

/** Replaces `find` (case ignored) by `by` in the bound cells of the shown rows, or of the range when one is given. */
export function replace(data: GridData, shown: number[], find: string, by: string, range: Range | null): Plan {
  const plan: Plan = { writes: [], blocked: [] };
  if (!find) return plan;
  const re = new RegExp(find.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "gi");
  const b = range ? bounds(range) : { top: 0, bottom: shown.length - 1, left: 0, right: data.headers.length - 1 };
  for (let at = b.top; at <= b.bottom; at++) {
    for (let col = b.left; col <= b.right; col++) {
      if (!data.edit[col]) continue;
      const v = data.rows[shown[at]]?.[col] ?? "";
      if (re.test(v)) {
        re.lastIndex = 0;
        cell(data, shown, at, col, v.replace(re, by), plan);
      }
      re.lastIndex = 0;
    }
  }
  return plan;
}

/** How many devices a plan touches; more than its cells when rows are grouped (one row for several devices). */
export function devicesTouched(plan: Plan): number {
  return new Set(plan.writes.flatMap((w) => w.syms)).size;
}

/** Rows of the plan that stand for several devices: the user is told first. */
export const grouped = (plan: Plan) => plan.writes.some((w) => w.syms.length > 1);

/** The cells to send to the core, in the order of the plan (refusals come back by this index). */
export const toCells = (plan: Plan) =>
  plan.writes.map(({ field, syms, tag, wires, objects, page, value }) => ({ field, syms, ...(tag ? { tag } : {}), ...(wires ? { wires, page } : {}), ...(objects ? { objects } : {}), value }));

/** The plan without the writes at `skip` (indices into `writes`). */
export const without = (plan: Plan, skip: Set<number>): Plan => ({ writes: plan.writes.filter((_, i) => !skip.has(i)), blocked: [] });

/** The key of a cell of the view for the marks of blocked cells. */
export const cellKey = (at: number, col: number) => `${at}:${col}`;

/** Marks for the blocked cells, by cell. */
export function blockMarks(blocked: Block[]): Map<string, string> {
  return new Map(blocked.map((b) => [cellKey(b.at, b.col), b.reason]));
}
