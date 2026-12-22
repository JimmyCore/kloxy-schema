// Zustand der Oberfläche (nicht des Dokuments: das besitzt der Kern). Ein kleiner Speicher mit Selektoren,
// damit nur die Teile neu zeichnen, deren Werte sich ändern.

import { useSyncExternalStore } from "react";
import type { AiSnapshot, CheckState, FieldDevice, Flags, IoRow, NavInfo, PageInfo, Problem, ToolId } from "./ipc";
import type { SheetController } from "./sheet";
import type { SignedIn, Start } from "./users/ipc";
import { readLayoutObject, writeLayoutObject } from "./dock/store";

export type Workspace = "prinzip" | "elektro" | "sps";
export type LineMode = Flags["line_mode"];

export interface FormField {
  key: string;
  label: string;
  kind: "text" | "number" | "check" | "select";
  value: string;
  /** Auswahl: feste Werte oder eine Liste vom Kern (`choices`-Art) */
  options?: string[];
  choices?: string;
  /** Wert steht ohne `schlüssel=` im Argument (etwa `entfernen`) */
  bare?: boolean;
}
export interface FormSpec {
  title: string;
  cmd: string;
  hint?: string;
  action: string;
  fields: FormField[];
}

export interface UiState {
  /** Dateiname ohne Endung, "" = nichts geöffnet */
  docName: string;
  /** voller Pfad des Schemas ("" = nichts geöffnet): Schlüssel der gemerkten Blatt-Tabs */
  docPath: string;
  pages: PageInfo[];
  /** Blatt in der Mitte der Ansicht */
  page: number;
  ribbonOpen: boolean;
  /** linke Spalte, rechte Spalte und unterer Bereich sichtbar (welche Reiter dort stehen, sagt das Dock-Layout); die Befehlszeile bleibt */
  leftOpen: boolean;
  rightOpen: boolean;
  bottomOpen: boolean;
  ribbonTab: string;
  /** Blatt dunkel (Leitwarte) oder weiss */
  paperDark: boolean;
  /** Kern hat gemeldet, welche Befehle er kann */
  ready: boolean;
  /** Symbol-Wähler offen */
  picker: boolean;
  /** offener Dialog: "" = keiner */
  dialog: "" | "access" | "template-save" | "page-new" | "page-move" | "page-remove" | "page-insert" | "project-new" | "text-new" | "text-edit" | "unsaved" | "choose" | "form" | "gate" | "page-form" | "field-new" | "form-new" | "form-paths" | "form-areas";
  /** Text, der gerade geändert wird (Objektnummer und alter Text) */
  editText: { idx: number; text: string } | null;
  /** das rote Prüftor, das eine Begründung verlangt: was es sagt und wie es mit der Begründung weitergeht */
  gate: { message: string; again: (reason: string) => Promise<void> } | null;
  /** Ergebnis des letzten Prüflaufs */
  check: CheckState | null;
  /** Blatt, auf das sich der Dialog bezieht */
  dialogPage: number;
  /** Auswahldialog (Paket, Netz, Makro, Tauschen) */
  choice: { title: string; cmd: string; kind: string; search?: boolean; again?: boolean } | null;
  /** Formular für Befehle mit Angaben (Argument `schlüssel=wert;…`) */
  form: FormSpec | null;
  /** The window on top (name in `shell/panels/index.ts`), `null` = none */
  panel: string | null;
  /** The windows it was opened from, the lowest first: they stay open below it */
  panelStack: string[];
  /** Who is signed in; `null` until the start decided */
  user: SignedIn | null;
  /** The sign-in dialog: the start asks for a choice or for the first user; `null` = closed */
  signIn: Start | null;
  /** Zustandsbild der KI aus dem Kern */
  ai: AiSnapshot | null;
  /** Agent, dessen Auftrag die Spalte zeigt (Agentenwahl oben) */
  agent: number;
  /** Auftrag, den die KI-Spalte zeigt; `null` = der letzte des gewählten Agenten */
  aiTask: number | null;
  /** KI-Spalte zeigt die Liste der Aufträge statt des Auftrags */
  aiList: boolean;
  lineMode: LineMode;
  tool: ToolId;
  gridSnap: boolean;
  track: boolean;
  showGrid: boolean;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  zoom: number;
  pointer: { page: number; x: number; y: number } | null;
  selection: number;
  selectionKey: string;
  selectionGeneration: number;
  /** Auswahl in Einheiten (ein Gerät zählt einmal) */
  selectionUnits: number;
  /** Kennzeichnung nach Blatt und Pfad (Kern-Schalter) */
  tagRule: boolean;
  tagPattern: string;
  selectionPage: number;
  /** letzte Meldung in der Befehlszeile */
  message: string;
  lastCommand: string | null;
  /** Projektsicht aus dem Kern: Navigatorzeilen, Befunde, Feldgeräte */
  nav: NavInfo[];
  problems: Problem[];
  fieldDevices: FieldDevice[];
  io: IoRow[];
  /** Steuergerät, auf das die E/A-Tabelle filtert ("" = alle) */
  ioController: string;
}

