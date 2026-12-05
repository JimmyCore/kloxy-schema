// Befehle der Fenster Schaltschrank, Artikel, Auswertungen und Makros. Typen entsprechen den Serialize-Strukturen in
// `crates/mscore/src/{cabinet,articles,evaluations,macros}.rs`; die Tauri-Seite steht in `src-tauri/src/cmds_cabinet.rs`.

import { invoke } from "@tauri-apps/api/core";
import type { CommandOut } from "./ipc";
import type { Stamp, TableOut } from "./ipc_project";

/** Was sich in einer Spalte einer Liste bearbeiten lässt (wie `listtable::ListField`). */
export type ListField = "typ" | "bezeichnung" | "klemme";

/** Eine Auswertung als Tabelle (wie `lists::ListData`). */
export interface ListData {
  kind: string;
  title: string;
  headers: string[];
  widths: number[];
  rows: string[][];
  /** je Zeile die Geräte (Sym, Hauptgerät zuerst) und das Blatt des ersten; leer bei Listen ohne Geräte */
  refs: { syms: number[]; page: number }[];
  /** je Spalte, was sich bearbeiten lässt */
  edit: (ListField | null)[];
}

// ---------------------------------------------------------------- Schaltschrank

export interface CabGroupInfo {
  sym: number;
  tag: string;
  typ: string;
  width_mm: number;
}

export interface CabRailInfo {
  index: number;
  length_mm: number;
  used_mm: number;
  over: boolean;
  groups: CabGroupInfo[];
}

export interface CabViewInfo {
  ort: string;
  page: number;
  rails: CabRailInfo[];
  error: string;
}

export interface CabinetOverview {
  is_project: boolean;
  views: CabViewInfo[];
  free_orts: string[];
  form_ok: boolean;
}

export type CabinetOut = Stamp & { message: string; changed: number[]; page: number | null; overview: CabinetOverview };

export interface HousingInfo {
  id: string;
  name: string;
  group: string;
}

export interface MoveReq {
  ort: string;
  sym: number;
  /** "left", "right", "rail" (ans Ende der Schiene) oder "at" (an Stelle `index` der Schiene) */
  mode: "left" | "right" | "rail" | "at";
  rail?: number;
  index?: number;
}

export interface MovePlan {
  ok: boolean;
  error: string;
  tag: string;
  from_rail: number;
  to_rail: number;
  position: number;
  same: boolean;
  overfull: boolean;
  rails: CabRailInfo[];
}

export interface CabDevBox {
  sym: number;
  master: number;
  tag: string;
  rail: number;
  rect: [number, number, number, number];
}

export interface CabGeo {
  ort: string;
  bounds: [number, number, number, number];
  rails: [number, number, number, number][];
  devices: CabDevBox[];
}

export interface CabHit {
  ort: string;
  master: number;
  tag: string;
  rect: [number, number, number, number];
}

export interface CabTarget {
  rail: number;
  index: number;
  x: number;
  rail_rect: [number, number, number, number];
}

// ---------------------------------------------------------------- Artikel

/** Herkunft einer Zeile der Artikeltabelle: Katalog (Artikelstamm) oder Artikeldaten von EWF (nur lesen). */
export type ArtOrigin = "katalog" | "artikeldaten";

/** Feld einer Zeile, das sich in der Tabelle ändern lässt. */
export type ArtField = "maker" | "typ" | "article_no" | "name" | "group" | "price" | "price_date" | "supplier" | "etim" | "note" | "status";

export interface ArticleItem {
  /** Kennung des Produkts; bei Artikeldaten der Typ */
  id: string;
  origin: ArtOrigin;
  maker: string;
  typ: string;
  article_no: string;
  name: string;
  group: string;
  price: number | null;
  price_date: string;
  supplier: string;
  etim: string;
  note: string;
  status: "draft" | "released" | "deprecated";
  /** AKS-Code und Name, leer bei Elektroartikeln */
  aggregate: string;
  version: number;
}

/** Ein Artikel vor dem Löschen. */
export interface ArtDeleteRow {
  id: string;
  maker: string;
  typ: string;
  /** so oft steckt der Typ im offenen Projekt */
  used: number;
  action: "loeschen" | "abkuendigen";
}

export interface ArtDeleteOut {
  deleted: string[];
  deprecated: string[];
  message: string;
}

export interface ArticleTable {
  items: ArticleItem[];
  catalog: string;
  /** Meldung der einmaligen Übernahme der Firmenliste */
  migrated: string | null;
  error: string | null;
  read_only: boolean;
}

export interface DeviceDetail {
  page: number;
  sym: number;
  obj: number;
  tag: string;
  kind: string;
  typ: string;
  name: string;
  group: string | null;
  aux: boolean;
  master: number | null;
}

