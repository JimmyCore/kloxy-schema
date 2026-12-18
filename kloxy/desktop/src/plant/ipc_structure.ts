// Befehle für Anlage, Blatt und Inspektor (Neue Anlage, Anlage/Ort ändern, Ebenen, Blatt-Eigenschaften, Blattart,
// Vorlage, zuletzt geöffnete Projekte, Inspektor, Gerätebaum, Objektliste). Typen entsprechen den Serialize-Strukturen in
// `crates/kxcore/src/{structure,inspector,devtree}.rs`; die Tauri-Seite steht in `src-tauri/src/cmds_structure.rs`.

import { desktopClient } from "../desktopClient";
import type { FormInfo, Inspect, Workspace } from "../ipc";

const invoke = desktopClient<{
  "PlantNew": PlantNew;
  "PlantLevel": PlantLevel;
  "PlaceLevel": PlaceLevel;
  "PagePatch": PagePatch;
  "StructureInfo": StructureInfo;
  "StructOut": StructOut;
  "LevelsInfo": LevelsInfo;
  "PageProps": PageProps;
  "Recent": Recent;
  "Inspect": InspectFull;
  "DevTree": DevTree;
  "PageObjects": PageObjects;
}>();

// ---------------------------------------------------------------- Anlage und Blatt

export interface PageRef {
  num: number;
  title: string;
}

/** Blätter einer Anlage an einem Ort. */
export interface GroupInfo {
  anl: string;
  ort: string;
  name: string;
  pages: PageRef[];
}

export interface Trade {
  letter: string;
  name: string;
  sheets: string[];
}

export interface StructureInfo {
  is_project: boolean;
  groups: GroupInfo[];
  trades: Trade[];
  forms: FormInfo[];
  default_form: string;
  suggest_anl: string;
  suggest_first: number;
  first_page: number;
  last_page: number;
}

export interface PlantLevel {
  anl: string;
  name: string;
  function: string;
}

export interface PlaceLevel {
  ort: string;
  parent: string;
}

export interface LevelsInfo {
  plants: PlantLevel[];
  places: PlaceLevel[];
  example: string;
}

export type SheetChoice = "auto" | "elektro" | "prinzip";

export interface PageProps {
  num: number;
  title: string;
  anl: string;
  ort: string;
  idx: string;
  kind: SheetChoice;
  shown: "prinzip" | "elektro" | "liste";
  number: string;
  format: string;
  is_project: boolean;
  plant_name: string;
}

/** Nur gesetzte Felder werden geändert. */
export interface PagePatch {
  title?: string;
  anl?: string;
  ort?: string;
  idx?: string;
}

export interface PlantNew {
  anl: string;
  ort: string;
  name: string;
  first: number;
  titles: string[];
  form: string;
}

/** Antwort einer Änderung: Meldung, betroffene Blätter und die neue Blattliste. */
export interface StructOut {
  message: string;
  pages: number[];
  changed: number[];
  info: Workspace;
}

export interface Recent {
  path: string;
  name: string;
  when: number;
  exists: boolean;
}

// ---------------------------------------------------------------- Inspektor

export interface FieldRow {
  obj: number;
  label: string;
  text: string;
}

export interface LinkRow {
  label: string;
  page: number;
  sym: number;
  at: [number, number] | null;
}

export interface DevDetail {
  first: number;
  tag: string;
  typ: string;
  name: string;
  sub: string;
  lage: string;
  fields: FieldRow[];
  pins: { obj: number; text: string }[];
  slots: [string, string][];
  links: LinkRow[];
  /** { Ok: Lage } oder { Err: [] } (keine Spule zugeordnet) */
  coil: { Ok: string } | { Err: unknown } | null;
  project: boolean;
  views: ViewsDetail | null;
}

