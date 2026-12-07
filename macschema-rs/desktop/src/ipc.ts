// Befehle an den Kern (Tauri), von Hand geschrieben; die Namen entsprechen den `#[tauri::command]` in `src-tauri/src`.

import { invoke } from "@tauri-apps/api/core";

export interface PageInfo {
  num: number;
  title: string;
  paper: [number, number, number, number];
  gen: number;
  /** "prinzip", "elektro" oder "liste" */
  kind: string;
  /** Spalten des Formulars (Pfadeinteilung): Anfang, Breite, Zahl */
  columns: [number, number, number] | null;
}

export type ToolId = "select" | "line" | "point" | "place" | "feeder" | "text" | "terminal" | "multi" | "shape" | "array" | "kit" | "move" | "pipe" | "typical";

/** Zeile des Navigators: Gerät oder Aggregat mit seinen Blättern. */
export interface NavInfo {
  key: string;
  aks: string;
  title: string;
  state: "offen" | "platziert" | "abweichend";
  principle_pages: number[];
  electrical_pages: number[];
  channels: number;
  suggest: string;
  anlage: string;
}

export interface Problem {
  source: "Verbindung" | "Abgleich";
  severity: "fehler" | "warnung" | "hinweis";
  page: number;
  objs: number[];
  at: [number, number] | null;
  text: string;
}

export interface IoRow {
  anl: string;
  aggregate: string;
  code: string;
  function: string;
  device: string;
  name: string;
  page: number;
  channel: "DI" | "DO" | "AI" | "AO";
  controller: string;
  terminals: string;
}

export interface AiProvider {
  id: string;
  name: string;
  kind: string;
  url: string;
  key: "schluesselbund" | "umgebung" | "fehlt" | "nicht noetig";
  env: string;
  needs_key: boolean;
  is_default: boolean;
  kind_id: AiProviderKind;
  /** eingetragene Adresse, leer = Vorgabe des Typs (`url`) */
  base_url: string;
  enabled: boolean;
  /** kann Sprache erkennen und sprechen */
  voice: boolean;
  /** Modell der Klasse „Stark“; leer = der Anbieter bearbeitet keine Aufträge */
  strong_model: string;
}

export type AiProviderKind = "Anthropic" | "OpenAi" | "OpenAiCompatible";

export interface AiProviderPatch {
  name?: string;
  base_url?: string;
  enabled?: boolean;
  strong_model?: string;
}

export interface FormInfo {
  name: string;
  path: string;
}

export interface PageOut {
  message: string;
  info: Workspace;
}

export interface FieldDevice {
  name: string;
  pins: number;
}

/** Was die Oberfläche nach jeder Eingabe und jedem Befehl wissen muss (mscore::Flags). */
export interface Flags {
  dirty: boolean;
  can_undo: boolean;
  can_redo: boolean;
  grid_snap: boolean;
  track: boolean;
  show_grid: boolean;
  line_mode: "90" | "auto" | "45" | "frei";
  tool: ToolId;
  sel_units: number;
  /** Kennzeichnung nach Blatt und Pfad */
  tag_rule: boolean;
  /** Muster der Pfadregel, z.B. „{blatt}{bk}{pfad}“ */
  tag_pattern: string;
}

export interface Workspace {
  path: string | null;
  pages: PageInfo[];
  gen: number;
  open_ms: number;
  error: string | null;
  flags: Flags;
}

export interface CommandOut {
  ok: boolean;
  message: string;
  gen: number;
  changed: number[];
  selection: number[];
  flags: Flags;
  /** Symbol für das Schattenbild des Werkzeugs (Feldabgang: das Feldgerät) */
  ghost?: string | null;
  /** offene Verbindungsvorschläge: Blatt und Leitungen (Enter zieht sie) */
  auto_links?: [number, [number, number, number, number][]] | null;
}

