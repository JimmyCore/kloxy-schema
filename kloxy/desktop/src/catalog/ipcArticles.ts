// Calls of the article table and the article assignment of devices. Types match the Serialize structs in
// `crates/kxcore/src/articles.rs`; the Tauri side is in `src-tauri/src/cmds_cabinet.rs`.

import { desktopClient } from "../desktopClient";
import type { CommandOut } from "../ipc";

const invoke = desktopClient<{
  "kxmodel :: ElementId": number;
  "ArtOrigin": ArtOrigin;
  "ArtField": ArtField;
  "ArticleTable": ArticleTable;
  "ArticleItem": ArticleItem;
  "DeleteRow": ArtDeleteRow;
  "DeleteOut": ArtDeleteOut;
  "DeviceDetail": DeviceDetail;
  "TypeCand": TypeCand;
  "CommandOut": CommandOut;
  "ProductChoice": ProductChoice;
  "ArtPlan": ArtPlan;
  "MasterCand": MasterCand;
}>();

/** Origin of a row of the article table: catalog (article master) or article data of EWF (read only). */
export type ArtOrigin = "katalog" | "artikeldaten";

/** Field of a row that can be changed in the table. */
export type ArtField = "maker" | "typ" | "article_no" | "name" | "group" | "price" | "price_date" | "supplier" | "etim" | "note" | "status";

export interface ArticleItem {
  /** Id of the product; for article data the type */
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
  /** AKS code and name, empty for electrical articles */
  aggregate: string;
  version: number;
}

/** An article before deletion. */
export interface ArtDeleteRow {
  id: string;
  maker: string;
  typ: string;
  /** how often the type is used in the open project */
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
  /** Message of the one-time takeover of the company list */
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

export interface EvalKind {
  id: string;
  title: string;
  description: string;
  sheet: boolean;
}

export const art = {
  table: () => invoke("article_table", { dir: null }),
  set: (origin: ArtOrigin, id: string, version: number, field: ArtField, value: string) => invoke("article_set", { origin, id, version, field, value }),
  add: (maker: string, typ: string) => invoke("article_add", { maker, typ }),
  /** `.csv`, `.xlsx` or `.xml` (BMEcat); empty `ids` = all of the catalog */
  export: (path: string, ids: string[]) => invoke("article_export", { path, ids }),
  takeProject: () => invoke("article_take_project", { dir: null }),
  /** what deleting would do: articles used in the open project are deprecated instead of deleted */
  deleteCheck: (ids: string[]) => invoke("article_delete_check", { ids }),
  remove: (ids: string[]) => invoke("article_delete", { ids }),

  device: () => invoke("device_detail"),
  typeCandidates: (query: string, onlyGroup: string | null, limit: number) => invoke("type_candidates", { query, onlyGroup, limit }),
  setType: (typ: string, at?: [number, number]) => invoke("device_set_type", { typ, at }),
  products: (query: string, limit: number) => invoke("article_products", { query, limit }),
  plan: (product: string) => invoke("article_plan", { product }),
  assign: (product: string, at?: [number, number]) => invoke("device_assign_article", { product, at }),
  auxCandidates: () => invoke("aux_candidates"),
  assignMaster: (master: string, at?: [number, number]) => invoke("device_assign_master", { master, at }),
};
