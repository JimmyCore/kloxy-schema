// Befehle für Prüfen und Simulation: Kennbuchstaben, Firmenstandard, Kanaltexte, Rohrnetz, Schema einschalten,
// Revisionen auf dem Blatt, Revisions-PDF und SVG. Typen entsprechen den Serialize-Strukturen in
// `crates/kxcore/src/{checks,standard,sim,revview}.rs`; die Tauri-Seite steht in `src-tauri/src/cmds_check.rs`.
// Geändert wird über die Kernbefehle (`proj.designations.apply`, …) oder über Antworten mit `CommandOut`.

import type { TerminalInsert } from "../settings/ipc";
import { desktopClient } from "../desktopClient";
import type { CommandOut } from "../ipc";

const invoke = desktopClient<{
  "kxmodel :: PlacementId": number;
  "Response": ArrayBuffer | Uint8Array | number[];
  "DesigOut": DesigOut;
  "Findings": Findings;
  "CommandOut": CommandOut;
  "StdInfo": StdInfo;
  "StdRun": StdRun;
  "StdEdit": StdEdit;
  "Standard": Standard;
  "SimView": SimView;
  "SimOut": SimOut;
  "SimDevice": SimDevice;
  "SimTimer": SimTimer;
  "RevMarks": RevMarks;
  "RevCompare": RevCompare;
  "RevOpenAsk": RevOpenAsk;
}>();

// ---------------------------------------------------------------- Befunde

/** Ein Befund einer Prüfung; `idx` ist die Nummer für „Korrigieren“, `fix` die Beschriftung des Knopfs. */
export interface Finding {
  idx: number;
  rule: string;
  severity: "fehler" | "warnung" | "hinweis";
  page: number;
  objs: number[];
  at: [number, number] | null;
  text: string;
  fix: string | null;
}

export interface Findings {
  gen: number;
  items: Finding[];
  note: string;
}

export interface DesigIssue {
  ken: number;
  tag: string;
  expected: string;
  page: number;
  sym: number;
}

export interface DesigOut {
  is_project: boolean;
  profile: string;
  current: string;
  profiles: [string, string][];
  issues: DesigIssue[];
  /** Befunde der Dokumentregeln: Blattfolge, Dokumentarten, Felder im Schriftfeld */
  documents: Finding[];
  gen: number;
}

// ---------------------------------------------------------------- Firmenstandard

export interface StdInfo {
  exists: boolean;
  dir: string;
  name: string;
  version: number;
  checked_with: number;
  rules: string[];
}

export interface StdRun {
  info: StdInfo;
  gen: number;
  findings: Finding[];
  fixable: number;
  by_rule: [string, number][];
}

export interface StdText {
  kind: string;
  size: number | null;
  font: string | null;
  bold: boolean | null;
}

/** The rules (serde form of `kxsdk::standard::drawing::Standard`); unchanged fields are sent back as they are. */
export interface Standard {
  version: number;
  name: string;
  check_texts: boolean;
  texts: StdText[];
  check_wires: boolean;
  wire_width: number;
  check_grid: boolean;
  grid: number;
  check_terminals: boolean;
  terminal_tolerance: number;
  terminal_insert?: TerminalInsert | null;
  /** Keys of the settings the company fixes for its projects */
  locks: string[];
  /** Values of the settings without a field of their own, by key */
  values: Record<string, unknown>;
  check_bands: boolean;
  bands: { cable: number; device: number };
  check_tags: boolean;
  tag_profile: string;
  check_symbols: boolean;
  symbol_map: { from: string; to: string }[];
  /** Rolle → Symbol-Id, wo der Firmenstandard von der Vorgabe abweicht */
  symbol_roles: Record<string, string>;
  /** Rolle → Grösse in Prozent, wo der Firmenstandard von 100 abweicht */
  symbol_scales: Record<string, number>;
  folders: string[];
  log: { version: number; date: string; note: string }[];
}

export interface StdEdit {
  exists: boolean;
  dir: string;
  standard: Standard;
  text_kinds: [string, string][];
  profiles: [string, string][];
}

// ---------------------------------------------------------------- Schema einschalten

export interface SimGroup {
  pot: number;
  name: string;
  live: string[];
  color: string;
  objs: number[];
  focus: boolean;
}

export interface SimMark {
  color: string;
  objs: number[];
}

export interface SimPage {
  page: number;
  wires: SimGroup[];
  devices: SimMark[];
}

export interface SimFocus {
  pot: number;
  name: string;
  live: string[];
  pages: number[];
}