export interface SymHit {
  id: string;
  name: string;
  group: string;
  principle: boolean;
  device: boolean;
  label: string;
  /** Fachgruppe (`antriebe` …) */
  fach: string;
  /** aus einer eigenen Bibliothek */
  own: boolean;
  /** Bibliothek in Worten */
  library: string;
  /** Suchwort, über das der Treffer kam (Synonym, eigenes Suchwort) */
  via: string;
  aside: boolean;
  /** Name der Familie, leer, wenn das Symbol allein steht */
  family: string;
  /** alle Varianten der Familie (dieses Symbol eingeschlossen) */
  variants: { id: string; label: string }[];
}

export interface Inspect {
  count: number;
  page: number;
  device: { tag: string; handle: number; parts: number } | null;
}

export interface AiAgent { id: number; name: string; desc: string; draw: boolean; dispatch: boolean; model: string; problem: string | null }
export interface AiItem { warn: boolean; text: string }
export interface AiMsg { who: "du" | "agent" | "system"; text: string; items: AiItem[] }
export interface AiSession {
  id: number;
  agent: number;
  title: string;
  status: AiStatus;
  msgs: AiMsg[];
  live: string;
  tokens: [number, number];
  cost: number;
  cost_unknown: boolean;
  model: string;
  pinned: boolean;
  /** Sekunden seit 1970 */
  created: number;
  updated: number;
  mode: AiMode;
  /** offene Karte, die auf dich wartet */
  card: AiCard | null;
  /** vorgemerkte Nachrichten */
  queue: string[];
  /** Kostengrenze in Dollar, 0 = keine */
  limit: number;
  plan: { text: string; done: boolean; page: number | null }[];
  /** Unterauftrag von diesem Auftrag */
  parent: number | null;
  area: [number, number, number, number] | null;
}
export type AiMode = "fragen" | "planen" | "freigabe" | "automatisch";
export type AiCard =
  | { kind: "question"; id: string; question: string; options: string[]; multi: boolean }
  | { kind: "plan"; id: string }
  | { kind: "budget"; limit: number; day: boolean }
  | { kind: "children"; id: string; children: number[] }
  | { kind: "lock"; calls: unknown[]; owner: string };
export type AiAnswer =
  | { action: "reply"; text: string }
  | { action: "run" }
  | { action: "change"; text: string }
  | { action: "discard" }
  | { action: "continue" }
  | { action: "stop" };
export type AiStatus = "bereit" | "arbeitet" | "wartet" | "fertig" | "unterbrochen";
/** Eine Zeile der Liste „Aufträge“ (`mscore::ai::tasks::TaskSummary`). */
export interface AiTask { id: number; agent: number; title: string; status: AiStatus; pinned: boolean; created: number; updated: number; cost: number; last: string; need: string; parent: number | null; mode: AiMode; steps: [number, number]; pages: string }
export interface AiProposal { session: number; agent: string; page: number; new_objects: number; removed: number; modified: number; new: number[] }
/** Ein Ort, an dem ein Agent mit einem Werkzeug gearbeitet hat (Blattkoordinaten, y nach oben). */
export interface AiPointerStep { seq: number; page: number; rect: [number, number, number, number]; point: [number, number]; path: [number, number][]; tool: string }
/** Zeiger eines Agenten, der arbeitet oder eben fertig ist. */
export interface AiPointer { session: number; agent: number; name: string; color: number; active: boolean; thinking: boolean; steps: AiPointerStep[] }
export interface AiSnapshot { rev: number; agents: AiAgent[]; sessions: AiSession[]; tasks: AiTask[]; day: { cost: number; limit: number }; notify: boolean; proposal: AiProposal | null; changed: number[]; pointers: AiPointer[]; gen: number; flags: Flags; voice_notes: string[]; goto: number | null; pages: boolean }

export interface InputEv {
  kind: "move" | "down" | "up" | "double" | "follow" | "finish" | "digit" | "cancel" | "flip" | "leave" | "dwell";
  page: number;
  x: number;
  y: number;
  tol: number;
  shift?: boolean;
  /** Alt gehalten (Fang kurz aus, ab Etappe 2) und Strg gehalten */
  alt?: boolean;
  ctrl?: boolean;
}

