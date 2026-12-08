// Calls into the core (Tauri), written by hand; the names match the `#[tauri::command]` in `src-tauri/src`.

import { invoke } from "@tauri-apps/api/core";

export interface PageInfo {
  num: number;
  title: string;
  paper: [number, number, number, number];
  gen: number;
  /** "prinzip", "elektro" or "liste" */
  kind: string;
  /** Columns of the form (path division): start, width, count */
  columns: [number, number, number] | null;
}

export type ToolId = "select" | "line" | "point" | "place" | "feeder" | "text" | "terminal" | "multi" | "shape" | "array" | "kit" | "move" | "pipe" | "typical";

/** Navigator row: device or aggregate with its sheets. */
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
  source: "Verbindung" | "Blattaufbau" | "Abgleich";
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
  /** entered address, empty = default of the kind (`url`) */
  base_url: string;
  enabled: boolean;
  /** can recognise and speak speech */
  voice: boolean;
  /** model of the "strong" class; empty = the provider takes no tasks */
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

/** What the UI needs to know after every input and command (kxcore::Flags). */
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
  /** tags by sheet and path */
  tag_rule: boolean;
  /** pattern of the path rule, e.g. "{blatt}{bk}{pfad}" */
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
  /** symbol for the tool's ghost (field feeder: the field device) */
  ghost?: string | null;
  /** open connection proposals: sheet and wires (Enter draws them) */
  auto_links?: [number, [number, number, number, number][]] | null;
}

