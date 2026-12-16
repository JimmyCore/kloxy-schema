// Logic of the check windows without React or DOM: the company-standard form and the rules built from it, revision
// labels, the simulation texts and the geometry of the side-by-side comparison.

import type { RevMark, SimDevice, SimFocus, Standard, StdEdit } from "./ipc";
import type { RevRow } from "../project/ipc";
import type { RoleRow } from "../symbols/ipc";

type Box = [number, number, number, number];

/** `2026-12-09` as `09.12.26`; anything else stays as it is. */
export function fmtDate(d: string): string {
  const p = d.split("-");
  return p.length === 3 && p[0].length === 4 ? `${p[2]}.${p[1]}.${p[0].slice(2)}` : d;
}

/** A revision in a list: `Index B, 09.12.26, Title`. */
export function revLabel(r: { index: string; date: string; title: string }): string {
  return `Index ${r.index}, ${fmtDate(r.date)}${r.title ? `, ${r.title}` : ""}`;
}

/** The released revisions, oldest first as the core lists them. */
export function frozenRevs(revisions: RevRow[]): RevRow[] {
  return revisions.filter((r) => r.frozen);
}

/** Id of the newest released revision, empty when there is none. */
export function lastFrozenId(revisions: RevRow[]): string {
  const fr = frozenRevs(revisions);
  return fr[fr.length - 1]?.id ?? "";
}

/** Page number from an input field: a positive integer, otherwise `null`. */
export function parsePage(text: string): number | null {
  const n = Number(text);
  return Number.isFinite(n) && n > 0 ? n : null;
}

/** An input for a page number takes at most five digits. */
export const isPageInput = (t: string) => /^\d{0,5}$/.test(t);

// ------------------------------------------------------------------ Company standard form

/** The rules as text fields (numbers stay text while the user types). */
export interface RulesForm {
  e: StdEdit;
  draft: Standard;
  sizes: string[];
  fonts: string[];
  /** per text kind: 0 any, 1 normal, 2 bold */
  bold: number[];
  wire: string;
  grid: string;
  tol: string;
  cable: string;
  device: string;
  folders: string;
  map: [string, string][];
  /** role -> chosen symbol id; missing or empty: the default */
  roles: Record<string, string>;
  /** role -> size in percent; missing: the library size */
  scales: Record<string, number>;
  note: string;
}

const ntext = (v: number | null | undefined) => (v === null || v === undefined ? "" : String(v));

/** Form fields from the stored rules. */
export function toForm(e: StdEdit, note = "", s = e.standard): RulesForm {
  const t = (k: string) => s.texts.find((x) => x.kind === k);
  return {
    e,
    draft: s,
    sizes: e.text_kinds.map(([k]) => ntext(t(k)?.size)),
    fonts: e.text_kinds.map(([k]) => t(k)?.font ?? ""),
    bold: e.text_kinds.map(([k]) => (t(k)?.bold === null || t(k)?.bold === undefined ? 0 : t(k)?.bold ? 2 : 1)),
    wire: ntext(s.wire_width),
    grid: ntext(s.grid),
    tol: ntext(s.terminal_tolerance),
    cable: ntext(s.bands.cable),
    device: ntext(s.bands.device),
    folders: s.folders.join("\n"),
    map: s.symbol_map.map((m) => [m.from, m.to]),
    roles: { ...(s.symbol_roles ?? {}) },
    scales: { ...(s.symbol_scales ?? {}) },
    note,
  };
}

/** Rules from the fields; an error text for invalid numbers or contradicting values. */
export function buildStandard(f: RulesForm): Standard | string {
  const parse = (t: string, what: string): number | null | string => {
    const x = t.trim().replace(",", ".");
    if (!x) return null;
    const v = Number(x);
    return Number.isFinite(v) && v > 0 ? v : `${what}: „${t}“ ist keine Zahl`;
  };
  const s: Standard = { ...f.draft, texts: [...f.draft.texts] };
  for (let i = 0; i < f.e.text_kinds.length; i++) {
    const [kind, name] = f.e.text_kinds[i];
    const size = parse(f.sizes[i], name);
    if (typeof size === "string") return size;
    const style = { kind, size, font: f.fonts[i].trim() || null, bold: f.bold[i] === 1 ? false : f.bold[i] === 2 ? true : null };
    const at = s.texts.findIndex((x) => x.kind === kind);
    if (at >= 0) s.texts[at] = style;
    else s.texts.push(style);
  }
  const num = (t: string, what: string, def: number): number | string => {
    const v = parse(t, what);
    return typeof v === "string" ? v : v ?? def;
  };
  const w = num(f.wire, "Strichstärke", 1);
  const g = num(f.grid, "Raster", 10);
  const tol = num(f.tol, "Klemmen-Toleranz", 20);
  const cable = num(f.cable, "Kabelabstand", 40);
  const device = num(f.device, "Geräteabstand", 60);
  for (const v of [w, g, tol, cable, device]) if (typeof v === "string") return v;
  s.wire_width = w as number;
  if (s.wire_width < 1) return "Strichstärke mindestens 1 pt: dünnere Linien gelten nicht als Leitung.";
  s.grid = g as number;
  s.terminal_tolerance = tol as number;
  s.bands = { cable: cable as number, device: device as number };
  if (s.bands.device <= s.bands.cable) return "Das Feldgerät muss unter dem Kabel liegen: Geräteabstand grösser als Kabelabstand.";
  s.folders = f.folders.split("\n").map((l) => l.trim()).filter(Boolean);
  s.symbol_map = f.map.filter(([a, b]) => a.trim() && b.trim()).map(([a, b]) => ({ from: a.trim().toUpperCase(), to: b.trim().toUpperCase() }));
  // sorted like the core (BTreeMap), otherwise the form would count as changed after loading
  s.symbol_roles = Object.fromEntries(
    Object.entries(f.roles)
      .filter(([, v]) => v.trim())
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .map(([k, v]) => [k, v.trim().toUpperCase()]),
  );
  s.symbol_scales = Object.fromEntries(
    Object.entries(f.scales)
      .filter(([, v]) => v > 0 && v !== 100)
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)),
  );
  return s;
}

