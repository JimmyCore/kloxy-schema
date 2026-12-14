// Read models and patches for the settings and project dialogs.

import { invoke } from "@tauri-apps/api/core";
import type { CommandOut } from "../ipc";
import { withViews } from "./settingsLogic";

// ---------------------------------------------------------------- Settings

export interface UiSettings {
  /** 0 = system, 1 = light, 2 = dark */
  theme_mode: number;
  /** Sheet colour on screen: 0 = light, 1 = dark, 2 = follow UI */
  paper: number;
  scroll: "fliessend" | "seite";
  /** UI colour scheme (Dracula is always dark) */
  scheme: "standard" | "feldbus" | "dracula";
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
  /** Open an EWF project through its kloxy twin and write back to EWF on save */
  work_on_kloxy: boolean;
}

export interface PathSettings {
  libraries: string[];
  forms_dir: string;
  template_project: string;
  articles_dir: string;
  catalog_dir: string;
  media_dir: string;
  company_dir: string;
  catalog_manager: boolean;
  standard_manager: boolean;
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

export interface TerminalNumbering {
  effective: { value: TerminalInsert; origin: SettingOrigin; locked: boolean };
  project: string | null;
}

export type SettingScope = "user" | "company" | "project";
export type SettingLevel = "basis" | "experte";
export type SettingOrigin = "default" | "user" | "company" | "project";

/** The kind of value of a setting, and with it its control. */
export type SettingKind =
  | { type: "switch" }
  | { type: "choice"; options: { value: string; label: string }[] }
  | { type: "number"; min: number; max: number; presets: number[]; automatic: { value: number; label: string } | null }
  | { type: "text" }
  | { type: "pattern"; placeholders: string[] }
  | { type: "path" }
  | { type: "list" }
  | { type: "record"; name: string };

/** A setting of the registry with its value in the layers. */
export interface SettingDef {
  key: string;
  area: string;
  level: SettingLevel;
  label: string;
  help: string;
  synonyms: string[];
  scopes: SettingScope[];
  lockable: boolean;
  effect: "view" | "new_work" | "existing_sheets";
  unit: string;
  kind: SettingKind;
  default: unknown;
  /** what applies, and where it comes from */
  value: unknown;
  origin: SettingOrigin;
  locked: boolean;
  /** what the company layer holds on its own */
  company: unknown;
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

/** Effective paths when the configured folder is empty. */
export interface Resolved {
  file: string;
  company: string;
  catalog: string;
  media: string;
  forms: string;
  articles: string;
  libraries: string[];
  /** Missing configured folders fall back to defaults */
  missing: string[];
}

/** Only persisted values can be patched. */
export type SettingsPatch = { [K in keyof SettingValues]?: SettingValues[K] extends object ? Partial<SettingValues[K]> : SettingValues[K] };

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
  roots: FolderNode[];
  unsorted: FolderPage[];
  pages: FolderPage[];
  missing: number;
}

export const settingsIpc = {
  list: (simple: boolean, query: string) => invoke<SettingDef[]>("setting_list", { simple, query }),
  setValue: (key: string, scope: SettingScope, value: unknown, note: string) => invoke<CommandOut>("setting_set", { key, scope, value, note }),
  lock: (key: string, on: boolean) => invoke<CommandOut>("setting_lock", { key, on }),
  terminalNumbering: () => invoke<TerminalNumbering>("terminal_numbering_get"),
  setTerminalNumbering: (project: string, value: TerminalInsert | null) => invoke<CommandOut>("terminal_numbering_set", { project, value }),
  get: async () => withViews(await invoke<RawSettings>("settings_get")),
  resolved: () => invoke<Resolved>("settings_resolved"),
  set: async (patch: SettingsPatch) => withViews(await invoke<RawSettings>("settings_set", { patch })),
  context: (page: number, x: number, y: number, tol: number) => invoke<ContextMenu>("context_items", { page, x, y, tol }),
  typicalList: () => invoke<TypicalList>("typical_list"),
  renameInfo: () => invoke<RenameInfo>("rename_info"),
  renamePreview: (id: number, num: string | null, name: string | null) => invoke<RenamePreview>("rename_preview", { id, num, name }),
  foldersTree: () => invoke<FolderTree>("folders_tree"),
};
