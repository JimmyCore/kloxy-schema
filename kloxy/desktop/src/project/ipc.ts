// Befehle der Projekt-Fenster (Projektdaten, Firmenprofil, Übersetzen, Einstellungen, Revisionen, Listen).
// Typen entsprechen den Serialize-Strukturen in `crates/kxcore/src/{projdata,lists}.rs`; die Tauri-Seite steht in
// `src-tauri/src/cmds_project.rs`.

import { desktopClient } from "../desktopClient";
import type { CommandOut, Flags, FormInfo, Workspace } from "../ipc";
import type { ListData, ListField } from "../cabinet/ipc";
import type { DefEntry, ListDef, ListLibrary, Origin, Preview } from "../lists/listDefs";
import type { RowRef } from "../lists/gridLogic";
import type { AttributeDef, AttributesOut, ValueRow } from "./attributes";
import type { OfferIn, OffersOut, OfferView, OrderStatus } from "./offers";
import type { DocumentIn, DocumentsOut, Purpose } from "./documents";
import type { ObjectLinks, ProjectTreeOut } from "./objectTree";
import type { PlantOut, SpaceIn, StructureOut } from "./buildings";
import type { AddressBook, BookCompany, BookOut, PartyRow } from "./addressBook";
import type { Choice, Fact, ProjectState } from "./solutionLogic";
import type { CellIn, ImportRead, MissingOut, ModelTable, NewPlantIn, PlantTypeOut, SheetSpec, TableKind } from "./engineering";

interface RevEdit { title?: string; date?: string; author?: string; entries?: ChangeRec[] }

const invoke = desktopClient<{
  "serde_json :: Value": unknown;
  "Attribute": Attribute;
  "Fact": Fact;
  "Choice": Choice;
  "ObjectId": string;
  "SpaceIn": SpaceIn;
  "PlantIn": PlantOut;
  "PartyRole": string;
  "BookCompany": BookCompany;
  "DocumentIn": DocumentIn;
  "IssuePurpose": Purpose;
  "OfferIn": OfferIn;
  "OrderStatus": OrderStatus;
  "AttributeDef": AttributeDef;
  "AttributeOf": string;
  "Holder": string;
  "CompanyProfile": CompanyProfile;
  "RevEdit": RevEdit;
  "RevSettings": RevSettings;
  "ListDef": ListDef;
  "Origin": Origin;
  "CellSet": CellSet;
  "kxmodel :: ElementId": number;
  "NewRow": NewRow;
  "RowRef": RowRef;
  "kxcore :: engineering_tables :: CellIn": CellIn;
  "kxcore :: engineering_tables :: SheetSpec": SheetSpec;
  "kxcore :: engineering_plants :: NewPlantIn": NewPlantIn;
  "ProjectData": ProjectData;
  "CommandOut": CommandOut;
  "ProjectState": ProjectState;
  "PartyRow": PartyRow;
  "StructureOut": StructureOut;
  "AddressBook": AddressBook;
  "BookOut": BookOut;
  "ProjectTreeOut": ProjectTreeOut;
  "ObjectLinks": ObjectLinks;
  "DocumentsOut": DocumentsOut;
  "OffersOut": OffersOut;
  "OfferView": OfferView;
  "AttributesOut": AttributesOut;
  "ValueRow": ValueRow;
  "CompanyInfo": CompanyInfo;
  "TransTable": TransTable;
  "TransOut": TransOut;
  "ProjectSettings": ProjectSettings;
  "VerInfo": VerInfo;
  "Out < VerOut >": VerOut;
  "RevInfo": RevInfo;
  "ChangeRec": ChangeRec;
  "Out < RevOut >": RevOut;
  "ListKindInfo": ListKindInfo;
  "ListOverview": ListOverview;
  "Out < RebuildOut >": RebuildOut;
  "Out < SheetOut >": SheetOut;
  "Out < TableOut >": TableOut;
  "ListData": ListData;
  "kxmodel :: PlacementId": number;
  "ListLibrary": ListLibrary;
  "Preview": Preview;
  "DefEntry": DefEntry;
  "Out < CellsSetOut >": CellsSetOut;
  "Out < ListSetOut >": ListSetOut;
  "Out < RowsSetOut >": RowsSetOut;
  "ObjectForm": ObjectForm;
  "RowTouch": RowTouch;
  "kxcore :: engineering_tables :: TableKind": TableKind;
  "kxcore :: engineering_tables :: TableOut": ModelTable;
  "kxcore :: engineering_tables :: ImportRead": ImportRead;
  "kxcore :: engineering_plants :: PlantTypeOut": PlantTypeOut;
  "kxcore :: engineering_plants :: MissingOut": MissingOut;
}, { planning: import("./planning").Reply }>();