export interface DragOut {
  d: [number, number];
  hidden: number[];
  change: [number, [number, number, number, number]][];
  add: [[number, number, number, number], number][];
  dots: [number, [number, number]][];
  /** Leitungsbearbeitung: gewählte Stücke nicht mitzeichnen */
  wire?: boolean;
}

/** Symbol-Werkzeug: was ein Klick jetzt täte (`mscore::draw::place::PlacePlan`). */
export interface PlacePlan {
  id: string;
  /** Drehung in Vierteln (0 bis 3) und Spiegelung: bestimmt das Schattenbild */
  rot: number;
  mirror: boolean;
  /** Einfügepunkt (gefangen, mit Magnet) */
  at: [number, number];
  magnet: boolean;
  /** ein Klick trennt Leitungen auf (Einbinden) */
  bind: boolean;
  pins: { p: [number, number]; connected: boolean }[];
  /** Leitungen, in die eingebunden wird, und die Strecken, die der Klick herausnimmt */
  wires: [number, number, number, number][];
  gaps: [number, number, number, number][];
  /** Kennzeichen des Geräts (leer: keines) */
  tag: string;
  hint: string;
  /** in der anderen Drehung würde es in eine Leitung passen */
  turn: boolean;
  /** Verbindungsvorschläge für die freien Anschlüsse (erst wenn der Zeiger ruht) */
  auto: [number, number, number, number][];
}

/** Marke im Bild (`mscore::draw::linetool::LineMark`): Leitungsvorschau (`dot`, `end`, `start`, `cross`) oder Hover (`end_open`, `end_joined`, `pin_open`, `pin_joined`). */
export interface LineMark {
  p: [number, number];
  kind: "dot" | "end" | "start" | "cross" | "end_open" | "end_joined" | "pin_open" | "pin_joined";
}