/** Kurzschluss: Leitungen (Objektnummern) auf einem Blatt, über die zwei Spannungen verbunden sind. */
export interface SimShortPage {
  page: number;
  objs: number[];
}

export interface SimShort {
  /** Quellen, die sich treffen (z. B. L+, 0V) */
  potentials: string[];
  /** geschlossene Schaltglieder dazwischen */
  contacts: string[];
  /** Leitungen je Blatt */
  pages: SimShortPage[];
  message: string;
  /** Text für die Meldung (z. B. „L1 – N“), falls der Kern einen liefert */
  text?: string;
}

export interface SimView {
  on: boolean;
  gen: number;
  stable: boolean;
  focus: SimFocus | null;
  pages: SimPage[];
  /** Kurzschlüsse, wenn der Kern sie meldet (sonst fehlt das Feld) */
  shorts?: SimShort[];
}

export interface SimDevice {
  sym: number;
  page: number;
  tag: string;
  state: string;
  kind: "spule" | "taster" | "schutz" | "last";
  active: boolean;
  color: string;
}

export interface SimTimer {
  sym: number;
  tag: string;
  kind: "an" | "aus";
  phase: string;
  waiting: boolean;
}

export interface SimClick {
  handled: boolean;
  message: string;
}

export interface SimOut {
  click: SimClick;
  view: SimView;
}

// ---------------------------------------------------------------- Revisionen auf dem Blatt

export interface RevMark {
  page: number;
  kind: string;
  what: string;
  new_box: [number, number, number, number] | null;
  old_box: [number, number, number, number] | null;
  manual: boolean;
}

export interface RevMarks {
  gen: number;
  id: string;
  index: string;
  open: boolean;
  marks: RevMark[];
  message: string;
}

export interface RevCompare {
  id: string;
  index: string;
  date: string;
  changes: RevMark[];
  existed: boolean;
}

export interface RevOpenAsk {
  ask: boolean;
  last_index: string;
  last_date: string;
  next_index: string;
  differs: number;
}

/** Die Antwort `ArrayBuffer`, `Uint8Array` oder Zahlenliste wird zu einem `ArrayBuffer`. */
async function bytes(cmd: "rev_old_page", args: { id: string; page: number }): Promise<ArrayBuffer> {
  const r = await invoke(cmd, args);
  if (r instanceof ArrayBuffer) return r;
  if (r instanceof Uint8Array) return r.buffer.slice(r.byteOffset, r.byteOffset + r.byteLength) as ArrayBuffer;
  return new Uint8Array(r as number[]).buffer;
}

export const check = {
  designations: (profile?: string) => invoke("designation_check", { profile }),
  chanCheck: () => invoke("chan_check"),
  chanFix: (gen: number, idx?: number) => invoke("chan_fix", { gen, idx }),
  pipeCheck: () => invoke("pipe_check"),
  deviceCheck: () => invoke("device_check"),

  stdInfo: () => invoke("std_info"),
  stdRun: () => invoke("std_run"),
  stdFix: (gen: number, idx?: number) => invoke("std_fix", { gen, idx }),
  stdGet: () => invoke("std_get"),
  stdSave: (standard: Standard, note: string) => invoke("std_save", { standard, note }),
  stdLearn: (standard: Standard) => invoke("std_learn", { standard }),

  simSet: (on: boolean) => invoke("sim_set", { on }),
  simView: () => invoke("sim_view"),
  simReset: () => invoke("sim_reset"),
  simPointer: (page: number, x: number, y: number, tol: number, force: boolean) => invoke("sim_pointer", { page, x, y, tol, force }),
  simOperate: (sym: number, page: number, force: boolean) => invoke("sim_operate", { sym, page, force }),
  simDevices: (page: number, area?: [number, number, number, number]) => invoke("sim_devices", { page, area }),
  simTimers: () => invoke("sim_timers"),
  simTimerElapsed: (sym: number) => invoke("sim_timer_elapsed", { sym }),
  simArea: () => invoke("sim_area"),

  revMarks: (id?: string) => invoke("rev_marks", { id }),
  revCompare: (id: string, page: number) => invoke("rev_compare", { id, page }),
  revOldPage: (id: string, page: number) => bytes("rev_old_page", { id, page }),
  revOpenAsk: () => invoke("rev_open_ask"),
  revPdfName: (id?: string) => invoke("rev_pdf_name", { id }),
  exportRevPdf: (path: string, id?: string) => invoke("export_rev_pdf", { path, id }),
  exportSvg: (path: string, page: number) => invoke("export_svg", { path, page }),
};
