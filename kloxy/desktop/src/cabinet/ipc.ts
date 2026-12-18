// Calls of the cabinet, evaluation and macro windows. Types match the Serialize structs in
// `crates/kxcore/src/{cabinet,evaluations,macros}.rs`; the Tauri side is in `src-tauri/src/cmds_cabinet.rs`.

import { desktopClient } from "../desktopClient";
import type { Stamp } from "../project/ipc";
import type { RowRef } from "../lists/gridLogic";

const invoke = desktopClient<{
  "MoveReq": MoveReq;
  "kxmodel :: PlacementId": number;
  "CabinetOverview": CabinetOverview;
  "HousingInfo": HousingInfo;
  "Out < CabinetOut >": CabinetOut;
  "MovePlan": MovePlan;
  "CabGeo": CabGeo;
  "CabHit": CabHit;
  "CabTarget": CabTarget;
  "MacroInfo": MacroInfo;
}>();

/** What can be edited in a column of a list (as `kxdocs::lists::ListField`): a field on the sheet, a value of the
 *  cable's own record or the core of a connection (both kloxy projects), a value of a project article or data point of
 *  the project file. */
export type ListField =
  | "typ"
  | "bezeichnung"
  | "klemme"
  | "cable_text"
  | "cable_cores"
  | "cable_cross_section"
  | "cable_shielded"
  | "cable_diameter"
  | "cable_from"
  | "cable_to"
  | "cable_length"
  | "cable_laying"
  | "cable_purpose"
  | "core"
  | "quantity"
  | "unit"
  | "text"
  | "purpose"
  | "signal"
  | "alarm_class"
  | "bacnet"
  | "bacnet_instance"
  | "plant"
  | "cabinet"
  | "aggregate"
  | "function"
  | "point_code";

/** An evaluation as a table (as `lists::ListData`). */
export interface ListData {
  kind: string;
  title: string;
  headers: string[];
  widths: number[];
  rows: string[][];
  /** per row the devices (sym, main device first) and the sheet of the first; empty for lists without devices */
  refs: RowRef[];
  /** per column, what can be edited */
  edit: (ListField | null)[];
}

// ---------------------------------------------------------------- Cabinet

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
  /** "left", "right", "rail" (to the end of the rail) or "at" (at position `index` of the rail) */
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

// ---------------------------------------------------------------- Evaluations and macros

export interface PartInfo {
  typ: string;
  name: string;
  maker: string;
  supplier: string;
  etim: string;
  /** Article number of the article master */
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
  overview: () => invoke("cabinet_overview"),
  housings: () => invoke("cabinet_housings"),
  add: (ort: string, housing: string, num?: number, title?: string) => invoke("cabinet_add", { ort, housing, num, title }),
  update: (ort?: string) => invoke("cabinet_update", { ort }),
  move: (req: MoveReq) => invoke("cabinet_move", { req }),
  planMove: (req: MoveReq) => invoke("cabinet_plan_move", { req }),
  geometry: (page: number) => invoke("cabinet_geometry", { page }),
  hit: (page: number, x: number, y: number) => invoke("cabinet_hit", { page, x, y }),
  target: (page: number, ort: string, master: number, x: number, y: number) => invoke("cabinet_target", { page, ort, master, x, y }),
};

export const macros = {
  list: () => invoke("macro_list"),
  remove: (kind: string, name: string) => invoke("macro_delete", { kind, name }),
};