export interface TypeCand {
  typ: string;
  name: string;
  maker: string;
  group: string;
  source: "artikeldaten" | "katalog";
  price: number | null;
}

export interface ProductChoice {
  id: string;
  maker: string;
  typ: string;
  article_no: string;
  price: number | null;
  released: boolean;
  summary: string;
}

export interface ArtPlan {
  rows: [string, string, string][];
  pins: [number, string, string][];
  warnings: string[];
}

export interface MasterCand {
  sym: number;
  tag: string;
  page: number;
}

// ---------------------------------------------------------------- Auswertungen und Makros

export interface EvalKind {
  id: string;
  title: string;
  description: string;
  sheet: boolean;
}

export interface PartInfo {
  typ: string;
  name: string;
  maker: string;
  supplier: string;
  etim: string;
  /** Artikelnummer des Artikelstamms */
  article_no: string;
  qty: number;
  price: number | null;
  total: number | null;
  width: number | null;
  mass: number | null;
  mount: string;
  tags: string[];
  unknown: boolean;
}

export interface PartsCabinet {
  cabinet: string;
  label: string;
  parts: PartInfo[];
  total_price: number;
  total_mass: number;
  total_width: number;
  missing_price: number;
}

export interface PartsOverview {
  cabinets: PartsCabinet[];
  price_entries: number;
  articles: number;
}

export interface MacroInfo {
  name: string;
  kind: "makro" | "netz";
  file: string;
  bytes: number;
}

export const cab = {
  overview: () => invoke<CabinetOverview>("cabinet_overview"),
  housings: () => invoke<HousingInfo[]>("cabinet_housings"),
  add: (ort: string, housing: string, num?: number, title?: string) => invoke<CabinetOut>("cabinet_add", { ort, housing, num, title }),
  update: (ort?: string) => invoke<CabinetOut>("cabinet_update", { ort }),
  move: (req: MoveReq) => invoke<CabinetOut>("cabinet_move", { req }),
  planMove: (req: MoveReq) => invoke<MovePlan>("cabinet_plan_move", { req }),
  geometry: (page: number) => invoke<CabGeo[]>("cabinet_geometry", { page }),
  hit: (page: number, x: number, y: number) => invoke<CabHit | null>("cabinet_hit", { page, x, y }),
  target: (page: number, ort: string, master: number, x: number, y: number) => invoke<CabTarget | null>("cabinet_target", { page, ort, master, x, y }),
};

export const art = {
  table: () => invoke<ArticleTable>("article_table"),
  set: (origin: ArtOrigin, id: string, version: number, field: ArtField, value: string) => invoke<ArticleItem>("article_set", { origin, id, version, field, value }),
  add: (maker: string, typ: string) => invoke<ArticleItem>("article_add", { maker, typ }),
  /** `.csv`, `.xlsx` oder `.xml` (BMEcat); `ids` leer = alle des Katalogs */
  export: (path: string, ids: string[]) => invoke<number>("article_export", { path, ids }),
  takeProject: () => invoke<number>("article_take_project"),
  /** was Löschen täte: im offenen Projekt verwendete werden abgekündigt statt gelöscht */
  deleteCheck: (ids: string[]) => invoke<ArtDeleteRow[]>("article_delete_check", { ids }),
  remove: (ids: string[]) => invoke<ArtDeleteOut>("article_delete", { ids }),

  device: () => invoke<DeviceDetail | null>("device_detail"),
  typeCandidates: (query: string, onlyGroup: string | null, limit: number) => invoke<TypeCand[]>("type_candidates", { query, onlyGroup, limit }),
  setType: (typ: string, at?: [number, number]) => invoke<CommandOut>("device_set_type", { typ, at }),
  products: (query: string, limit: number) => invoke<ProductChoice[]>("article_products", { query, limit }),
  plan: (product: string) => invoke<ArtPlan>("article_plan", { product }),
  assign: (product: string, at?: [number, number]) => invoke<CommandOut>("device_assign_article", { product, at }),
  auxCandidates: () => invoke<MasterCand[]>("aux_candidates"),
  assignMaster: (master: string, at?: [number, number]) => invoke<CommandOut>("device_assign_master", { master, at }),
};

export const evals = {
  kinds: () => invoke<EvalKind[]>("eval_kinds"),
  data: (id: string) => invoke<ListData>("eval_data", { id }),
  exportCsv: (id: string, path: string) => invoke<number>("eval_export_csv", { id, path }),
  parts: () => invoke<PartsOverview>("parts_overview"),
  writeParts: () => invoke<TableOut>("parts_write_sheet"),
};

export const macros = {
  list: () => invoke<MacroInfo[]>("macro_list"),
  remove: (kind: string, name: string) => invoke<string>("macro_delete", { kind, name }),
};
