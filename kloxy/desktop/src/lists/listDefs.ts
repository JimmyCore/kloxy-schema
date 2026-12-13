// List definitions as the list editor edits them (as `kxdocs::lists::ListDef`): the kinds of values a column can show,
// conditions, a new id from a title, what keeps a definition from being saved, and the lists of the menu with the own
// ones. Pure functions, tested in node (desktop/tests/listDefs.test.ts).

import type { ListData } from "../cabinet/ipc";

export type Test = { in: string[] } | { not_in: string[] } | { set: boolean };
export type Cond = { path: string } & Test;

export type Value =
  | { field: string }
  | { first: string[] }
  | { fields: string[] }
  | "count"
  | { sum: string }
  | { join: string }
  | { text: string }
  | "position"
  | { count_if: Cond }
  | { if: { when: Cond; then: Value; else?: Value } }
  | { lookup: { path: string; table: Record<string, string> } };

export interface Format {
  prefix?: string;
  empty?: string;
  decimals?: number;
  sep?: string;
  yes_no?: [string, string];
}

export type Total = "same" | "sum" | { text: string } | { rows_without: { path: string; text: string } };

export interface ColumnDef {
  header: string;
  value: Value;
  format?: Format;
  width?: number;
  total?: Total;
}

export interface SortKey {
  value: Value;
  natural?: boolean;
}

export interface ListDef {
  id: string;
  title: string;
  subject: string;
  filter?: Cond[];
  group?: Value[];
  sort?: SortKey[];
  columns: ColumnDef[];
  subtotal?: { by: number };
}

export type Origin = "shipped" | "company" | "project";

export interface DefEntry {
  def: ListDef;
  origin: Origin;
  replaces: Origin | null;
  problems: string[];
}

export interface FieldChoice {
  path: string;
  label: string;
}

export interface SubjectChoice {
  key: string;
  label: string;
  fields: FieldChoice[];
}

export interface ListLibrary {
  entries: DefEntry[];
  presets: ListDef[];
  subjects: SubjectChoice[];
  has_project: boolean;
}

export interface Preview {
  data: ListData;
  records: number;
  filled: [string, number][];
  problems: string[];
}

export const ORIGIN_LABEL: Record<Origin, string> = { shipped: "kloxy", company: "Firma", project: "Projekt" };

/** The kinds of values a column can show, in the order of the editor. */
export const VALUE_KINDS = [
  { kind: "field", label: "Feld" },
  { kind: "first", label: "Erstes Feld mit Wert" },
  { kind: "fields", label: "Felder nacheinander" },
  { kind: "join", label: "Alle Werte der Zeile" },
  { kind: "count", label: "Anzahl" },
  { kind: "count_if", label: "Anzahl wenn" },
  { kind: "sum", label: "Summe" },
  { kind: "if", label: "Wenn, dann" },
  { kind: "lookup", label: "Übersetzen" },
  { kind: "text", label: "Fester Text" },
  { kind: "position", label: "Position" },
] as const;

export type ValueKind = (typeof VALUE_KINDS)[number]["kind"];

export function valueKind(v: Value): ValueKind {
  return typeof v === "string" ? v : (Object.keys(v)[0] as ValueKind);
}

/** The fields a value reads, in order. */
export function valuePaths(v: Value): string[] {
  if (typeof v === "string") return [];
  if ("field" in v) return [v.field];
  if ("sum" in v) return [v.sum];
  if ("join" in v) return [v.join];
  if ("first" in v) return v.first;
  if ("fields" in v) return v.fields;
  if ("count_if" in v) return [v.count_if.path];
  if ("lookup" in v) return [v.lookup.path];
  if ("if" in v) return [v.if.when.path, ...valuePaths(v.if.then), ...(v.if.else ? valuePaths(v.if.else) : [])];
  return [];
}

/** A value of another kind that keeps what fits of the old one (its first field, its text). */
export function toKind(v: Value, kind: ValueKind): Value {
  const paths = valuePaths(v);
  const path = paths[0] ?? "";
  const text = typeof v === "object" && "text" in v ? v.text : "";
  switch (kind) {
    case "field":
      return { field: path };
    case "first":
      return { first: paths.length ? paths : [""] };
    case "fields":
      return { fields: paths.length ? paths : [""] };
    case "join":
      return { join: path };
    case "sum":
      return { sum: path };
    case "count":
      return "count";
    case "position":
      return "position";
    case "text":
      return { text };
    case "count_if":
      return { count_if: { path, in: [] } };
    case "if":
      return { if: { when: { path, set: true }, then: path ? { field: path } : { text: "" }, else: { text: "" } } };
    case "lookup":
      return { lookup: { path, table: {} } };
  }
}

