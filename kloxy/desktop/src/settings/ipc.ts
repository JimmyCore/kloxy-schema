// Read models and patches for the settings and project dialogs.

import { desktopClient } from "../desktopClient";
import type { CommandOut } from "../ipc";
import { withViews } from "./settingsLogic";

const invoke = desktopClient<{
  "Scope": SettingScope;
  "serde_json :: Value": unknown;
  "Existing": Existing;
  "NewCompany": NewCompany;
  "SettingView": SettingDef;
  "kxcore :: CommandOut": CommandOut;
  "EffectPreview": EffectPreview;
  "Overview": StandardOverview;
  "StandardStatus": StandardStatus;
  "StandardDiff": StandardDiff;
  "Manifest": BundleManifest;
  "Imported": StandardImported;
  "Created": CompanyCreated;
  "SettingsView": RawSettings;
  "ContextMenu": ContextMenu;
  "TypicalList": TypicalList;
  "RenameInfo": RenameInfo;
  "RenamePreview": RenamePreview;
  "FolderTree": FolderTree;
}>();

// ---------------------------------------------------------------- Settings

export interface UiSettings {
  /** 0 = system, 1 = light, 2 = dark */
  theme_mode: number;
  /** Sheet colour on screen: 0 = light, 1 = dark, 2 = follow UI */
  paper: number;
  scroll: "fliessend" | "seite";
  scheme: "standard" | "material" | "feldbus" | "dracula";
  accent: "scheme" | "teal" | "orange" | "blue" | "violet";
}

export type GridStyle = "punkte" | "kreuze" | "linien";

/** Crosshair size in drawing tools, or the native pointer when off */
export type Crosshair = "klein" | "ganz" | "aus";

export interface SheetSettings {
  /** Points; zero uses the sheet grid */
  grid: number;
  grid_style: GridStyle;
  crosshair: Crosshair;
  /** Snap radius in screen pixels */
  snap_radius_px: number;
  /** Grid dots around the crosshair while the full grid is hidden */
  local_grid: boolean;
  pin_snap: boolean;
  auto_dots: boolean;
  track: boolean;
  show_paths: boolean;
  pins_always: boolean;
  retag: boolean;
  /** Right-to-left selection includes elements touching the selection rectangle */
  crossing_select: boolean;
  /** Alignment guides when placing and moving devices */
  align_guides: boolean;
}

export interface PathSettings {
  libraries: string[];
  forms_dir: string;
  template_project: string;
  articles_dir: string;
  catalog_dir: string;
  media_dir: string;
  company_dir: string;
}

/** Defaults for new AI tasks. */
export interface TaskSettings {
  mode: "fragen" | "planen" | "freigabe" | "automatisch";
  plan_multi: boolean;
  allow_auto: boolean;
  /** Dollars per task; zero is unlimited */
  cost_limit: number;
  /** Dollars per day across tasks; zero is unlimited */
  day_limit: number;
  /** Notify when a task finishes or needs attention */
  notify: boolean;
}

interface SettingValues {
  format: number;
  ui: UiSettings;
  sheet: SheetSettings;
  paths: PathSettings;
  symbols: { favs: string[]; recent: string[] };
  tasks: TaskSettings;
}

export interface ChoiceSetting<T extends string> {
  label: string;
  help: string;
  options: { value: T; label: string }[];
}

export interface NumberSetting {
  label: string;
  help: string;
  min: number;
  max: number;
  unit: string;
  presets: number[];
  automatic: { value: number; label: string } | null;
}

export type TerminalInsert = "next" | "between";

export type SettingScope = "user" | "company" | "project";
export type SettingLevel = "basis" | "experte";
export type SettingOrigin = "standard_profile" | "client_profile" | "default" | "user" | "company" | "project";

/** A `{placeholder}` of a pattern with a value for the sample shown under it. */
export interface Placeholder {
  token: string;
  label: string;
  sample: string;
}

/** The kind of value of a setting, and with it its control. */
export type SettingKind =
  | { type: "switch" }
  | { type: "choice"; options: { value: string; label: string }[] }
  | { type: "number"; min: number; max: number; presets: number[]; automatic: { value: number; label: string } | null }
  | { type: "text" }
  | { type: "pattern"; placeholders: Placeholder[] }
  | { type: "path"; folder: boolean }
  | { type: "list" }
  | { type: "record"; name: string };

