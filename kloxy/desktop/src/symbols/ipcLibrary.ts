// Calls of the symbol editor and the symbol libraries. Types match the Serialize structs in
// `crates/kxcore/src/symbol_edit.rs`; the Tauri side is in `src-tauri/src/cmds_catalog.rs`.
// None of the calls changes the sheet.

import { desktopClient } from "../desktopClient";
import { symbolsIpc } from "./ipc";
import type { SymField, SymKindOf, SymRole } from "./symbolKinds";

const invoke = desktopClient<{
  "SaveInput": SymSaveInput;
  "EditInput": SymEditInput;
  "ExportScope": SymExportScope;
  "ImportSource": SymImportSource;
  "ImportTarget": SymImportTarget;
  "ImportChoice": SymImportChoice;
  "SymbolOverview": SymOverview;
  "SavedSymbol": SymSaved;
  "SymbolDraw": SymDraw;
  "SymUse": SymUse;
  "RoleUse": RoleUse;
  "ExportResult": SymExportResult;
  "ImportPlan": SymImportPlan;
  "ImportResult": SymImportResult;
  "DrawingImport": SymDrawingImport;
}>();

export interface Pin {
  name: string;
  x: number;
  y: number;
  /** Number of the pin in the loaded symbol (stable identity, keeps label and style); missing/null: new */
  src?: number | null;
}

export interface SymRow {
  id: string;
  name: string;
  kind: SymKindOf;
  group: string;
  group_name: string;
  device: boolean;
  pins: Pin[];
  article_group: string;
  fields: number;
  frame: [number, number, number, number];
}

export interface SymLibrary {
  path: string;
  name: string;
  /** Symbols can be saved, changed and deleted */
  editable: boolean;
  symbols: number;
}

export interface SymGroup {
  code: string;
  name: string;
}

export interface SymSelection {
  /** `nichts`, `geraet`, `formen` */
  kind: string;
  symbol_id: string | null;
  shapes: number;
  skipped: number;
  text: string;
}

export interface SymOverview {
  company_library: string;
  company_exists: boolean;
  libraries: SymLibrary[];
  library: string;
  editable: boolean;
  groups: SymGroup[];
  symbols: SymRow[];
  total: number;
  selection: SymSelection;
  /** Kinds of the editor */
  kinds: SymKind[];
  /** Text fields the editor offers, with their names (`tag`, "Kennzeichen") */
  field_kinds: [SymField, string][];
  /** Article groups from article data and libraries */
  article_groups: string[];
}

/** One kind of the symbol editor: role and family (`*` in the family = letter code), required fields, number of pins. */
export interface SymKind {
  key: string;
  label: string;
  role: SymRole;
  family: string;
  letter: string;
  letter_free: boolean;
  fields: SymField[];
  pins_min: number;
  pins_max: number | null;
}

/** Result of the check on saving: `error` is red, otherwise a hint. Blocks nothing. */
export interface SymFinding {
  error: boolean;
  text: string;
}

export interface SymSaveInput {
  name: string;
  group: string;
  group_name: string;
  /** null: kind of the template (a device with pins, otherwise graphic) */
  kind: SymKindOf | null;
  /** null: pins of the template */
  pins: Pin[] | null;
  /** instead of the selection: id of a symbol as template */
  source: string;
  anchor: "oben" | "mitte";
  fields: boolean;
  library: string;
  /** Drawing from the drawing area (instead of the selection in the sheet); with `source` it replaces its drawing */
  draw?: DrawShape[] | null;
  /** Template of a kind (`geraet`, `hauptelement` …): brings contact mirror and required fields */
  template?: string;
  /** Article group; null: no change */
  typ?: string | null;
  /** Text fields from the drawing area; null: those of the template */
  field_boxes?: DrawField[] | null;
}

export interface SymEditInput {
  id: string;
  name: string | null;
  group: string | null;
  group_name: string;
  kind: SymKindOf | null;
  pins: Pin[] | null;
  library: string;
  /** new drawing; null/missing: the drawing stays */
  draw?: DrawShape[] | null;
  /** Article group; empty: none; null/missing: stays */
  typ?: string | null;
  /** Text fields; null/missing: stay */
  field_boxes?: DrawField[] | null;
}

/** One shape of the drawing (unit pt, y up). `line`: x1 y1 x2 y2; `rect`, `oval`, `text`: x y w h (lower left corner);
 *  `poly`: points `pts`, `closed`; `arc`: x y w h of the circle, start and angle in degrees (0 = top, clockwise);
 *  `other` (`round_rect`, `bezier`, `spline`, `dot`, `component`): only the polyline `pts` for display, movable via `dx`, `dy`. `src`: number in the loaded drawing, null = new. */
export interface DrawShape {
  src: number | null;
  kind: "line" | "rect" | "oval" | "text" | "poly" | "arc" | "other";
  other: string;
  nums: number[];
  text: string;
  size: number;
  width: number;
  dashed: boolean;
  filled: boolean;
  pts: [number, number][];
  closed: boolean;
  dx: number;
  dy: number;
}