/** Connections of a device and where they are drawn; devices a part symbol can be linked to. */
export interface ViewsDetail {
  /** tag of the device ("-K1"); empty when the symbol belongs to no device */
  tag: string;
  /** device type ("Yonos PICO 25/1-6 Umwälzpumpe"), empty when the device has none */
  device_type: string;
  /** options of the device type; a chosen one brings its connections */
  options: { key: string; label: string; on: boolean }[];
  /** connections by the device type and its options, then those only drawn; `at` is where each is drawn */
  conns: { name: string; at: { label: string; page: number; sym: number; here: boolean }[]; role: string; option: string; drawn_only: boolean; estimated: boolean }[];
  /** part symbol: tags it can be linked to, the likeliest first */
  offer: string[];
  part: boolean;
  /** symbol id of the device terminal */
  terminal: string;
  /** a PLC card (or one of its rows or boxes): its channels with terminals and where they are drawn */
  channels: { name: string; kind: string; terminals: string; at: { label: string; page: number; sym: number; here: boolean }[]; place: string; symbol: string }[];
}

export interface StrokeDetail {
  lsize: number | null;
  lkind: string | null;
  lcolor: string | null;
  fill: boolean;
  fkind: number | null;
  fcolor: string | null;
}

export interface InspectDetail {
  kind: "device" | "wire" | "text" | "shape" | "point" | "many" | "other";
  /** Blatt und Objektnummern der Auswahl: Signatur, die jeder Änderungsbefehl mitschickt */
  page: number;
  sel: number[];
  title: string;
  sub: string;
  units: number;
  n_dev: number;
  n_line: number;
  n_text: number;
  n_shape: number;
  n_point: number;
  n_other: number;
  bbox: [number, number, number, number] | null;
  device: DevDetail | null;
  text: { obj: number; text: string; size: number; just: number } | null;
  rect: [number, [number, number, number, number]] | null;
  line: { obj: number; line: [number, number, number, number]; free: [boolean, boolean]; length: number; angle: number } | null;
  point: [number, number] | null;
  /** `core`: the cable core of the conductors (`-W1:3`, empty: none); null when they differ or EWF shows cores by symbol */
  wire: { runs: number; segments: number; length: number; core: string | null } | null;
  stroke: StrokeDetail | null;
  palette: { dashes: [string, string][]; colors: [string, string, string][] };
}

export type InspectFull = Inspect & { detail: InspectDetail | null };

// ---------------------------------------------------------------- Gerätebaum und Objektliste

export interface DevRow {
  sym: number;
  name: string;
  sign: string;
  typ: string;
  lage: string;
  page: number | null;
}

export interface DevTag {
  label: string;
  place: string;
  rows: DevRow[];
}

export interface DevGroup {
  title: string;
  tags: DevTag[];
}

export interface DevTree {
  is_project: boolean;
  groups: DevGroup[];
  total: number;
}

export interface ObjRow {
  ids: number[];
  label: string;
  sub: string;
  at: [number, number];
}

export interface ObjGroup {
  kind: "device" | "wire" | "text" | "shape" | "point";
  title: string;
  total: number;
  rows: ObjRow[];
}

export interface PageObjects {
  page: number;
  groups: ObjGroup[];
}

export const structure = {
  info: () => invoke("structure_info"),
  plantNew: (plant: PlantNew) => invoke("plant_new", { plant }),
  plantChange: (from: number, to: number, anl?: string, ort?: string) => invoke("plant_change", { from, to, anl, ort }),
  levels: () => invoke("levels"),
  levelsSet: (plants: PlantLevel[], places: PlaceLevel[]) => invoke("levels_set", { plants, places }),
  pageProps: (num: number) => invoke("page_props", { num }),
  pagePropsSet: (num: number, patch: PagePatch) => invoke("page_props_set", { num, patch }),
  sheetKindSet: (num: number, kind: SheetChoice) => invoke("sheet_kind_set", { num, kind }),
  templateSave: (num: number, path: string) => invoke("page_template_save", { num, path }),
  recentList: () => invoke("recent_list"),
  recentRemove: (path?: string) => invoke("recent_remove", { path }),
  inspect: () => invoke("inspect_full"),
  deviceTree: () => invoke("device_tree"),
  pageObjects: (page: number) => invoke("page_objects", { page }),
};