/** What a setting changes in the sheets that exist, and what its sample shows. */
export type Touch = "tags" | "letters";
export type Preview = "grid" | "wire" | "pins";

/** One thing a change touches: the sheet, the elements to select there, and what it was and becomes. */
export interface Touched {
  page: number;
  objs: number[];
  from: string;
  to: string;
}

/** What a value would touch in the open project; nothing is changed by asking. */
export interface EffectPreview {
  touches: Touch;
  /** singular and plural of what is touched */
  noun: [string, string];
  count: number;
  /** the sheets with something touched, in order */
  sheets: number[];
  items: Touched[];
}

/** What happens to the sheets that exist when the value is kept. */
export type Existing = "follow" | "keep";

/** A setting of the registry with its value in the layers. */
export interface SettingDef {
  key: string;
  area: string;
  /** The area as the tree names it, and its place there */
  area_label: string;
  area_rank: number;
  /** The group of the setting inside its area */
  section: string;
  /** A folder setting: the folder that applies when it is empty, and whether the chosen one does not exist */
  effective: string | null;
  missing: boolean;
  level: SettingLevel;
  label: string;
  help: string;
  synonyms: string[];
  scopes: SettingScope[];
  lockable: boolean;
  effect: "view" | "new_work" | "existing_sheets";
  /** what it changes in the sheets that exist, set exactly when `effect` is `existing_sheets` */
  touches: Touch | null;
  /** a small drawing next to the control */
  preview: Preview | null;
  unit: string;
  kind: SettingKind;
  default: unknown;
  /** what applies, and where it comes from */
  value: unknown;
  origin: SettingOrigin;
  profile?: string | null;
  locked: boolean;
  /** what the company layer holds on its own */
  company: unknown;
  /** what the company layer holds for the open project: the version it follows */
  followed: unknown;
  project: unknown;
}

/** What the program sends: the values of the user and every setting with its definition. */
export interface RawSettings extends SettingValues {
  definitions: SettingDef[];
}

export interface Settings extends SettingValues {
  definitions: SettingDef[];
  numbers: Record<"sheet.grid" | "sheet.snap_radius_px", NumberSetting>;
  choices: {
    "numbering.terminal_insert": ChoiceSetting<TerminalInsert>;
    "ui.scroll": ChoiceSetting<UiSettings["scroll"]>;
    "sheet.grid_style": ChoiceSetting<GridStyle>;
    "sheet.crosshair": ChoiceSetting<Crosshair>;
  };
}

/** Only persisted values can be patched. */
export type SettingsPatch = { [K in keyof SettingValues]?: SettingValues[K] extends object ? Partial<SettingValues[K]> : SettingValues[K] };

// ---------------------------------------------------------------- Company standard

export type ChangeKind = "value" | "lock" | "file";

/** One thing a version of the company standard changed. */
export interface StandardChange {
  key: string;
  kind: ChangeKind;
  old?: unknown;
  new?: unknown;
}

export interface StandardLogEntry {
  version: number;
  date: string;
  note: string;
  author?: string;
  changes?: StandardChange[];
}

/** The company standard as the administration shows it. */
export interface StandardOverview {
  dir: string;
  exists: boolean;
  version: number;
  name: string;
  /** newest first */
  log: StandardLogEntry[];
  manager: boolean;
  author: string;
}

/** Which version the open project follows and what the folder has. */
export interface StandardStatus {
  project: boolean;
  exists: boolean;
  version: number;
  followed: number | null;
  declined: number | null;
  newer: boolean;
  offered: boolean;
  text: string;
  error: string | null;
}

export interface StandardDifference {
  key: string;
  label: string;
  area: string;
  kind: ChangeKind;
  old: unknown;
  new: unknown;
  project: unknown;
  overridden: boolean;
  masked: boolean;
  touches: Touch | null;
  effect: EffectPreview | null;
}

export interface StandardDiff {
  status: StandardStatus;
  items: StandardDifference[];
}

export interface BundleManifest {
  format: string;
  version: number;
  company: string;
  standard_version: number;
  author: string;
  date: string;
  files: { path: string; size: number; hash: string }[];
}

export interface StandardImported {
  version: number;
  files: number;
  changes: number;
  from: BundleManifest;
}