/** Stand nach einer Änderung am Schema (wie `CommandOut`). */
export interface Stamp {
  gen: number;
  flags: Flags;
}

// ---------------------------------------------------------------- Projektdaten und Firmenprofil

export type Target = "None" | { Header: number } | { Field: { rect: [number, number, number, number]; label: string } };

export interface Attribute {
  label: string;
  value: string;
  target: Target;
}

export interface FieldChoice {
  rect: [number, number, number, number];
  label: string;
  text: string;
  describe: string;
}

export interface ProjectData {
  is_project: boolean;
  sidecar: string | null;
  saved: boolean;
  header: [string, string, string];
  header_names: string[];
  attributes: Attribute[];
  target_texts: string[];
  fields: FieldChoice[];
  warnings: string[];
}

/** Das Firmenprofil wird unverändert zurückgeschickt; nur die hier genannten Felder bearbeitet die Oberfläche. */
export interface CompanyProfile {
  version: number;
  attributes: Attribute[];
  logo_lines: string[];
  logo_size: number;
  logo_bold: boolean;
  logo_image: string | null;
  form: string | null;
  auto_apply: boolean;
  sheet_types?: SheetTypeRule[];
  [rest: string]: unknown;
}

export type SheetType =
  | "cover"
  | "contents"
  | "revisions"
  | "legend"
  | "overview"
  | "circuit"
  | "principle"
  | "cabinet"
  | "plc_overview"
  | "terminal_plan"
  | "cable_plan"
  | "parts_list"
  | "list";

/** The form and document kind class a type of sheet takes; empty values take the defaults. */
export interface SheetTypeRule {
  sheet: SheetType;
  form?: string | null;
  dcc?: string;
}

export interface CompanyInfo {
  dir: string;
  exists: boolean;
  profile: CompanyProfile;
  logo_path: string | null;
  forms: FormInfo[];
  macros: string[];
  header_names: string[];
  /** type, name, usual document kind class */
  sheet_types: [SheetType, string, string][];
}

// ---------------------------------------------------------------- Übersetzen

export interface TransTable {
  id: string;
  path: string;
  language: string;
  entries: number;
}

export interface TransOut extends Stamp {
  message: string;
  language: string;
  replaced: number;
  unknown: number;
  unknown_sample: string[];
  missing: string[];
  file: string | null;
  changed: number[];
}

export type TransAction = "ersetzen" | "zurueck" | "fehlend" | "pdf";

// ---------------------------------------------------------------- Einstellungen

export interface ProjectSettings {
  is_project: boolean;
  created: string;
  modified: string;
  header: [string, string, string];
  norm: string;
  tag_format: string;
  tag_mode: string;
  tag_prefix: boolean;
  tag_upper: boolean;
  tag_per_anl: boolean;
  max_pages: number;
  options: string[];
  option_words: string[];
  hide: string;
  logo: string;
  tag_profile: string;
  tag_profiles: [string, string][];
  /** Pfadregel (bks/kbs): eigenes Muster (leer = nach Art), Index neu ordnen, Leisten aufteilen, Kabel fortlaufend */
  tag_pattern: string;
  tag_reorder: boolean;
  tag_split_strips: boolean;
  tag_cables_serial: boolean;
}

// ---------------------------------------------------------------- Revisionen

export interface RevSettings {
  scheme: "letters" | "numbers" | "list";
  width: number;
  list: string;
  statuses: string[];
  base_index: string;
  index_changed_only: boolean;
  sheet_enabled: boolean;
  title_block: boolean;
  clouds: boolean;
  sheet_page: number | null;
  sheet_title: string;
  author: string;
}

export interface ChangeRec {
  page: number;
  kind: string;
  what: string;
  key: string;
  new_box: [number, number, number, number] | null;
  old_box: [number, number, number, number] | null;
  manual: boolean;
  excluded: boolean;
  edited: boolean;
  new_objs: number[];
  old_objs: number[];
}

export interface RevRow {
  id: string;
  index: string;
  date: string;
  author: string;
  title: string;
  status: string;
  frozen: boolean;
  workshop: boolean;
  changes: number;
  pages: number[];
}

