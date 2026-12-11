// Befehle für Einstellungen, Kontextmenü, Typical, Aggregat umbenennen und den Ordnerbaum der Blätter. Die Typen
// entsprechen den Serialize-Strukturen in `crates/kxcore/src/{settings,context,plantcmd}.rs`; die Tauri-Seite steht in
// `src-tauri/src/cmds_settings.rs`. Geändert wird über die Kernbefehle (`execKernel`): `app.settings`, `pr.typical`,
// `pr.rename`, `proj.folders` …; hier steht nur, was die Fenster lesen.

import { invoke } from "@tauri-apps/api/core";

// ---------------------------------------------------------------- Einstellungen

export interface UiSettings {
  /** 0 = wie das System, 1 = hell, 2 = dunkel */
  theme_mode: number;
  /** Blattfarbe am Bildschirm: 0 = hell, 1 = dunkel, 2 = wie die Oberfläche */
  paper: number;
  scroll: "fliessend" | "seite";
  /** Farbschema der Oberfläche (Dracula ist immer dunkel) */
  scheme: "standard" | "feldbus" | "dracula";
}

export type GridStyle = "punkte" | "kreuze" | "linien";

/** Fadenkreuz in den Zeichenwerkzeugen: klein am Fangpunkt, über die ganze Ansicht, oder aus (Windows-Zeiger) */
export type Crosshair = "klein" | "ganz" | "aus";

export interface SheetSettings {
  /** Punkte; 0 = die Weite des Blatts */
  grid: number;
  grid_style: GridStyle;
  crosshair: Crosshair;
  /** Fangradius in Bildschirmpixeln (4 bis 30) */
  snap_radius_px: number;
  /** Fleck aus Rasterpunkten um das Fadenkreuz, solange das Raster aus ist */
  local_grid: boolean;
  pin_snap: boolean;
  auto_dots: boolean;
  track: boolean;
  show_paths: boolean;
  pins_always: boolean;
  retag: boolean;
  /** Aufziehrahmen von rechts nach links wählt alles Berührte (AutoCAD); aus: nur ganz Umschlossenes */
  crossing_select: boolean;
  /** Hilfslinien beim Setzen und Verschieben von Geräten */
  align_guides: boolean;
  /** Ein EWF-Projekt öffnet als sein kloxy-Zwilling (`<Name>.kxs` daneben), Speichern schreibt das EWF-Projekt zurück */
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

/** Vorgaben für neue KI-Aufträge (Einstellungen › KI). */
export interface TaskSettings {
  mode: "fragen" | "planen" | "freigabe" | "automatisch";
  plan_multi: boolean;
  allow_auto: boolean;
  /** Dollar je Auftrag, 0 = keine Grenze */
  cost_limit: number;
  /** Dollar je Tag über alle Aufträge, 0 = keine Grenze */
  day_limit: number;
  /** Windows-Benachrichtigung, wenn ein Auftrag fertig ist oder dich braucht */
  notify: boolean;
}

export interface Settings {
  format: number;
  ui: UiSettings;
  sheet: SheetSettings;
  paths: PathSettings;
  symbols: { favs: string[]; recent: string[] };
  tasks: TaskSettings;
}

/** Was wirklich gilt, wenn ein Ordner leer (= Vorgabe) ist. */
export interface Resolved {
  file: string;
  company: string;
  catalog: string;
  media: string;
  forms: string;
  articles: string;
  libraries: string[];
  /** gewählte Ordner, die es nicht gibt (es gilt die Vorgabe) */
  missing: string[];
}

/** Ein Teilobjekt in der Form von `Settings`. */
export type SettingsPatch = { [K in keyof Settings]?: Settings[K] extends object ? Partial<Settings[K]> : Settings[K] };

// ---------------------------------------------------------------- Kontextmenü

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
  /** Befehl-Id; `ui.…` = Handlung der Oberfläche */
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

// ---------------------------------------------------------------- Typical, Umbenennen, Ordner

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
  get: () => invoke<Settings>("settings_get"),
  resolved: () => invoke<Resolved>("settings_resolved"),
  set: (patch: SettingsPatch) => invoke<Settings>("settings_set", { patch }),
  context: (page: number, x: number, y: number, tol: number) => invoke<ContextMenu>("context_items", { page, x, y, tol }),
  typicalList: () => invoke<TypicalList>("typical_list"),
  renameInfo: () => invoke<RenameInfo>("rename_info"),
  renamePreview: (id: number, num: string | null, name: string | null) => invoke<RenamePreview>("rename_preview", { id, num, name }),
  foldersTree: () => invoke<FolderTree>("folders_tree"),
};