export interface InputOut {
  page: number;
  hover: number[];
  selection: number[];
  /** Blatt der Auswahl (fehlt bei älteren Antworten: dann `page`) */
  sel_page?: number;
  drag: DragOut | null;
  rubber: [[number, number, number, number], boolean] | null;
  preview: [number, number, number, number][];
  snap: [number, number] | null;
  /** Erworbene Spurpunkte auf diesem Blatt (der Zeiger ruhte darauf; von dort laufen Spuren) */
  acquired?: [number, number][];
  /** Art des Fangpunkts, vom Kern (fehlt, wenn es keinen Fangpunkt gibt) */
  snap_kind?: import("./sheet/snapKind").SnapKind | null;
  /** Symbol-Werkzeug: der Plan des Klicks */
  place_plan?: PlacePlan | null;
  /** Feldabgang-Werkzeug: Einfügepunkt des Geräts, Klemmenlinie und Klemmen, die ein Klick setzte (Leitungen in `preview`) */
  feeder?: { device: [number, number]; k: number; terms: [number, number][]; row: boolean } | null;
  /** Text-Werkzeug: Stelle, an der die Oberfläche den Text erfragen soll */
  ask_text: [number, number] | null;
  /** Mehrfachleitung: markierte Anschlüsse */
  marks: [number, number][];
  tracks?: [number, number, number, number][];
  /** Hilfslinien beim Setzen und Verschieben von Geräten (gleiche Höhe, gleiche Flucht, Pfadmitte) */
  guides?: [number, number, number, number][];
  auto_links?: [number, number, number, number][];
  auto_page?: number;
  /** Griffe der gewählten Leitungen: Punkt, Art (0 Ende oder Knick, 1 Mitte) */
  handles: [[number, number], number][];
  /** Griff unter dem Zeiger (ein Klick packt ihn) */
  grip_hover?: [number, number] | null;
  /** Anhaltspunkte der gewählten Geräte: Punkt, Art (0 Anschluss, 1 Rahmenecke) */
  grips?: [[number, number], number][];
  /** Zeiger im Auswahl-Werkzeug: move (ziehbar), grip (Griff), locked (gesperrt); fehlt: Pfeil */
  cursor?: "move" | "grip" | "slide-x" | "slide-y" | "link" | "locked" | null;
  /** Feld des Schriftfelds unter dem Zeiger (Datum, Projekt, Titel, Logo): Rahmen, Name, Wert, Befehl des Dialogs */
  field?: { rect: [number, number, number, number]; label: string; value: string; cmd: string; key: string; obj_rect: [number, number, number, number]; editable: boolean } | null;
  /** Klick auf ein Feld, das sich direkt ändern lässt: die Oberfläche öffnet ein Eingabefeld darüber (Befehl `form.field`) */
  edit_field?: { rect: [number, number, number, number]; label: string; value: string; cmd: string; key: string; obj_rect: [number, number, number, number]; editable: boolean } | null;
  /** Klick auf ein Feld des Schriftfelds: diesen Befehl ausführen (öffnet Blatt-Eigenschaften, Projektdaten oder Firmenprofil) */
  open_cmd?: string | null;
  /** Reihe: Schritt und Anzahl der Kopien */
  array: [[number, number], number] | null;
  /** Doppelklick auf einen freien Text: Objekt und Text für den Änderungsdialog */
  edit_text: [number, string] | null;
  /** Doppelklick oder Strg+Klick auf einen Verweis: wohin die Ansicht springt */
  goto?: import("./ipc_edit").Goto | null;
  /** Text neben dem Zeiger (Länge und Winkel, getippte Länge) */
  hint: string | null;
  /** Leitungswerkzeug: Marken der Vorschau (Anfang, Verbindungspunkt, Ende am Anschluss, Kreuzung) */
  line_marks?: LineMark[];
  /** Auswahl-Werkzeug: Enden der Leitung und Anschlüsse des Geräts unter dem Zeiger, dazu eine Zeile Auskunft */
  hover_marks?: LineMark[];
  hover_text?: string | null;
  /** die Vorschau reicht über die Seite hinaus: ein Klick oder Loslassen würde abgelehnt (nichts neben dem Blatt) */
  off_sheet?: boolean;
  committed: number | null;
  message: string;
  core_us: number;
  flags: Flags | null;
}

/** Wie die Binärantwort ankam (ArrayBuffer = schneller IPC-Kanal, Array = JSON-Rückfall). */
export let pageTransport = "";

async function pageBytes(num: number): Promise<ArrayBuffer> {
  const r = await invoke<ArrayBuffer | Uint8Array | number[]>("page", { num });
  if (r instanceof ArrayBuffer) {
    pageTransport = "ArrayBuffer";
    return r;
  }
  if (r instanceof Uint8Array) {
    pageTransport = "Uint8Array";
    return r.buffer.slice(r.byteOffset, r.byteOffset + r.byteLength) as ArrayBuffer;
  }
  pageTransport = Array.isArray(r) ? "JSON-Array" : typeof r;
  return new Uint8Array(r as number[]).buffer;
}

/**
 * Schnelle Spur für kleine, häufige Aufträge (Tempo-Plan P5): `window.__kxPost` aus dem Startskript des Hauptfensters
 * (`startup.rs`), ~0,5 statt ~3 ms je Aufruf. Fehlt sie (gelöstes Fenster) oder antwortet sie beim ersten Mal nicht
 * innert einer Sekunde, geht alles über `invoke`. Grosse Antworten bleiben bei `invoke`, dort ist Tauri schneller.
 */
type Post = <T>(cmd: string, args: Record<string, unknown>) => Promise<T>;
let fastLane: Promise<Post | null> | null = null;

function probeFastLane(): Promise<Post | null> {
  const post = (window as unknown as { __kxPost?: Post }).__kxPost;
  if (!post) return Promise.resolve(null);
  const late = new Promise<null>((res) => setTimeout(() => res(null), 1000));
  return Promise.race([post<boolean>("bench_mode", {}).then(() => post, () => null), late]);
}