type Panels = Pick<UiState, "leftOpen" | "rightOpen" | "bottomOpen">;

/** Welche Seitenspalten offen sind, aus dem Browserspeicher (`sg.layout`; ohne Speicher: offen). Der untere Bereich startet
 *  immer eingeklappt (mehr Zeichenfläche); der Zähler der Befunde in der Statusleiste öffnet ihn. */
function readPanels(): Panels {
  const o = readLayoutObject();
  return { leftOpen: o.leftOpen !== false, rightOpen: o.rightOpen !== false, bottomOpen: false };
}

const initial: UiState = {
  docName: "",
  docPath: "",
  pages: [],
  page: 0,
  ribbonOpen: true,
  ...readPanels(),
  ribbonTab: "start",
  paperDark: true,
  ready: false,
  picker: false,
  dialog: "",
  dialogPage: 0,
  choice: null,
  form: null,
  panel: null,
  panelStack: [],
  user: null,
  signIn: null,
  editText: null,
  gate: null,
  check: null,
  ai: null,
  agent: 1,
  aiTask: null,
  aiList: false,
  lineMode: "90",
  tool: "select",
  gridSnap: true,
  track: true,
  showGrid: false,
  dirty: false,
  canUndo: false,
  canRedo: false,
  zoom: 1,
  pointer: null,
  selection: 0,
  selectionKey: "",
  selectionGeneration: 0,
  selectionUnits: 0,
  tagRule: false,
  tagPattern: "{blatt}{bk}{pfad}",
  selectionPage: -1,
  message: "",
  lastCommand: null,
  nav: [],
  problems: [],
  fieldDevices: [],
  io: [],
  ioController: "",
};

type Listener = () => void;

class Store {
  private state: UiState = initial;
  private listeners = new Set<Listener>();
  get = () => this.state;
  set = (patch: Partial<UiState>) => {
    let changed = false;
    for (const k of Object.keys(patch) as (keyof UiState)[]) {
      if (this.state[k] !== patch[k]) {
        changed = true;
        break;
      }
    }
    if (!changed) return;
    this.state = { ...this.state, ...patch };
    for (const l of this.listeners) l();
  };
  subscribe = (l: Listener) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };
}

export const store = new Store();

/** Bereiche ein- oder ausklappen und die Wahl merken (gilt beim nächsten Start wieder). */
export function setPanels(patch: Partial<Panels>) {
  store.set(patch);
  const s = store.get();
  // ein gelöstes Fenster schreibt nicht: das Hauptfenster bekommt die Wahl über die Brücke und merkt sie selbst
  writeLayoutObject({ leftOpen: s.leftOpen, rightOpen: s.rightOpen, bottomOpen: s.bottomOpen });
}

export function useUi<T>(select: (s: UiState) => T): T {
  return useSyncExternalStore(store.subscribe, () => select(store.get()));
}

/** Zustand aus dem Kern übernehmen (nach jeder Eingabe und jedem Befehl). */
export function applyFlags(f: Flags | null | undefined) {
  if (!f) return;
  for (const c of view.all) c.setShowGrid(f.show_grid);
  store.set({ dirty: f.dirty, canUndo: f.can_undo, canRedo: f.can_redo, gridSnap: f.grid_snap, track: f.track, showGrid: f.show_grid, lineMode: f.line_mode, tool: f.tool, selectionUnits: f.sel_units, tagRule: f.tag_rule, tagPattern: f.tag_pattern, check: f.check ?? null });
}

/**
 * Die Blattansichten: `sheet` ist die aktive (der sichtbare Blatt-Tab, auf sie beziehen sich Befehle), `all` alle Tabs
 *. Was für alle gilt (geänderte Blätter, Blattliste, Auswahl, Raster, Vorlage), geht an `all`.
 */
export const view: { sheet: SheetController | null; all: SheetController[] } = { sheet: null, all: [] };

/** Geänderte Blätter in allen Ansichten neu laden, ausser in `except` (hat es schon selbst getan). */
export function refreshSheets(changed: number[], gen: number, except?: SheetController) {
  const current = store.get();
  if (current.selection && changed.includes(current.selectionPage)) store.set({ selectionGeneration: gen });
  for (const c of view.all) if (c !== except) c.refresh(changed, gen);
}

/** Only the symbol filter and favourites depend on the active tool family. */
export function symbolSet(s: UiState): Workspace {
  if (s.ribbonTab === "module") return "sps";
  if (s.ribbonTab === "anlage") return "prinzip";
  if (s.ribbonTab === "elektro" || s.ribbonTab === "klemmen") return "elektro";
  return s.pages.find((p) => p.num === s.page)?.kind === "prinzip" ? "prinzip" : "elektro";
}