export interface RevInfo {
  tracking: boolean;
  available: boolean;
  dir: string | null;
  settings: RevSettings;
  revisions: RevRow[];
  open: string | null;
  next_index: string;
  current_index: string;
  sheet_page: number | null;
  /** eine Freigabe wurde unterbrochen (Reste in snapshots/): wiederherstellen */
  interrupted?: boolean;
}

export type RevOut = Stamp & { message: string; changed: number[]; info: RevInfo };

// ---------------------------------------------------------------- Versionen (Revisionsbaum, `kxcore::versions`)

export type VerKind = "start" | "stand" | "ki" | "verworfen" | "freigabe" | "auto";

/** Eine Zeile des Baums, neueste oben. Spuren wie `git log --graph`. */
export interface VerRow {
  id: string;
  kind: VerKind;
  message: string;
  author: string;
  ai: boolean;
  /** Sekunden seit 1970 */
  time: number;
  pages: number[];
  project: boolean;
  tag: string | null;
  head: boolean;
  lane: number;
  through: number[];
  joins: number[];
  up: boolean;
  down: boolean;
}

export interface VerInfo {
  available: boolean;
  message: string;
  head: string | null;
  dirty: boolean;
  lanes: number;
  rows: VerRow[];
}

export type VerOut = Stamp & { message: string; changed: number[]; info: VerInfo };

// ---------------------------------------------------------------- Listen

export interface ListKindInfo {
  id: string;
  title: string;
  /** "objekt" (Listenobjekt), "tabelle" (Blatt aus Text und Linien) oder "csv" */
  how: string;
  family: string;
  table_key: string;
  can_create: boolean;
  has_data: boolean;
  description: string;
}

export interface ListObj {
  obj: number;
  kind: string;
  first: number;
  rows: number;
  filled: number;
}

export interface ListSheet {
  page: number;
  title: string;
  kind: string;
  kind_title: string;
  how: string;
  lists: ListObj[];
}

export interface FamilyStat {
  kind: string;
  title: string;
  needed: number;
  capacity: number;
  fits: boolean;
}

export interface ListOverview {
  sheets: ListSheet[];
  stats: FamilyStat[];
}

export type RebuildOut = Stamp & { message: string; changed: number[]; overview: ListOverview };
export type SheetOut = Stamp & { message: string; page: number; changed: number[]; info: Workspace };
export type ListSetOut = Stamp & { message: string; changed: number[] };
/** A cell of the list grid to set (`kxdocs::lists::CellSet`). */
export interface CellSet {
  field: ListField;
  syms: number[];
  value: string;
  /** the cable or device of the row; a cable without a symbol is written through it */
  tag?: RowRef["tag"];
  /** the wire pieces of a connection and their sheet; its core is written through them */
  wires?: number[];
  /** the objects of the project file the row shows; their fields are written there */
  objects?: string[];
  page?: number;
}
/** One field of a project article or data point; set like a cell of a list. `choices` empty: free text. */
export interface ObjectField {
  field: ListField;
  label: string;
  value: string;
  choices: string[];
}

/** The properties of a project article or data point. */
export interface ObjectForm {
  object: string;
  title: string;
  fields: ObjectField[];
}

/** A cell that could not be set: its index among the cells sent, and why. */
export interface CellRefusal {
  index: number;
  reason: string;
}
export type CellsSetOut = Stamp & { message: string; set: number; refused: CellRefusal[]; changed: number[] };
/** A new row of the cable list: tag (empty: the next free number), plant and place (empty: those of sheet `page`). */
export interface NewRow {
  tag?: string;
  plant?: string;
  place?: string;
  page?: number;
  /** a project article: its article number */
  article?: string;
  /** a data point: the aggregate (`PU001`) and the AKS function letter */
  aggregate?: string;
  function?: PointFunction;
}
/** The AKS function of a data point (as `kxproject::PointFunction`). */
export type PointFunction = "A" | "B" | "R" | "S" | "X" | "Y";
export type RowsSetOut = Stamp & { message: string; cable: number | null; object: string | null; changed: number[] };
/** What deleting a row touches: the cable symbols and cores that show it, by location. */
export interface RowTouch {
  tag: string;
  symbols: string[];
  cores: string[];
}
export type TableOut = Stamp & { message: string; pages: number[]; rows: number; changed: number[]; info: Workspace };