export interface SymHit {
  id: string;
  name: string;
  group: string;
  principle: boolean;
  device: boolean;
  label: string;
  /** subject group (`antriebe` …) */
  fach: string;
  /** from an own library */
  own: boolean;
  /** library in words */
  library: string;
  /** search word that produced the hit (synonym, own search word) */
  via: string;
  aside: boolean;
  /** family name, empty when the symbol stands alone */
  family: string;
  /** all variants of the family (this symbol included) */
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
  /** seconds since 1970 */
  created: number;
  updated: number;
  mode: AiMode;
  /** open card waiting for the user */
  card: AiCard | null;
  /** queued messages */
  queue: string[];
  /** cost limit in dollars, 0 = none */
  limit: number;
  plan: { text: string; done: boolean; page: number | null }[];
  /** sub-task of this task */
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
/** One row of the task list (`kxcore::ai::tasks::TaskSummary`). */
export interface AiTask { id: number; agent: number; title: string; status: AiStatus; pinned: boolean; created: number; updated: number; cost: number; last: string; need: string; parent: number | null; mode: AiMode; steps: [number, number]; pages: string }
export interface AiProposal { session: number; agent: string; page: number; new_objects: number; removed: number; modified: number; new: number[] }
/** A place where an agent worked with a tool (sheet coordinates, y up). */
export interface AiPointerStep { seq: number; page: number; rect: [number, number, number, number]; point: [number, number]; path: [number, number][]; tool: string }
/** Pointer of an agent that is working or just finished. */
export interface AiPointer { session: number; agent: number; name: string; color: number; active: boolean; thinking: boolean; steps: AiPointerStep[] }
export interface AiSnapshot { rev: number; agents: AiAgent[]; sessions: AiSession[]; tasks: AiTask[]; day: { cost: number; limit: number }; notify: boolean; proposal: AiProposal | null; changed: number[]; pointers: AiPointer[]; gen: number; flags: Flags; voice_notes: string[]; goto: number | null; pages: boolean }

export interface InputEv {
  kind: "move" | "down" | "up" | "double" | "follow" | "finish" | "digit" | "cancel" | "flip" | "leave" | "dwell";
  page: number;
  x: number;
  y: number;
  tol: number;
  shift?: boolean;
  /** Alt held (snap briefly off) and Ctrl held */
  alt?: boolean;
  ctrl?: boolean;
}

export interface DragOut {
  d: [number, number];
  hidden: number[];
  change: [number, [number, number, number, number]][];
  add: [[number, number, number, number], number][];
  dots: [number, [number, number]][];
  /** wire editing: do not draw the selected pieces */
  wire?: boolean;
}

/** Symbol tool: what a click would do now (`kxcore::draw::place::PlacePlan`). */
export interface PlacePlan {
  id: string;
  /** rotation in quarters (0 to 3) and mirroring: shape the ghost */
  rot: number;
  mirror: boolean;
  /** insertion point (snapped, with magnet) */
  at: [number, number];
  magnet: boolean;
  /** a click splits wires (binding in) */
  bind: boolean;
  pins: { p: [number, number]; connected: boolean }[];
  /** wires bound into, and the stretches the click removes */
  wires: [number, number, number, number][];
  gaps: [number, number, number, number][];
  /** device tag (empty: none) */
  tag: string;
  hint: string;
  /** in the other rotation it would fit into a wire */
  turn: boolean;
  /** connection proposals for the free pins (only once the pointer rests) */
  auto: [number, number, number, number][];
}

/** Mark in the picture (`kxcore::draw::linetool::LineMark`): wire preview (`dot`, `end`, `start`, `cross`) or hover (`end_open`, `end_joined`, `pin_open`, `pin_joined`). */
export interface LineMark {
  p: [number, number];
  kind: "dot" | "end" | "start" | "cross" | "end_open" | "end_joined" | "pin_open" | "pin_joined";
}

export interface InputOut {
  page: number;
  hover: number[];
  selection: number[];
  /** sheet of the selection (missing in older answers: then `page`) */
  sel_page?: number;
  drag: DragOut | null;
  rubber: [[number, number, number, number], boolean] | null;
  preview: [number, number, number, number][];
  snap: [number, number] | null;
  /** acquired track points on this sheet (the pointer rested there; tracks run from them) */
  acquired?: [number, number][];
  /** kind of snap point, from the core (missing when there is none) */
  snap_kind?: import("./sheet/snapKind").SnapKind | null;
  /** symbol tool: the plan of the click */
  place_plan?: PlacePlan | null;
  /** field feeder tool: device insertion point, terminal line and the terminals a click would set (wires in `preview`) */
  feeder?: { device: [number, number]; k: number; terms: [number, number][]; row: boolean } | null;
  /** text tool: where the UI asks for the text */
  ask_text: [number, number] | null;
  /** multi-wire: marked pins */
  marks: [number, number][];
  tracks?: [number, number, number, number][];
  /** guide lines when placing and moving devices (same height, same alignment, path centre) */
  guides?: [number, number, number, number][];
  auto_links?: [number, number, number, number][];
  auto_page?: number;
  /** grips of the selected wires: point, kind (0 end or bend, 1 middle) */
  handles: [[number, number], number][];
  /** grip under the pointer (a click takes it) */
  grip_hover?: [number, number] | null;
  /** handle points of the selected devices: point, kind (0 pin, 1 frame corner) */
  grips?: [[number, number], number][];
  /** cursor in the select tool: move (draggable), grip, locked; missing: arrow */
  cursor?: "move" | "grip" | "slide-x" | "slide-y" | "link" | "locked" | null;
  /** title block field under the pointer (date, project, title, logo): frame, name, value, dialog command */
  field?: { rect: [number, number, number, number]; label: string; value: string; cmd: string; key: string; obj_rect: [number, number, number, number]; editable: boolean } | null;
  /** click on a field that can be changed directly: the UI opens an input over it (command `form.field`) */
  edit_field?: { rect: [number, number, number, number]; label: string; value: string; cmd: string; key: string; obj_rect: [number, number, number, number]; editable: boolean } | null;
  /** click on a title block field: run this command (opens sheet properties, project data or company profile) */
  open_cmd?: string | null;
  /** array: step and number of copies */
  array: [[number, number], number] | null;
  /** double click on a free text: object and text for the edit dialog */
  edit_text: [number, string] | null;
  /** double click or Ctrl+click on a reference: where the view jumps */
  goto?: import("./ipc_edit").Goto | null;
  /** text next to the pointer (length and angle, typed length) */
  hint: string | null;
  /** line tool: preview marks (start, junction, end at a pin, crossing) */
  line_marks?: LineMark[];
  /** select tool: wire ends and device pins under the pointer, plus one line of information */
  hover_marks?: LineMark[];
  hover_text?: string | null;
  /** the preview reaches beyond the page: a click or release would be refused (nothing next to the sheet) */
  off_sheet?: boolean;
  committed: number | null;
  message: string;
  core_us: number;
  flags: Flags | null;
}

/** How the binary answer arrived (ArrayBuffer = fast IPC channel, Array = JSON fallback). */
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
 * Fast lane for small, frequent calls: `window.__kxPost` from the main window's start script (`startup.rs`),
 * ~0.5 instead of ~3 ms per call. When it is missing (detached window) or does not answer the first call within a
 * second, everything goes through `invoke`. Large answers stay with `invoke`, where Tauri is faster.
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
 * Answer to an input over the bridge (`kxcore::draw::wire::InputWire`): large fields equal to the last answer come
 * empty and are listed in `same`. They are filled in here from the last answer, so the UI always sees the whole
 * answer. The core leaves fields out only when `have` is its last answer.
 */
type InputWire = InputOut & { seq: number; same: string[] };
let lastInput: InputWire | null = null;

async function input(ev: InputEv): Promise<InputOut> {
  // fill in from exactly the answer whose number was sent (even if another came in the meantime)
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
  /** Result of the follow-up after the "follow" event (linked texts, references on other sheets). */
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
  /** Test the connection; `ok` and a finished sentence */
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
