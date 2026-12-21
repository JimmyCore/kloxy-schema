import type { TableOut as ModelTable, TableColumn, CellIn } from "../commands.generated";
export type { TableKind, TableColumn, TableRow, TableOut as ModelTable, CellIn, SheetRead, ImportRead, SheetSpec, PlantOption, PlantTypeOut, NewPlantIn, MissingOut } from "../commands.generated";

/** The lines and cells of text copied from Excel (tab between cells, one line per row); empty lines at the end go. */
export function parsePaste(text: string): string[][] {
  const lines = text.replace(/\r\n?/g, "\n").split("\n");
  while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
  return lines.map((l) => l.split("\t"));
}

/** What a paste into the cell (`row`, `col`) does: cells of rows that exist, and rows to add for the lines beyond the end. */
export function pasteInto(t: ModelTable, row: number, col: number, grid: string[][]): { cells: CellIn[]; rows: Array<Array<[string, string]>> } {
  const cells: CellIn[] = [];
  const rows: Array<Array<[string, string]>> = [];
  grid.forEach((line, i) => {
    const at = row + i;
    const added: Array<[string, string]> = [];
    line.forEach((text, j) => {
      const c = t.columns[col + j];
      if (!c || !c.writable) return;
      if (at < t.rows.length) {
        if (t.rows[at].cells[col + j] !== text) cells.push({ object: t.rows[at].id, key: c.key, text });
      } else {
        added.push([c.key, text]);
      }
    });
    if (added.length) rows.push(added);
  });
  return { cells, rows };
}

/** Letters and digits only, lower case: headers match whatever Excel did to them. */
const norm = (s: string) => s.toLowerCase().replace(/ä/g, "ae").replace(/ö/g, "oe").replace(/ü/g, "ue").replace(/[^a-z0-9]/g, "");

/** The key of the column a header names ("id" for the exported id), empty when none. */
export function keyOfHeader(columns: TableColumn[], header: string): string {
  const h = norm(header);
  if (!h) return "";
  if (h === "id") return "id";
  return columns.find((c) => c.writable && (norm(c.label) === h || norm(c.key) === h))?.key ?? "";
}

/** One file column per key, a key only once (the first column that names it). */
export function guessMapping(columns: TableColumn[], headers: string[]): string[] {
  const used = new Set<string>();
  return headers.map((h) => {
    const k = keyOfHeader(columns, h);
    if (!k || used.has(k)) return "";
    used.add(k);
    return k;
  });
}
