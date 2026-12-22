// Calls of the catalog window. Types match the Serialize structs in `crates/kxcore/src/catalog_edit.rs`;
// the Tauri side is in `src-tauri/src/cmds_catalog.rs`. None of the calls changes the sheet.

import { desktopClient } from "../desktopClient";
import type { ParamDef } from "../plant/ipc_plant";

const invoke = desktopClient<{
  "ProductInput": ProductInput;
  "ImportRequest": ImportRequest;
  "CatalogList": CatList;
  "SaveOut": SaveOut;
  "ImportPreview": ImportPreview;
  "ImportDone": ImportDone;
}>();

export type Status = "draft" | "released" | "deprecated";

export const STATUS_LABEL: Record<Status, string> = { draft: "Entwurf", released: "freigegeben", deprecated: "abgekündigt" };
/** Status word for `catStatus` */
const STATUS_WORD: Record<Status, string> = { draft: "entwurf", released: "freigegeben", deprecated: "abgekuendigt" };

export interface CatType {
  id: string;
  code: string;
  name: string;
  status: Status;
  version: number;
  /** Number of products of this type */
  products: number;
  params: ParamDef[];
}

export interface CatProduct {
  evidence?: import("./evidence").RecordRow[];
  id: string;
  maker: string;
  typ: string;
  aggregate_type: string;
  /** `PU Pumpe` */
  type_label: string;
  article_no: string;
  gtin?: string;
  order_number?: string;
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

/** Input of the product dialog: empty `id` = new, `version` = state the edit started from. */
export interface ProductInput {
  evidence_edit?: import("./evidence").EvidenceEdit;
  id: string;
  version: number | null;
  maker: string;
  typ: string;
  aggregate_type: string;
  article_no: string;
  gtin?: string;
  order_number?: string;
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
  preview_id?: string;
  file: string;
  sheet: number;
  /** Header row (0-based in the sheet); null = guessed */
  header: number | null;
  /** Column → meaning; null = by the column titles */
  columns: Record<number, string> | null;
  /** AKS code for rows without their own; empty = electrical article */
  default_code: string;
  /** Date of the price list; empty = modification date of the file */
  price_date: string;
  /** Rows (`PreviewRow.row`) that are not taken over */
  skip_rows: number[];
  /** BMEcat: aggregate type of the new products; empty = none (electrical article) */
  type_id: string;
  release: boolean;
  apply_map: boolean;
}

export interface ImportPreview {
  preview_id: string;
  /** `tabelle` or `bmecat` */
  kind: string;
  file: string;
  sheets: string[];
  sheet: number;
  header: number;
  headers: string[];
  sample: string[][];
  /** Meaning per column */
  columns: string[];
  meanings: Meaning[];
  types: TypeChoice[];
  default_code: string;
  price_date: string;
  /** Columns from the remembered mapping of this header row */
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

export const emptyProduct = (aggregate: string): ProductInput => ({ id: "", version: null, maker: "", typ: "", aggregate_type: aggregate, article_no: "", gtin: "", order_number: "", supplier: "", price: null, etim: "", datasheet: "", data: {}, signal: "", supply: "", va: null, range: "", symbol: "", terminals: "", status: null });

export const productInput = (p: CatProduct): ProductInput => ({ id: p.id, version: p.version, maker: p.maker, typ: p.typ, aggregate_type: p.aggregate_type, article_no: p.article_no, gtin: p.gtin, order_number: p.order_number, supplier: p.supplier, price: p.price, etim: p.etim, datasheet: p.datasheet, data: { ...p.data }, signal: p.signal, supply: p.supply, va: p.va, range: p.range, symbol: p.symbol, terminals: p.terminals, status: p.status });

export const emptyImport = (file: string): ImportRequest => ({ file, sheet: 0, header: null, columns: null, default_code: "", price_date: "", skip_rows: [], type_id: "", release: false, apply_map: true });

/** Empty `dir` = the company catalog. */
export const cat = {
  list: (query: string, typeId: string | null, includeDeprecated: boolean, dir?: string) => invoke("cat_list", { dir: dir ?? null, query, typeId, includeDeprecated }),
  save: (input: ProductInput, dir?: string) => invoke("cat_product_save", { dir: dir ?? null, input }),
  status: (kind: "produkt" | "typ", id: string, status: Status, successor?: string, dir?: string) => invoke("cat_status", { dir: dir ?? null, kind, id, status: STATUS_WORD[status], successor: successor ?? null }),
  remove: (id: string, hard: boolean, dir?: string) => invoke("cat_delete", { dir: dir ?? null, id, hard, successor: null }),
  importPreview: (req: ImportRequest, dir?: string) => invoke("cat_import_preview", { dir: dir ?? null, req }),
  importApply: (req: ImportRequest, dir?: string) => invoke("cat_import_apply", { dir: dir ?? null, req }),
  export: (file: string, query: string, typeId: string | null, includeDeprecated: boolean, dir?: string) => invoke("cat_export", { dir: dir ?? null, file, query, typeId, includeDeprecated }),
};