/** Key of the numbering rule in the company's locks. */
export const TERMINAL_INSERT = "numbering.terminal_insert";

/** The locks with `key` fixed or freed. */
export function setLock(locks: readonly string[], key: string, on: boolean): string[] {
  const rest = locks.filter((k) => k !== key);
  return on ? [...rest, key].sort() : rest;
}

/** The form differs from what is stored (or is invalid, which blocks saving anyway). */
export function isDirty(built: Standard | string, f: RulesForm): boolean {
  return typeof built === "string" || JSON.stringify(built) !== JSON.stringify(f.e.exists ? f.e.standard : null);
}

/** What a role row shows: the picked symbol, else the default; whether the pick is missing from the choices. */
export function roleView(r: Pick<RoleRow, "key" | "default" | "choices">, roles: Record<string, string>): { pick: string; shown: string; foreign: boolean } {
  const pick = roles[r.key] ?? "";
  return { pick, shown: pick || r.default?.id || "", foreign: !!pick && !r.choices.some((c) => c.id === pick) };
}

// ------------------------------------------------------------------ Simulation

/** The help line of the simulation window. */
export function simHint(on: boolean, focus: SimFocus | null | undefined): string {
  if (!on) return "Färbt die Leitungen nach Spannung. Klick auf Taster, Schalter oder Sicherung schaltet, Alt+Klick erzwingt einen Kontakt, Klick auf eine Leitung zeigt ihr Potential auf allen Blättern.";
  if (!focus) return "Klick auf eine Leitung zeigt ihr Potential über alle Blätter.";
  return `Potential ${focus.name || "(ohne Namen)"}, ${focus.live.length ? `Spannung von ${focus.live.join("/")}` : "spannungslos"}, Blätter ${focus.pages.join(", ")}`;
}

/** Tooltip of a device row. */
export function simDeviceTitle(kind: SimDevice["kind"]): string {
  if (kind === "spule") return "Die Spule folgt dem Stromkreis (Alt+Klick erzwingt einen Kontakt)";
  if (kind === "last") return "Die Last folgt dem Stromkreis";
  return "Klick schaltet, Alt+Klick erzwingt den Kontakt";
}

/** Name of a device kind in the list. */
export function simKindLabel(kind: SimDevice["kind"]): string {
  return kind === "spule" ? "Spule" : kind === "taster" ? "Taster" : kind === "schutz" ? "Schutz" : "Last";
}

// ------------------------------------------------------------------ Revisions in the sheet and comparison

/** Centre of a box. */
export const centre = (b: Box): [number, number] => [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];

/** Where a mark in the list leads: its page, and the box to focus when it has one (grown by 5). */
export function markTarget(m: Pick<RevMark, "page" | "new_box" | "old_box">): { page: number; box: Box | null } {
  const b = m.new_box ?? m.old_box;
  return { page: m.page, box: b ? [b[0] - 5, b[1] - 5, b[2] + 5, b[3] + 5] : null };
}

export type CompareMode = "fit" | "1" | "2";

/** Zoom of the comparison: the whole page across the box (at least 200 px wide), or 100 %, or 200 %. */
export function compareZoom(mode: CompareMode, boxWidth: number, paperWidth: number): number {
  if (mode === "1") return 1;
  if (mode === "2") return 2;
  return Math.max(200, boxWidth - 4) / paperWidth;
}

/** Box of a change on one side of the comparison: its own box, else the one of the other side. */
export function sideBox(c: Pick<RevMark, "old_box" | "new_box">, side: "old" | "cur"): Box | null {
  return side === "old" ? c.old_box ?? c.new_box : c.new_box ?? c.old_box;
}

/** Whether the change has a box of its own on this side (otherwise its cloud is drawn dashed). */
export const hasOwnBox = (c: Pick<RevMark, "old_box" | "new_box">, side: "old" | "cur") => (side === "old" ? !!c.old_box : !!c.new_box);

/** Canvas rectangle of a box on a page `ph` high at zoom `z`, with a margin of `m` page units (the canvas y axis points down). */
export function cloudRect(b: Box, ph: number, z: number, m = 5): { x0: number; y0: number; x1: number; y1: number } {
  return { x0: (b[0] - m) * z, x1: (b[2] + m) * z, y0: (ph - (b[3] + m)) * z, y1: (ph - (b[1] - m)) * z };
}

/** Corner radius of a cloud: grows with its size between 6 and 14. */
export function cloudRadius(r: { x0: number; y0: number; x1: number; y1: number }): number {
  return Math.max(6, Math.min(14, (r.x1 - r.x0 + (r.y1 - r.y0)) / 12));
}

/** Scroll position that centres a box in a scroll area. */
export function aimScroll(b: Box, ph: number, z: number, areaW: number, areaH: number): { left: number; top: number } {
  return { left: ((b[0] + b[2]) / 2) * z - areaW / 2, top: (ph - (b[1] + b[3]) / 2) * z - areaH / 2 };
}
