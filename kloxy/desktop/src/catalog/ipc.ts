// Befehle der Fenster „Katalog pflegen“ und „Symbol-Editor“. Typen entsprechen den Serialize-Strukturen in
// `crates/kxcore/src/{catalog_edit,symbol_edit}.rs`; die Tauri-Seite steht in `src-tauri/src/cmds_catalog.rs`.
// Keiner der Befehle ändert das Schema.

import { invoke } from "@tauri-apps/api/core";
import type { ParamDef } from "../plant/ipc_plant";
import { symbolsIpc } from "../symbols/ipc";

// ---------------------------------------------------------------- Katalog pflegen

export type Status = "draft" | "released" | "deprecated";

export const STATUS_LABEL: Record<Status, string> = { draft: "Entwurf", released: "freigegeben", deprecated: "abgekündigt" };
/** Statuswort für `catStatus` */
const STATUS_WORD: Record<Status, string> = { draft: "entwurf", released: "freigegeben", deprecated: "abgekuendigt" };

export interface CatType {
  id: string;
  code: string;
  name: string;
  status: Status;
  version: number;
  /** Anzahl Produkte dieses Typs */
  products: number;
  params: ParamDef[];
}

export interface CatProduct {
  id: string;
  maker: string;
  typ: string;
  aggregate_type: string;
  /** `PU Pumpe` */
  type_label: string;
  article_no: string;
  supplier: string;
  price: number | null;
  etim: string;
  datasheet: string;
  status: Status;
  version: number;
  data: Record<string, string>;
  signal: string;
  supply: string;
  va: number | null;
  range: string;
  symbol: string;
  /** `1:+24 V, 2:GND` */
  terminals: string;
  features: number;
  changed_at: string;
  changed_by: string;
}

export interface CatList {
  dir: string;
  exists: boolean;
  types: CatType[];
  products: CatProduct[];
  total_products: number;
  problems: string[];
}

/** Eingabe des Produkt-Dialogs: `id` leer = neu, `version` = Stand, von dem die Bearbeitung ausging. */
export interface ProductInput {
  id: string;
  version: number | null;
  maker: string;
  typ: string;
  aggregate_type: string;
  article_no: string;
  supplier: string;
  price: number | null;
  etim: string;
  datasheet: string;
  data: Record<string, string>;
  signal: string;
  supply: string;
  va: number | null;
  range: string;
  symbol: string;
  terminals: string;
  status: Status | null;
}

export interface SaveOut {
  id: string;
  version: number;
  created: boolean;
  warnings: string[];
}

export interface Meaning {
  key: string;
  label: string;
}

export interface TypeChoice {
  id: string;
  code: string;
  name: string;
}

export interface Counts {
  new: number;
  changed: number;
  unchanged: number;
  skipped: number;
}

export interface PreviewRow {
  row: number;
  /** `neu`, `geändert`, `unverändert`, `übersprungen` */
  outcome: string;
  title: string;
  detail: string;
}

export interface ImportRequest {
  file: string;
  sheet: number;
  /** Kopfzeile (0-basiert im Blatt); null = geraten */
  header: number | null;
  /** Spalte → Bedeutung; null = nach den Spaltentiteln */
  columns: Record<number, string> | null;
  /** AKS-Code für Zeilen ohne eigenen; leer = Elektroartikel */
  default_code: string;
  /** Datum der Preisliste; leer = Änderungsdatum der Datei */
  price_date: string;
  /** Zeilen (`PreviewRow.row`), die nicht übernommen werden */
  skip_rows: number[];
  /** BMEcat: Aggregattyp der neuen Produkte; leer = ohne (Elektroartikel) */
  type_id: string;
  release: boolean;
  apply_map: boolean;
}

export interface ImportPreview {
  /** `tabelle` oder `bmecat` */
  kind: string;
  file: string;
  sheets: string[];
  sheet: number;
  header: number;
  headers: string[];
  sample: string[][];
  /** Bedeutung je Spalte */
  columns: string[];
  meanings: Meaning[];
  types: TypeChoice[];
  default_code: string;
  price_date: string;
  /** Spalten aus der gemerkten Zuordnung dieser Kopfzeile */
  remembered: boolean;
  counts: Counts;
  rows: PreviewRow[];
  rows_more: number;
  articles: number;
}

export interface ImportDone {
  added: number;
  updated: number;
  unchanged: number;
  skipped: number;
  failed: [string, string][];
  message: string;
}

export const emptyProduct = (aggregate: string): ProductInput => ({ id: "", version: null, maker: "", typ: "", aggregate_type: aggregate, article_no: "", supplier: "", price: null, etim: "", datasheet: "", data: {}, signal: "", supply: "", va: null, range: "", symbol: "", terminals: "", status: null });

