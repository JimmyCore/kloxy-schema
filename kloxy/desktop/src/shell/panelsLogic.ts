// Logic of the tab contents without React or DOM: the device and aggregate rows, controller counts, the sheet list's
// drag-and-drop numbering and menu position, and the sorting and filtering of the I/O table.

import type { IoRow, NavInfo } from "../ipc";

export type NavMode = "elektro" | "prinzip";

/** Rows of the "Platz" tab (open ones first) or the "Aggregate" tab (only those with principle sheets or a suggestion). */
export function navRows(nav: NavInfo[], mode: NavMode): NavInfo[] {
  return mode === "elektro" ? [...nav].sort((a, b) => Number(b.state === "offen") - Number(a.state === "offen")) : nav.filter((r) => r.principle_pages.length > 0 || r.suggest);
}

/** Devices still to be placed. */
export const openCount = (nav: NavInfo[]) => nav.filter((r) => r.state === "offen").length;

/** The sheet a row jumps to: the electrical sheet first in "Platz", the principle sheet first in "Aggregate"; 0 for none. */
export function navTarget(r: NavInfo, mode: NavMode): number {
  return (mode === "elektro" ? r.electrical_pages[0] ?? r.principle_pages[0] : r.principle_pages[0] ?? r.electrical_pages[0]) ?? 0;
}

/** An open device with an AKS on a principle sheet starts the chain (terminals, cable, device) when clicked. */
export const startsChain = (r: NavInfo, mode: NavMode) => mode === "elektro" && r.state === "offen" && r.principle_pages.length > 0 && !!r.aks;

/** Sheet numbers of a row as `B3 B5`. */
export const pagesLabel = (pages: number[]) => pages.map((p) => `B${p}`).join(" ");

/** The label of a row: AKS, else the suggestion, else a dash. */
export const navKey = (r: Pick<NavInfo, "aks" | "suggest">) => r.aks || r.suggest || "–";

/** Group rows by plant (`anlage`, empty for none), plants sorted naturally. */
export function groupByPlant(nav: NavInfo[]): [string, NavInfo[]][] {
  const m = new Map<string, NavInfo[]>();
  for (const r of nav) m.set(r.anlage || "", [...(m.get(r.anlage || "") ?? []), r]);
  return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0], "de", { numeric: true }));
}

// ------------------------------------------------------------------ Controllers and the I/O table

export type ChannelCounts = Record<string, number>;
const CHANNELS = ["DI", "DO", "AI", "AO"] as const;

/** The controller of a channel: the part before the colon (`-A1:DI3` is `-A1`). */
export const controllerOf = (r: Pick<IoRow, "controller">) => r.controller.split(":")[0] || "ohne Steuergerät";

/** Channels per controller and kind, controllers sorted naturally. */
export function controllerCounts(io: IoRow[]): [string, ChannelCounts][] {
  const m = new Map<string, ChannelCounts>();
  for (const r of io) {
    const c = m.get(controllerOf(r)) ?? { DI: 0, DO: 0, AI: 0, AO: 0 };
    c[r.channel]++;
    m.set(controllerOf(r), c);
  }
  return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0], "de", { numeric: true }));
}

/** Counts of a controller as text, kinds without channels left out: `3 DI, 1 AO`. */
export const countsLabel = (c: ChannelCounts) => CHANNELS.filter((k) => c[k]).map((k) => `${c[k]} ${k}`).join(", ");

export type SortKey = keyof IoRow;
export interface Sort {
  key: SortKey;
  dir: 1 | -1;
}

/** Rows of one controller (`""`: all) that contain the text in any field, sorted by one column (numbers as numbers, text naturally). */
export function ioRows(io: IoRow[], ctrl: string, q: string, sort: Sort): IoRow[] {
  const needle = q.trim().toLowerCase();
  const list = io.filter((r) => (!ctrl || controllerOf(r) === ctrl) && (!needle || Object.values(r).some((v) => String(v).toLowerCase().includes(needle))));
  return list.sort((a, b) => {
    const x = a[sort.key], y = b[sort.key];
    return (typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y), "de", { numeric: true })) * sort.dir;
  });
}

/** A click on a column head: the same column flips the direction, another starts ascending. */
export function nextSort(sort: Sort, key: SortKey): Sort {
  return { key, dir: sort.key === key ? (-sort.dir as 1 | -1) : 1 };
}

/** Rows per channel kind as text: `2 DI, 0 DO, 1 AI, 0 AO`. */
export const kindCounts = (rows: Pick<IoRow, "channel">[]) => CHANNELS.map((k) => `${rows.filter((r) => r.channel === k).length} ${k}`).join(", ");

// ------------------------------------------------------------------ Sheet list

/**
 * New number for a sheet that was dragged to place `slot` of the list `nums`: the first free number after the sheet
 * before. `null` = same place; text = no number free.
 */
export function dropNumber(nums: number[], num: number, slot: number): number | null | string {
  const at = nums.indexOf(num);
  if (slot === at || slot === at + 1) return null;
  const before = nums.slice(0, slot).filter((n) => n !== num);
  const prev = before[before.length - 1];
  const next = nums.filter((n) => n !== num)[before.length];
  const lo = (prev ?? 0) + 1;
  const hi = next === undefined ? Infinity : next - 1;
  if (lo > hi) return prev === undefined ? `Vor Blatt ${next} ist keine Nummer frei.` : `Zwischen Blatt ${prev} und ${next} ist keine Nummer frei.`;
  return lo;
}

/** The place a drag points at: before row `i` in its upper half, after it in its lower half. */
export const dragSlot = (i: number, pointerY: number, rowTop: number, rowHeight: number) => (pointerY < rowTop + rowHeight / 2 ? i : i + 1);

/** Where the drop line is drawn on row `i`: above it, or below the last row when dropping at the end. */
export function dropLine(drag: { slot: number } | null, i: number, last: number): "top" | "bottom" | "" {
  return drag && drag.slot === i ? "top" : drag && drag.slot === i + 1 && i === last ? "bottom" : "";
}

/** How far the list scrolls when the pointer is within 24 px of an edge while dragging: up, down or not at all. */
export function autoScroll(pointerY: number, top: number, bottom: number): number {
  return pointerY < top + 24 ? -16 : pointerY > bottom - 24 ? 16 : 0;
}

/** Position of a popup menu next to the pointer, kept inside the window. */
export function menuPosition(x: number, y: number, win: { w: number; h: number }, size = { w: 236, h: 280 }): { left: number; top: number } {
  return { left: Math.max(4, Math.min(x, win.w - (size.w + 8))), top: Math.max(4, Math.min(y, win.h - size.h)) };
}

/** Folder ids stored as JSON; anything else (damaged, missing) gives none. */
export function parseCollapsed(raw: string | null): number[] {
  try {
    return (JSON.parse(raw ?? "[]") as unknown[]).filter((x): x is number => typeof x === "number");
  } catch {
    return [];
  }
}
