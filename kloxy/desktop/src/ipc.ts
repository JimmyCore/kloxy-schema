// Calls into the core (Tauri), written by hand; the names match the `#[tauri::command]` in `src-tauri/src`.

import { invoke } from "@tauri-apps/api/core";
import type { Commands } from "./commands.generated";
import { coreAi } from "./ai/ipcSession";
import { coreBench } from "./benchIpc";
import { input, pageBytes, quick } from "./transport";

export type {
  AiAgent,
  AiAnswer,
  AiCard,
  AiItem,
  AiMode,
  AiMsg,
  AiPointer,
  AiPointerStep,
  AiProposal,
  AiProvider,
  AiProviderKind,
  AiProviderPatch,
  AiSession,
  AiSnapshot,
  AiStatus,
  AiTask,
} from "./ai/ipcSession";
export { pageTransport } from "./transport";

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

export interface FormInfo {
  name: string;
  path: string;
}

/** What drawing a sheet on another form does to it. */
export interface SwapEffect {
  page: number;
  outside: number[];
  moved: { symbol: number; tag: string; from: string; to: string }[];
  references: number;
}

export interface FormPreview {
  form: string;
  sheets: SwapEffect[];
}

/** A list area of a form and the lists it is for (none: every list). */
export interface AreaFor {
  area: { rect: [number, number, number, number]; header_size: number; size: number; header_gap: number; row_height: number };
  lists?: string[];
}

/** The open form file, as the form editor shows it. */
export interface FormState {
  open: boolean;
  path: string;
  first: number;
  count: number;
  missing: string[];
  list_areas: AreaFor[];
  lists: [string, string][];
}

export interface FieldChoice {
  code: string;
  label: string;
  group: string;
}

export type Paper = "a3_landscape" | "a4_portrait";
export type TitleStyle = "Band" | "Block" | "Leiste";

export interface FormPreset {
  paper: Paper;
  title: TitleStyle;
  first: number;
  count: number;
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
  /** Ergebnis des letzten Prüflaufs, der mit dem Projekt liegt */
  check: CheckState | null;
}

/** Was die Statusleiste vom letzten Prüflauf zeigt. */
export interface CheckState {
  pipeline: string;
  trigger: "manual" | "save" | "pdf" | "print" | "release" | "write_back";
  red: boolean;
  /** Begründung, mit der ein rotes Tor trotzdem passiert wurde */
  overridden: string | null;
  counts: { error: number; warning: number; info: number };
  at: number;
}