export interface DrawField {
  field: SymField;
  rect: [number, number, number, number];
  size: number;
  just: number;
  sample: string;
  /** Number in the loaded symbol (style stays); null: new */
  src?: number | null;
}

export interface SymDraw {
  id: string;
  name: string;
  kind: SymKindOf;
  /** Article group (`<K3L-10>`) */
  typ: string;
  frame: [number, number, number, number];
  shapes: DrawShape[];
  pins: Pin[];
  fields: DrawField[];
  ports: [number, number][];
}

/** A device of the project with a library symbol (`kxcore::symbol_edit::SymUse`). */
export interface SymUse {
  page: number;
  /** Device number (for jumping, `sym=`) */
  sym: number;
  /** Tag; empty for part symbols */
  tag: string;
}

/** A symbol role of the company standard (`kxcore::symbols::RoleUse`). */
export interface RoleUse {
  key: string;
  label: string;
}

export interface SymSaved {
  id: string;
  name: string;
  library: string;
  message: string;
  findings: SymFinding[];
}

/** After a change to the library fetch the new state: symbol explorer and thumbnails follow at once. */
function changed<T>(r: T): T {
  void symbolsIpc.lists().catch(() => undefined);
  return r;
}

export const sym = {
  overview: (library: string | null, query: string) => invoke("sym_overview", { library, query }),
  save: (input: SymSaveInput) => invoke("sym_save", { input }).then(changed),
  edit: (input: SymEditInput) => invoke("sym_edit", { input }).then(changed),
  /** Drawing, pins and fields of a symbol for the drawing area (`library`: library searched in) */
  draw: (id: string, library: string | null) => invoke("sym_draw", { id, library }),
  remove: (id: string, library: string | null, force = false) => invoke("sym_delete", { id, library, force }).then(changed),
  /** Copy into the company library (electrical or principle), number from 101 */
  copy: (id: string) => invoke("sym_copy", { id }).then(changed),
  /** Template of a kind as a drawing for a new symbol (`letter`: letter code) */
  template: (key: string, letter: string) => invoke("sym_template", { key, letter }),
  /** Number of devices in the open project with this symbol */
  uses: (id: string) => invoke("sym_uses", { id }),
  /** Devices in the open project with this symbol, by sheet ("Im Schema suchen") */
  devices: (id: string) => invoke("sym_devices", { id }),
  /** Roles for which the symbol is an own version of today's symbol */
  roleOffers: (id: string) => invoke("sym_role_offers", { id }),
  /** Enter the symbol into the company standard for these roles */
  useForRoles: (id: string, keys: string[]) => invoke("sym_use_for_roles", { id, keys }).then(changed),
  /** Export a library, sector, group or symbol as a package (`to` ends in .kloxysym) or as an .ewl folder */
  exportSymbols: (scope: SymExportScope, to: string) => invoke("sym_export", { scope, to }),
  /** Preview of the import: target ids and conflicts */
  importPreview: (source: SymImportSource, target: SymImportTarget) => invoke("sym_import_preview", { source, target }),
  importApply: (source: SymImportSource, target: SymImportTarget, choices: SymImportChoice[]) => invoke("sym_import_apply", { source, target, choices }).then(changed),
  /** DXF or SVG as shapes for the drawing area */
  importDrawing: (path: string) => invoke("sym_import_drawing", { path }),
};

/** What is exported: a library (folder), within it optionally sector, group or symbol. */
export interface SymExportScope {
  library: string;
  sector?: string | null;
  group?: string | null;
  symbol?: string | null;
}
export interface SymExportResult {
  path: string;
  symbols: number;
  message: string;
}
/** Source: package, .ewl folder or .ews (`datei`), or the symbols in the open project */
export type SymImportSource = { datei: { path: string } } | "projekt";
/** Target: library (empty: a new one in the company folder), group (empty: that of the source) */
export interface SymImportTarget {
  library: string;
  group: string;
  group_name: string;
}
export type SymImportAction = "neu" | "ersetzen" | "ueberspringen";
export interface SymImportRow {
  id: string;
  name: string;
  kind: SymKindOf;
  /** Id in the target, empty: skipped */
  target_id: string;
  conflict: boolean;
  same: boolean;
  /** already in a loaded library */
  known: boolean;
  action: SymImportAction;
}
export interface SymImportPlan {
  rows: SymImportRow[];
  library: string;
  library_name: string;
  new_library: boolean;
  sector: [string, string];
  unreadable: string[];
}
export interface SymImportChoice {
  id: string;
  action: SymImportAction;
}
export interface SymImportResult {
  library: string;
  written: [string, string][];
  skipped: number;
  message: string;
}
export interface SymDrawingImport {
  shapes: DrawShape[];
  skipped: number;
  scale: number;
  message: string;
}