export type DesignationLetters = "iec2009" | "iec2020" | "din40719";
export type ConductorColours = "ch" | "en60204";
export type PaperChoice = "a3_landscape" | "a4_portrait";

/** The answers of the assistant for a new company. */
export interface NewCompany {
  dir: string;
  name: string;
  address: string;
  logo: string | null;
  manager: string;
  letters: DesignationLetters;
  colours: ConductorColours;
  paper: PaperChoice;
}

export interface CompanyCreated {
  dir: string;
  version: number;
  forms: string[];
  templates: string[];
  lists: string[];
}

// ---------------------------------------------------------------- Context menu

export interface Prompt {
  title: string;
  key: string;
  label: string;
  value: string;
  action: string;
}

export interface MenuItem {
  kind: "item" | "sep" | "note" | "sub";
  label: string;
  /** Command ID; `ui.…` is a frontend action */
  cmd: string;
  arg: string | null;
  keys: string;
  enabled: boolean;
  items: MenuItem[];
  prompt: Prompt | null;
}

export interface ContextMenu {
  target: "device" | "principle" | "wire" | "text" | "shape" | "point" | "many" | "locked" | "empty";
  title: string;
  page: number;
  selection: number[];
  items: MenuItem[];
}

// ---------------------------------------------------------------- Typicals, renaming and folders

export interface TypicalInfo {
  id: string;
  name: string;
  description: string;
  aggregates: string[];
  pipes: number;
  size: [number, number];
}

export interface TypicalList {
  typicals: TypicalInfo[];
  plants: string[];
  default_plant: string;
  page: number;
  page_is_principle: boolean;
  is_project: boolean;
}

export interface AggRow {
  id: number;
  anl: string;
  tag: string;
  code: string;
  num: string;
  name: string;
}

export interface RenameInfo {
  rows: AggRow[];
  selected: number | null;
  is_project: boolean;
}

export interface RenamePreview {
  ok: boolean;
  message: string;
  old_tag: string;
  old_name: string;
  new_tag: string;
  new_name: string;
  edits: { page: number; old: string; new: string }[];
  summary: string;
}

export interface FolderPage {
  num: number;
  title: string;
  missing: boolean;
}

export interface FolderRule {
  anl: string;
  ort: string;
  from: number | null;
  to: number | null;
  text: string;
}

export interface FolderNode {
  id: number;
  name: string;
  smart: boolean;
  rule: FolderRule | null;
  rule_text: string;
  pages: FolderPage[];
  children: FolderNode[];
}

export interface FolderTree {
  available: boolean;
  error?: string;
  roots: FolderNode[];
  unsorted: FolderPage[];
  pages: FolderPage[];
  missing: number;
}

export const settingsIpc = {
  list: (simple: boolean, query: string) => invoke("setting_list", { simple, query }),
  setValue: (key: string, scope: SettingScope, value: unknown, note: string) => invoke("setting_set", { key, scope, value, note }),
  effect: (key: string, value: unknown) => invoke("setting_effect", { key, value }),
  apply: (key: string, value: unknown, existing: Existing) => invoke("setting_apply", { key, value, existing }),
  lock: (key: string, on: boolean) => invoke("setting_lock", { key, on }),
  standardOverview: () => invoke("standard_overview"),
  standardStatus: () => invoke("standard_status"),
  standardDiff: () => invoke("standard_diff"),
  standardUpdate: (existing: Existing) => invoke("standard_update", { existing }),
  standardDecline: () => invoke("standard_decline"),
  standardExport: (path: string) => invoke("standard_export", { path }),
  standardImport: (path: string) => invoke("standard_import", { path }),
  companySetup: (spec: NewCompany) => invoke("company_setup", { spec }),
  get: async () => withViews(await invoke("settings_get")),
  set: async (patch: SettingsPatch) => withViews(await invoke("settings_set", { patch })),
  context: (page: number, x: number, y: number, tol: number) => invoke("context_items", { page, x, y, tol }),
  typicalList: () => invoke("typical_list"),
  renameInfo: () => invoke("rename_info"),
  renamePreview: (id: number, num: string | null, name: string | null) => invoke("rename_preview", { id, num, name }),
  foldersTree: () => invoke("folders_tree"),
};