export interface Workspace {
  path: string | null;
  pages: PageInfo[];
  gen: number;
  open_ms: number;
  error: string | null;
  /** was zum Öffnen zu sagen ist, kein Fehler (z. B. das EWF-Schema wurde ausserhalb geändert) */
  notice: string | null;
  /** Blätter, die in MacSchema und in KXS geändert wurden und auf eine Wahl warten (`twin.resolve`) */
  twin_conflicts: number;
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
  ask_field: [number, number] | null;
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

// Map Rust result and argument names once. The generated command map owns the signatures.
type DesktopCommands = Commands<{
  WorkspaceInfo: Workspace;
  CommandOut: CommandOut;
  Choice: { arg: string; label: string; hint: string };
  SymHit: SymHit;
  Response: ArrayBuffer | Uint8Array | number[];
  Inspect: Inspect;
  "kxplant :: lists :: NavInfo": NavInfo;
  "kxplant :: lists :: Problem": Problem;
  "kxplant :: lists :: IoRow": IoRow;
  "kxplant :: lists :: FieldDevice": FieldDevice;
  "kxplant :: structure :: FormInfo": FormInfo;
  "kxcore :: pages :: PageOut": PageOut;
  "kxcore :: pages :: FormPreview": FormPreview;
  "kxcore :: formedit :: FormState": FormState;
  "kxcore :: formedit :: FieldChoice": FieldChoice;
  "kxsdk :: api :: standard :: forms :: Preset": FormPreset;
  "kxsdk :: api :: standard :: forms :: AreaFor": AreaFor;
}>;

function call<K extends keyof DesktopCommands>(name: K, args: DesktopCommands[K][0]): Promise<DesktopCommands[K][1]> {
  return invoke(name, args);
}

export const core = {
  workspace: () => call("workspace", undefined),
  /** Result of the follow-up after the "follow" event (linked texts, references on other sheets). */
  takeFollow: () => quick<{ message: string; changed: number[]; gen: number; flags: Flags } | null>("take_follow", {}),
  /** What the write-back into the EWF project had to say, after the "written" event; empty when nothing. */
  takeWritten: () => quick<string>("take_written", {}),
  page: pageBytes,
  input,
  exec: (id: string) => call("exec", { id }),
  choices: (kind: string, query?: string) => call("choices", { kind, query: query ?? null }),
  setPage: (num: number) => call("set_page", { num }),
  pinOverlay: (page: number) => quick<{ pt: [number, number]; connected: boolean }[]>("pin_overlay", { page }),
  lockedFrames: (num: number) => quick<[number, number, number, number][]>("locked_frames", { num }),
  /** frames of the symbols on a page that belong to no device */
  looseMarks: (num: number) => quick<[number, number, number, number][]>("loose_marks", { num }),
  execArg: (id: string, arg: string) => call("exec_arg", { id, arg }),
  symbols: (query: string, page: number) => call("symbols", { query, page }),
  symbol: async (id: string): Promise<ArrayBuffer> => {
    const r = await call("symbol", { id, rot: null, mirror: null });
    if (r instanceof ArrayBuffer) return r;
    if (r instanceof Uint8Array) return r.buffer.slice(r.byteOffset, r.byteOffset + r.byteLength) as ArrayBuffer;
    return new Uint8Array(r as number[]).buffer;
  },
  inspect: () => call("inspect", undefined),
  navRows: () => call("nav_rows", undefined),
  problems: () => call("problems", undefined),
  pageDefaults: () => call("page_defaults", undefined),
  pageNew: (num: number, title: string, form: string) => call("page_new", { num, title, form }),
  pageMove: (from: number, to: number) => call("page_move", { from, to }),
  pageRemove: (num: number) => call("page_remove", { num }),
  pagesRemove: (nums: number[]) => call("pages_remove", { nums }),
  formState: () => call("form_state", undefined),
  formFields: () => call("form_fields", undefined),
  formNew: (preset: FormPreset) => call("form_new", { preset }),
  formAddField: (code: string, size: number) => call("form_add_field", { code, size }),
  formSetPaths: (first: number, count: number) => call("form_set_paths", { first, count }),
  formImportFrame: (file: string) => call("form_import_frame", { file }),
  formSetListAreas: (areas: AreaFor[]) => call("form_set_list_areas", { areas }),
  pageFormPreview: (pages: number[], form: string) => call("page_form_preview", { pages, form }),
  pageSetForm: (pages: number[], form: string) => call("page_set_form", { pages, form }),
  pageInsert: (num: number, src: string, srcNum: number, title: string) => call("page_insert", { num, src, srcNum, title }),
  pageFromTemplate: (num: number, path: string, title: string) => call("page_from_template", { num, path, title }),
  pagesOf: (path: string) => call("pages_of", { path }),
  newProject: (name: string, folder: string, template: string, form: string, title: string, discard?: boolean, format?: string, project?: boolean) => call("new_project", { name, folder, template, form, title, discard: discard ?? null, format: format ?? null, project: project ?? null }),
  outputName: (page: number, ext: string) => call("output_name", { page, ext }),
  exportPdf: (path: string, page: number, reason?: string) => call("export_pdf", { path, page, reason: reason ?? null }),
  exportDxf: (path: string, page: number) => call("export_dxf", { path, page }),
  printPdf: (page: number, reason?: string) => call("print_pdf", { page, reason: reason ?? null }),
  ioRows: () => call("io_rows", undefined),
  ioExport: (path: string) => call("io_export", { path }),
  fieldDevices: () => call("field_devices", undefined),
  openProject: (path: string, discard?: boolean) => call("open_project", { path, discard: discard ?? null }),
  implemented: () => call("implemented", undefined),
  startPage: () => call("start_page", undefined),
  ...coreAi,
  ...coreBench,
};