/** The value with its first field set to `path` (for kinds with one field). */
export function withPath(v: Value, path: string): Value {
  if (typeof v === "string") return v;
  if ("field" in v) return { field: path };
  if ("sum" in v) return { sum: path };
  if ("join" in v) return { join: path };
  if ("count_if" in v) return { count_if: { ...v.count_if, path } };
  if ("lookup" in v) return { lookup: { ...v.lookup, path } };
  return v;
}

/** The operator of a condition, for the editor. */
export type CondOp = "in" | "not_in" | "set" | "unset";

export function condOp(c: Cond): CondOp {
  if ("in" in c) return "in";
  if ("not_in" in c) return "not_in";
  return c.set ? "set" : "unset";
}

/** The values of a condition as one text («a, b»). */
export function condValues(c: Cond): string {
  return "in" in c ? c.in.join(", ") : "not_in" in c ? c.not_in.join(", ") : "";
}

/** A condition from its parts; values separated by commas. */
export function makeCond(path: string, op: CondOp, values: string): Cond {
  const list = values
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  if (op === "in") return { path, in: list };
  if (op === "not_in") return { path, not_in: list };
  return { path, set: op === "set" };
}

/** A lookup table as text, one «Wert = Text» per line, and back. */
export function tableText(t: Record<string, string>): string {
  return Object.entries(t)
    .map(([k, v]) => `${k} = ${v}`)
    .join("\n");
}

export function parseTable(text: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const line of text.split(/\r?\n/)) {
    const at = line.indexOf("=");
    if (at <= 0) continue;
    const k = line.slice(0, at).trim();
    if (k) out[k] = line.slice(at + 1).trim();
  }
  return out;
}

/** An id from a title that none of `taken` has (as `kxdocs::lists::new_id`). */
export function newId(title: string, taken: string[]): string {
  let base = "";
  for (const ch of title.trim().toLowerCase()) {
    const c = ch === "ä" ? "ae" : ch === "ö" ? "oe" : ch === "ü" ? "ue" : /[a-z0-9]/.test(ch) ? ch : "_";
    if (!(c === "_" && (base === "" || base.endsWith("_")))) base += c;
  }
  base = base.replace(/_+$/, "").slice(0, 40) || "liste";
  if (!taken.includes(base)) return base;
  for (let n = 2; ; n++) if (!taken.includes(`${base}_${n}`)) return `${base}_${n}`;
}

/** A copy of `def` to save under a new title and a free id. */
export function copyAs(def: ListDef, title: string, taken: string[]): ListDef {
  return { ...structuredClone(def), id: newId(title, taken), title };
}

/** What keeps a definition from being saved (German, one line); empty when it can be saved. */
export function saveProblem(def: ListDef): string {
  if (!def.title.trim()) return "Die Liste braucht einen Titel.";
  if (!/^[a-z0-9_-]{1,60}$/.test(def.id)) return "Die Kennung darf nur Kleinbuchstaben, Ziffern, - und _ enthalten.";
  if (!def.columns.length) return "Die Liste braucht mindestens eine Spalte.";
  const blank = def.columns.findIndex((c) => !c.header.trim());
  if (blank >= 0) return `Spalte ${blank + 1} hat keinen Titel.`;
  const noField = def.columns.findIndex((c) => valuePaths(c.value).some((p) => !p.trim()));
  if (noField >= 0) return `Spalte «${def.columns[noField].header}» hat kein Feld.`;
  return "";
}

/** `items` with the one at `i` moved by `by` places (stays when it would leave the list). */
export function move<T>(items: T[], i: number, by: number): T[] {
  const j = i + by;
  if (i < 0 || i >= items.length || j < 0 || j >= items.length) return items;
  const out = items.slice();
  const [x] = out.splice(i, 1);
  out.splice(j, 0, x);
  return out;
}

/** The label of a field path, with what the project fills (`Kabel: Kennzeichen (12)`). */
export function fieldLabel(fields: FieldChoice[], filled: Map<string, number>, path: string): string {
  const f = fields.find((x) => x.path === path);
  const n = filled.get(path);
  return `${f?.label ?? path}${n ? ` (${n})` : ""}`;
}

/** The fields of a subject for the picker: those the project fills first, most filled first, then the others. */
export function pickerFields(fields: FieldChoice[], filled: Map<string, number>): FieldChoice[] {
  const n = (f: FieldChoice) => filled.get(f.path) ?? 0;
  return fields
    .map((f, i) => ({ f, i }))
    .sort((a, b) => n(b.f) - n(a.f) || (n(a.f) === 0 && n(b.f) === 0 ? a.i - b.i : a.f.label.localeCompare(b.f.label)))
    .map((x) => x.f);
}

/** The lists of the menu: every list the project sees, by id and title. */
export function menuLists(entries: DefEntry[]): { id: string; title: string }[] {
  return entries.map((e) => ({ id: e.def.id, title: e.def.title }));
}