export const productInput = (p: CatProduct): ProductInput => ({ id: p.id, version: p.version, maker: p.maker, typ: p.typ, aggregate_type: p.aggregate_type, article_no: p.article_no, supplier: p.supplier, price: p.price, etim: p.etim, datasheet: p.datasheet, data: { ...p.data }, signal: p.signal, supply: p.supply, va: p.va, range: p.range, symbol: p.symbol, terminals: p.terminals, status: p.status });

export const emptyImport = (file: string): ImportRequest => ({ file, sheet: 0, header: null, columns: null, default_code: "", price_date: "", skip_rows: [], type_id: "", release: false, apply_map: true });

/** `dir` leer = Katalog der Firma. */
export const cat = {
  list: (query: string, typeId: string | null, includeDeprecated: boolean, dir?: string) => invoke<CatList>("cat_list", { dir: dir ?? null, query, typeId, includeDeprecated }),
  save: (input: ProductInput, dir?: string) => invoke<SaveOut>("cat_product_save", { dir: dir ?? null, input }),
  status: (kind: "produkt" | "typ", id: string, status: Status, successor?: string, dir?: string) => invoke<number>("cat_status", { dir: dir ?? null, kind, id, status: STATUS_WORD[status], successor: successor ?? null }),
  remove: (id: string, hard: boolean, dir?: string) => invoke<string>("cat_delete", { dir: dir ?? null, id, hard, successor: null }),
  importPreview: (req: ImportRequest, dir?: string) => invoke<ImportPreview>("cat_import_preview", { dir: dir ?? null, req }),
  importApply: (req: ImportRequest, dir?: string) => invoke<ImportDone>("cat_import_apply", { dir: dir ?? null, req }),
  export: (file: string, query: string, typeId: string | null, includeDeprecated: boolean, dir?: string) => invoke<number>("cat_export", { dir: dir ?? null, file, query, typeId, includeDeprecated }),
};

// ---------------------------------------------------------------- Symbol-Editor

export interface Pin {
  name: string;
  x: number;
  y: number;
  /** Nummer des Anschlusses im geladenen Symbol (stabile Identität, behält Etikett und Stil); fehlt/null: neu */
  src?: number | null;
}

export interface SymRow {
  id: string;
  name: string;
  kind: string;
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
  /** Symbole lassen sich speichern, ändern, löschen */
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
  /** Arten des Editors (Tabelle B9) */
  kinds: SymKind[];
  /** Textfelder: Objektart und Bezeichnung (`sKen`, „Kennzeichen“) */
  field_kinds: [string, string][];
  /** Artikelgruppen aus Artikeldaten und Bibliotheken */
  article_groups: string[];
}

/** Eine Art des Symbol-Editors: Objektart (`*` = Kennbuchstabe), Pflichtfelder, Zahl der Anschlüsse. */
export interface SymKind {
  key: string;
  label: string;
  kind: string;
  letter: string;
  letter_free: boolean;
  fields: string[];
  pins_min: number;
  pins_max: number | null;
}

/** Ergebnis der Prüfung beim Speichern: `error` rot, sonst Hinweis. Verhindert nichts. */
export interface SymFinding {
  error: boolean;
  text: string;
}

export interface SymSaveInput {
  name: string;
  group: string;
  group_name: string;
  /** null: Art der Vorlage (bei Anschlüssen ein Gerät, sonst Grafik) */
  kind: string | null;
  /** null: Anschlüsse der Vorlage */
  pins: Pin[] | null;
  /** statt der Auswahl: Kennung eines Symbols als Vorlage */
  source: string;
  anchor: "oben" | "mitte";
  fields: boolean;
  library: string;
  /** Zeichnung aus der Zeichenfläche (statt der Auswahl im Blatt); mit `source` ersetzt sie dessen Zeichnung */
  draw?: DrawShape[] | null;
  /** Vorlage einer Art (`geraet`, `hauptelement` …): bringt Kontaktspiegel und Pflichtfelder mit */
  template?: string;
  /** Artikelgruppe; null: keine Änderung */
  typ?: string | null;
  /** Textfelder aus der Zeichenfläche; null: die der Vorlage */
  field_boxes?: DrawField[] | null;
}

export interface SymEditInput {
  id: string;
  name: string | null;
  group: string | null;
  group_name: string;
  kind: string | null;
  pins: Pin[] | null;
  library: string;
  /** neue Zeichnung; null/fehlt: die Zeichnung bleibt */
  draw?: DrawShape[] | null;
  /** Artikelgruppe; leer: keine; null/fehlt: bleibt */
  typ?: string | null;
  /** Textfelder; null/fehlt: bleiben */
  field_boxes?: DrawField[] | null;
}

/** Eine Form der Zeichnung (Einheit pt, y nach oben). `line`: x1 y1 x2 y2; `rect`, `oval`, `text`: x y b h (untere linke Ecke);
 *  `poly`: Punkte `pts`, `closed`; `arc`: x y b h des Kreises, Anfang und Winkel in Grad (0 = oben, im Uhrzeigersinn);
 *  `other` (Kurve, abgerundetes Rechteck …): nur Linienzug `pts` zum Zeigen, verschiebbar über `dx`, `dy`. `src`: Nummer in der geladenen Zeichnung, null = neu. */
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
  kind: string;
  rect: [number, number, number, number];
  size: number;
  just: number;
  sample: string;
  /** Nummer im geladenen Symbol (Stil bleibt); null: neu */
  src?: number | null;
}