export const proj = {
  data: () => invoke("project_data"),
  dataSet: (attrs: Attribute[], apply: boolean) => invoke("project_data_set", { attrs, apply }),

  state: () => invoke("project_state"),
  create: () => invoke("project_create"),
  addTo: (file: string) => invoke("project_add_to", { file }),
  resolve: (fact: Fact, choice: Choice) => invoke("project_resolve", { fact, choice }),
  ownResolve: (key: string, choice: Choice) => invoke("project_own_resolve", { key, choice }),
  parties: () => invoke("project_parties"),
  structure: () => invoke("project_structure"),
  spaceSet: (id: string | null, space: SpaceIn) => invoke("project_space_set", { id, space }),
  spaceRemove: (id: string) => invoke("project_space_remove", { id }),
  importIfc: (path: string) => invoke("project_import_ifc", { path }),
  locationsFrom: (spaces: string[]) => invoke("project_locations_from", { spaces }),
  plantSet: (id: string | null, plant: PlantOut) => invoke("project_plant_set", { id, plant }),
  plantRemove: (id: string) => invoke("project_plant_remove", { id }),
  partyAdd: (role: string, company: string, contacts: string[]) => invoke("project_party_add", { role, company, contacts }),
  partyRemove: (id: string) => invoke("project_party_remove", { id }),

  book: () => invoke("address_book"),
  bookSet: (key: string, company: BookCompany) => invoke("address_book_set", { key, company }),
  bookRemove: (key: string) => invoke("address_book_remove", { key }),
  bookImport: (file: string) => invoke("address_book_import", { file }),

  projectTree: () => invoke("project_tree"),
  objectLinks: (id: string) => invoke("object_links", { id }),
  documents: () => invoke("documents"),
  documentsSync: () => invoke("documents_sync"),
  documentSet: (id: string, document: DocumentIn) => invoke("document_set", { id, document }),
  documentAdd: (document: DocumentIn) => invoke("document_add", { document }),
  documentRemove: (id: string) => invoke("document_remove", { id }),
  issueNew: (to: string, purpose: Purpose, documents: string[]) => invoke("issue_new", { to, purpose, documents }),
  issueRemove: (id: string) => invoke("issue_remove", { id }),

  offers: () => invoke("offers"),
  offer: (id: string) => invoke("offer", { id }),
  offerNew: (customer: string) => invoke("offer_new", { customer }),
  offerSet: (id: string, offer: OfferIn) => invoke("offer_set", { id, offer }),
  offerFromModel: (id: string) => invoke("offer_from_model", { id }),
  offerSend: (id: string) => invoke("offer_send", { id }),
  offerDecide: (id: string, accepted: boolean) => invoke("offer_decide", { id, accepted }),
  offerNewVersion: (id: string) => invoke("offer_new_version", { id }),
  offerRemove: (id: string) => invoke("offer_remove", { id }),
  orderFromOffer: (offer: string) => invoke("order_from_offer", { offer }),
  changeOrderFromOffer: (offer: string) => invoke("change_order_from_offer", { offer }),
  orderStatus: (id: string, status: OrderStatus) => invoke("order_status", { id, status }),
  orderRemove: (id: string) => invoke("order_remove", { id }),
  erpWriteOrders: () => invoke("erp_write_orders"),
  erpReadCustomers: () => invoke("erp_read_customers"),

  attributes: () => invoke("company_attributes"),
  attributeSet: (old: [string, string] | null, def: AttributeDef) => invoke("company_attribute_set", { old, def }),
  attributeRemove: (of: string, key: string) => invoke("company_attribute_remove", { of, key }),
  values: (holder: string) => invoke("attribute_values", { holder }),
  valueSet: (holder: string, attribute: string, text: string) => invoke("attribute_value_set", { holder, attribute, text }),

  companyInfo: (dir?: string) => invoke("company_info", { dir }),
  companySave: (profile: CompanyProfile, dir?: string) => invoke("company_save", { profile, dir }),
  companySetLogo: (png: string, dir?: string) => invoke("company_set_logo", { png, dir }),
  companyApply: (dir?: string) => invoke("company_apply", { dir }),
  companySetDir: (dir: string | null) => invoke("company_set_dir", { dir }),

  translationTables: () => invoke("translation_tables"),
  translate: (which: string, action: TransAction, target?: string) => invoke("translate_run", { which, action, target }),

  settings: () => invoke("project_settings"),
  settingsSet: (changes: [string, string][]) => invoke("project_settings_set", { changes }),

  versions: () => invoke("versions"),
  verSave: (message: string) => invoke("ver_save", { message }),
  verRestore: (id: string) => invoke("ver_restore", { id }),
  revisions: () => invoke("revisions"),
  revEntries: (id: string) => invoke("rev_entries", { id }),
  revStart: () => invoke("rev_start"),
  revNew: (title: string, date?: string, author?: string) => invoke("rev_new", { title, date, author }),
  revReopen: () => invoke("rev_reopen"),
  revRecover: () => invoke("rev_recover"),
  revAdvance: () => invoke("rev_advance"),
  revRefresh: () => invoke("rev_refresh"),
  revRelease: (reason?: string, workshop = false) => invoke("rev_release", { reason, workshop }),
  revWorkshop: (id: string, path: string) => invoke("rev_workshop", { id, path }),
  revWriteFields: (includeOpen: boolean) => invoke("rev_write_fields", { includeOpen }),
  revAddManual: (page: number, text: string) => invoke("rev_add_manual", { page, text }),
  revEdit: (id: string, edit: RevEdit) => invoke("rev_edit", { id, edit }),
  revSettingsSet: (settings: RevSettings) => invoke("rev_settings_set", { settings }),

  listKinds: () => invoke("list_kinds"),
  listOverview: () => invoke("list_overview"),
  listRebuild: () => invoke("list_rebuild"),
  listTemplates: (family: string) => invoke("list_templates", { family }),
  listAddSheet: (kind: string, num?: number, title?: string, template?: string) => invoke("list_add_sheet", { kind, num, title, template }),
  listExportCsv: (kind: string, path: string) => invoke("list_export_csv", { kind, path }),
  listWrite: (kind: string) => invoke("list_write", { kind }),
  listTable: (kind: string) => invoke("list_table", { kind }),
  listAiSyms: () => invoke("list_ai_syms"),
  listLibrary: () => invoke("list_library"),
  listPreview: (def: ListDef) => invoke("list_preview", { def }),
  listDefSave: (def: ListDef, origin: Origin) => invoke("list_def_save", { def, origin }),
  listDefRemove: (id: string, origin: Origin) => invoke("list_def_remove", { id, origin }),
  listSetCells: (cells: CellSet[], validOnly: boolean) => invoke("list_set_cells", { cells, validOnly }),
  /** The cable core of the conductors of wire pieces (`-W1:3`, empty: none); one undo step. */
  wireSetCore: (page: number, ids: number[], value: string) => invoke("wire_set_core", { page, ids, value }),
  listRowAdd: (kind: string, row: NewRow) => invoke("list_row_add", { kind, row }),
  objectForm: (object: string) => invoke("project_object_form", { object }),
  listRowsTouch: (kind: string, refs: RowRef[]) => invoke("list_rows_touch", { kind, refs }),
  listRowsDelete: (kind: string, refs: RowRef[]) => invoke("list_rows_delete", { kind, refs }),
  /** Renames the cable of a row; every view follows (one undo step). */
  listRowRename: (kind: string, row: RowRef, tag: string) => invoke("list_row_rename", { kind, row, tag }),
  listFill: (kind?: string) => invoke("list_fill", { kind }),
  listExportXlsx: (kinds: string[], path: string) => invoke("list_export_xlsx", { kinds, path }),
  listTerminalOrder: (ewf: boolean) => invoke("list_terminal_order", { ewf }),
  listTerminalsSorted: () => invoke("list_terminals_sorted"),

  engineeringTables: () => invoke("engineering_tables"),
  engineeringTable: (kind: string) => invoke("engineering_table", { kind }),
  planning: (input: unknown, token?: string) => invoke("planning", { input, token }),
  engineeringCells: (cells: CellIn[]) => invoke("engineering_cells", { cells }),
  engineeringRows: (kind: string, rows: Array<Array<[string, string]>>) => invoke("engineering_rows", { kind, rows }),
  engineeringRemove: (ids: string[]) => invoke("engineering_remove", { ids }),
  engineeringCopy: (plant: string, code: string, name: string) => invoke("engineering_copy", { plant, code, name }),
  engineeringExport: (path: string, kind?: string) => invoke("engineering_export", { path, kind }),
  engineeringImportRead: (path: string) => invoke("engineering_import_read", { path }),
  engineeringImport: (path: string, specs: SheetSpec[]) => invoke("engineering_import", { path, specs }),
  engineeringPlantTypes: () => invoke("engineering_plant_types"),
  engineeringPlantMake: (input: NewPlantIn) => invoke("engineering_plant_make", { input }),
  engineeringPlantDerive: (plant: string) => invoke("engineering_plant_derive", { plant }),
  engineeringMissing: (plant: string) => invoke("engineering_missing", { plant }),
};