async function quick<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  if (!fastLane) fastLane = probeFastLane();
  const post = await fastLane;
  return post ? post<T>(cmd, args) : invoke<T>(cmd, args);
}

/**
 * Antwort auf eine Eingabe über die Brücke (`mscore::draw::wire::InputWire`, Tempo-Plan P5): grosse Felder, die gleich
 * sind wie in der letzten Antwort, kommen leer und stehen in `same`. Hier werden sie aus der letzten Antwort eingesetzt,
 * die Oberfläche sieht immer die ganze Antwort. Der Kern lässt nur weg, wenn `have` seine letzte Antwort ist.
 */
type InputWire = InputOut & { seq: number; same: string[] };
let lastInput: InputWire | null = null;

async function input(ev: InputEv): Promise<InputOut> {
  // eingesetzt wird aus genau der Antwort, deren Nummer mitging (auch wenn inzwischen eine andere kam)
  const prev = lastInput;
  const r = await quick<InputWire>("input", { ev, have: prev?.seq ?? 0 });
  if (prev) {
    for (const f of r.same) {
      if (f === "selection") r.selection = prev.selection;
      else if (f === "grips") r.grips = prev.grips;
      else if (f === "handles") r.handles = prev.handles;
      else if (f === "drag.hidden" && r.drag && prev.drag) r.drag.hidden = prev.drag.hidden;
    }
  }
  if (!lastInput || r.seq > lastInput.seq) lastInput = r;
  return r;
}