export interface SymDraw {
  id: string;
  name: string;
  kind: string;
  /** Artikelgruppe (`<K3L-10>`) */
  typ: string;
  frame: [number, number, number, number];
  shapes: DrawShape[];
  pins: Pin[];
  fields: DrawField[];
  ports: [number, number][];
}

/** Ein Gerät des Projekts mit einem Bibliothekssymbol (`kxcore::symbol_edit::SymUse`). */
export interface SymUse {
  page: number;
  /** Gerätenummer (zum Springen, `sym=`) */
  sym: number;
  /** Kennzeichen; leer bei Teilsymbolen */
  tag: string;
}

/** Eine Symbol-Rolle des Firmenstandards (`kxcore::symbols::RoleUse`). */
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

/** Nach einer Änderung an der Bibliothek den neuen Stand holen: Symbol-Explorer und Vorschaubilder folgen sofort. */
function changed<T>(r: T): T {
  void symbolsIpc.lists().catch(() => undefined);
  return r;
}

export const sym = {
  overview: (library: string | null, query: string) => invoke<SymOverview>("sym_overview", { library, query }),
  save: (input: SymSaveInput) => invoke<SymSaved>("sym_save", { input }).then(changed),
  edit: (input: SymEditInput) => invoke<SymSaved>("sym_edit", { input }).then(changed),
  /** Zeichnung, Anschlüsse und Felder eines Symbols für die Zeichenfläche (`library`: Bibliothek, in der gesucht wird) */
  draw: (id: string, library: string | null) => invoke<SymDraw>("sym_draw", { id, library }),
  remove: (id: string, library: string | null, force = false) => invoke<string>("sym_delete", { id, library, force }).then(changed),
  /** Kopie in die Firmenbibliothek (Elektro oder Prinzip), Nummer ab 101 */
  copy: (id: string) => invoke<SymSaved>("sym_copy", { id }).then(changed),
  /** Vorlage einer Art als Zeichnung für ein neues Symbol (`letter`: Kennbuchstabe) */
  template: (key: string, letter: string) => invoke<SymDraw>("sym_template", { key, letter }),
  /** Zahl der Geräte im offenen Projekt mit diesem Symbol */
  uses: (id: string) => invoke<number>("sym_uses", { id }),
  /** Geräte im offenen Projekt mit diesem Symbol, nach Blatt («Im Projekt suchen») */
  devices: (id: string) => invoke<SymUse[]>("sym_devices", { id }),
  /** Rollen, für die das Symbol eine eigene Fassung des heutigen Symbols ist */
  roleOffers: (id: string) => invoke<RoleUse[]>("sym_role_offers", { id }),
  /** Symbol für diese Rollen in den Firmenstandard eintragen */
  useForRoles: (id: string, keys: string[]) => invoke<string>("sym_use_for_roles", { id, keys }).then(changed),
  /** Bibliothek, Sektor, Gruppe oder Symbol als Paket (`to` endet auf .kloxysym) oder als .ewl-Ordner ausgeben */
  exportSymbols: (scope: SymExportScope, to: string) => invoke<SymExportResult>("sym_export", { scope, to }),
  /** Vorschau des Einlesens: Zielkennungen und Konflikte */
  importPreview: (source: SymImportSource, target: SymImportTarget) => invoke<SymImportPlan>("sym_import_preview", { source, target }),
  importApply: (source: SymImportSource, target: SymImportTarget, choices: SymImportChoice[]) => invoke<SymImportResult>("sym_import_apply", { source, target, choices }).then(changed),
  /** DXF oder SVG als Formen für die Zeichenfläche */
  importDrawing: (path: string) => invoke<SymDrawingImport>("sym_import_drawing", { path }),
};

/** Was ausgegeben wird: Bibliothek (Ordner), darin optional Sektor, Gruppe oder Symbol. */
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
/** Quelle: Paket, .ewl-Ordner oder .ews (`datei`), oder die Symbole im offenen Projekt */
export type SymImportSource = { datei: { path: string } } | "projekt";
/** Ziel: Bibliothek (leer: neue im Firmenordner), Gruppe (leer: die der Quelle) */
export interface SymImportTarget {
  library: string;
  group: string;
  group_name: string;
}
export type SymImportAction = "neu" | "ersetzen" | "ueberspringen";
export interface SymImportRow {
  id: string;
  name: string;
  kind: string;
  /** Kennung im Ziel, leer: übersprungen */
  target_id: string;
  conflict: boolean;
  same: boolean;
  /** schon in einer geladenen Bibliothek */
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