export const core = {
  workspace: () => invoke<Workspace>("workspace"),
  /** Ergebnis des Nachlaufs nach dem Ereignis „follow“ (verknüpfte Texte, Verweise auf anderen Blättern). */
  takeFollow: () => quick<{ message: string; changed: number[]; gen: number; flags: Flags } | null>("take_follow", {}),
  page: pageBytes,
  input,
  exec: (id: string) => invoke<CommandOut>("exec", { id }),
  choices: (kind: string, query?: string) => invoke<{ arg: string; label: string; hint: string }[]>("choices", { kind, query }),
  setPage: (num: number) => invoke<void>("set_page", { num }),
  pinOverlay: (page: number) => quick<{ pt: [number, number]; connected: boolean }[]>("pin_overlay", { page }),
  lockedFrames: (num: number) => quick<[number, number, number, number][]>("locked_frames", { num }),
  execArg: (id: string, arg: string) => invoke<CommandOut>("exec_arg", { id, arg }),
  symbols: (query: string, page: number) => invoke<SymHit[]>("symbols", { query, page }),
  symbol: async (id: string): Promise<ArrayBuffer> => {
    const r = await invoke<ArrayBuffer | Uint8Array | number[]>("symbol", { id });
    if (r instanceof ArrayBuffer) return r;
    if (r instanceof Uint8Array) return r.buffer.slice(r.byteOffset, r.byteOffset + r.byteLength) as ArrayBuffer;
    return new Uint8Array(r as number[]).buffer;
  },
  inspect: () => invoke<Inspect>("inspect"),
  navRows: () => invoke<NavInfo[]>("nav_rows"),
  problems: () => invoke<Problem[]>("problems"),
  aiProviders: () => invoke<AiProvider[]>("ai_providers"),
  aiSetKey: (provider: string, key: string) => invoke<void>("ai_set_key", { provider, key }),
  aiRemoveKey: (provider: string) => invoke<void>("ai_remove_key", { provider }),
  aiProviderAdd: (kind: AiProviderKind) => invoke<string>("ai_provider_add", { kind }),
  aiProviderRemove: (id: string) => invoke<void>("ai_provider_remove", { id }),
  aiProviderDefault: (id: string) => invoke<void>("ai_provider_default", { id }),
  aiProviderUpdate: (id: string, patch: AiProviderPatch) => invoke<void>("ai_provider_update", { id, patch }),
  /** Verbindung prüfen; `ok` und ein fertiger Satz */
  aiProviderTest: (id: string) => invoke<{ ok: boolean; message: string }>("ai_provider_test", { id }),
  pageDefaults: () => invoke<[FormInfo[], number]>("page_defaults"),
  pageNew: (num: number, title: string, form: string) => invoke<PageOut>("page_new", { num, title, form }),
  pageMove: (from: number, to: number) => invoke<PageOut>("page_move", { from, to }),
  pageRemove: (num: number) => invoke<PageOut>("page_remove", { num }),
  pagesRemove: (nums: number[]) => invoke<PageOut>("pages_remove", { nums }),
  pageInsert: (num: number, src: string, srcNum: number, title: string) => invoke<PageOut>("page_insert", { num, src, srcNum, title }),
  pagesOf: (path: string) => invoke<[number, string][]>("pages_of", { path }),
  newProject: (name: string, folder: string, template: string, form: string, title: string, discard?: boolean) => invoke<Workspace>("new_project", { name, folder, template, form, title, discard }),
  outputName: (page: number, ext: string) => invoke<string>("output_name", { page, ext }),
  exportPdf: (path: string, page: number) => invoke<number>("export_pdf", { path, page }),
  exportDxf: (path: string, page: number) => invoke<void>("export_dxf", { path, page }),
  printPdf: (page: number) => invoke<string>("print_pdf", { page }),
  ioRows: () => invoke<IoRow[]>("io_rows"),
  ioExport: (path: string) => invoke<number>("io_export", { path }),
  fieldDevices: () => invoke<FieldDevice[]>("field_devices"),
  aiSnapshot: () => invoke<AiSnapshot>("ai_snapshot"),
  aiSession: (agent: number) => invoke<number>("ai_session", { agent }),
  aiNewTask: (agent: number) => invoke<number>("ai_new_task", { agent }),
  aiOpenTask: (id: number) => invoke<number>("ai_open_task", { id }),
  aiTaskRename: (id: number, title: string) => invoke<void>("ai_task_rename", { id, title }),
  aiTaskPin: (id: number, pinned: boolean) => invoke<void>("ai_task_pin", { id, pinned }),
  aiTaskDelete: (id: number) => invoke<void>("ai_task_delete", { id }),
  aiSetMode: (session: number, mode: AiMode) => invoke<void>("ai_set_mode", { session, mode }),
  aiSetLimit: (session: number, limit: number) => invoke<void>("ai_set_limit", { session, limit }),
  aiQueueRemove: (session: number, index: number) => invoke<string>("ai_queue_remove", { session, index }),
  aiAnswer: (session: number, answer: AiAnswer, page: number) => invoke<void>("ai_answer", { session, answer, page }),
  aiSend: (session: number, text: string, page: number) => invoke<void>("ai_send", { session, text, page }),
  aiSetClock: (tzMin: number) => invoke<void>("ai_set_clock", { tzMin }),
  aiNotify: (title: string, body: string) => invoke<void>("ai_notify", { title, body }),
  aiStop: (session: number) => invoke<void>("ai_stop", { session }),
  aiReset: (session: number) => invoke<void>("ai_reset", { session }),
  aiDecide: (accept: boolean, force?: boolean) => invoke<string>("ai_decide", { accept, force: force ?? null }),
  openProject: (path: string, discard?: boolean) => invoke<Workspace>("open_project", { path, discard }),
  implemented: () => invoke<string[]>("implemented"),
  benchTarget: (page: number) => invoke<[number, number] | null>("bench_target", { page }),
  benchMode: () => invoke<boolean>("bench_mode"),
  startPage: () => invoke<number | null>("start_page"),
  benchSave: (name: string, data: Uint8Array) => invoke<void>("bench_save", data, { headers: { "x-name": name } }),
  benchLog: (line: string) => invoke<void>("bench_log", { line }),
  benchDone: (report: string) => invoke<void>("bench_done", { report }),
};
