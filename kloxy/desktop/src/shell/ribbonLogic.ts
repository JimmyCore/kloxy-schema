// Logic of the ribbon without React or DOM: tooltips, popup positions, the parts bar (drag, drop marks, menu targets),
// the context tab and its label.

import type { BarKey } from "../symbols/parts";
import type { RibbonGroup } from "./ribbonLayout";

/** First clause of a description (up to a semicolon, dash or bracket), at most about 80 characters. */
export function brief(d?: string): string {
  if (!d) return "";
  const s = d.split(/;|\s[–(]/)[0].trim();
  return s.length > 84 ? `${s.slice(0, 80).replace(/\s+\S*$/, "")} …` : s;
}

/** Tooltip: the name with its key, below it at most one short line. */
export function tip(c: { label: string; keys?: string; stage?: string; desc?: string }): string {
  return [c.label + (c.keys ? ` (${c.keys})` : ""), c.stage ? "Noch nicht verfügbar" : brief(c.desc)].filter(Boolean).join("\n");
}

/** Position of a drop-down menu below its button; it stays inside the window. */
export function popPosition(at: { bottom: number; left: number }, windowWidth: number): { top: number; left: number } {
  return { top: at.bottom + 2, left: Math.min(at.left, windowWidth - 260) };
}

/** Position of the context menu of the parts bar at the pointer. */
export function barMenuPosition(x: number, y: number, windowWidth: number): { top: number; left: number } {
  return { top: y + 2, left: Math.min(x, windowWidth - 240) };
}

/** Last word of a symbol name when it is an abbreviation ("Sicherung 3P" gives "3P"). */
export function shortName(n: string): string {
  const w = n.trim().split(/\s+/).pop() ?? "";
  return w.length <= 4 && w !== n ? w : "";
}

/** Tag on a part's picture: the chosen variant's abbreviation, only when it differs from the default. */
export function variantTag(terminal: boolean, current: string, first: string | undefined, name: string): string {
  return !terminal && current !== first ? shortName(name) : "";
}

/** A variant is ticked in the part menu; the terminal part has no variant. */
export const variantChecked = (terminal: boolean, variant: string, current: string): boolean => !terminal && variant === current;

/** An entry of the parts bar: a standard part (`p:id`) or a favourite symbol (`f:id`). */
export type BarEntry = { kind: "part" | "fav"; id: string };

export function barEntry(key: BarKey): BarEntry {
  return { kind: key.startsWith("p:") ? "part" : "fav", id: key.slice(2) };
}

/** Drag state of the parts bar: the entry being dragged and the slot it would drop before. */
export type BarDrag = { key: BarKey; at: number } | null;

/** Classes of one slot: dragged entry, drop mark before it, drop mark after the last one. */
export function slotClass(drag: BarDrag, key: BarKey, index: number, count: number): string {
  return `sg-rslot${drag?.key === key ? " is-dragged" : ""}${drag && drag.at === index ? " drop-before" : ""}${drag && drag.at === count && index === count - 1 ? " drop-after" : ""}`;
}

/** The pointer has moved far enough from where it went down to count as a drag. */
export const dragStarted = (x0: number, y0: number, x: number, y: number, threshold = 6): boolean => Math.hypot(x - x0, y - y0) > threshold;

/** Menu items "Nach links" / "Nach rechts" of the bar menu: disabled at the ends, drop index when used. */
export function moveTargets(index: number, count: number): { leftOff: boolean; rightOff: boolean; left: number; right: number } {
  return { leftOff: index <= 0, rightOff: index >= count - 1, left: index - 1, right: index + 2 };
}

/** Index of an entry in the bar, -1 when the menu was opened beside the entries. */
export const entryIndex = (keys: BarKey[], key: BarKey | null): number => (key ? keys.indexOf(key) : -1);

/** The context tab is only shown while something is selected; otherwise it falls back to the start tab. */
export const activeTabId = (tabId: string, hasSelection: boolean): string => (tabId === "auswahl" && !hasSelection ? "start" : tabId);

/** Label of the context tab: "1 Objekt", "3 Objekte" (units win over the raw count). */
export function selectionLabel(selection: number, units: number): string {
  const n = units || selection;
  return `${n} ${n === 1 ? "Objekt" : "Objekte"}`;
}

/** Changes whenever the visible groups change, so the scroll bar starts over. */
export const groupsWatch = (groups: RibbonGroup[]): string => groups.map((g) => g.label).join(",");

/** Tabs of the context set "Auswahl" (like AutoCAD), shown while something is selected. */
export const SELECTION_GROUPS: RibbonGroup[] = [
  { label: "Ändern", items: [{ big: "mod.move" }, { big: "mod.copy" }, { stack: ["mod.rotate", "mod.mirror", "mod.array"] }, { big: "mod.delete" }] },
  { label: "Gerät", items: [{ big: "mod.swap" }] },
  { label: "Ordnen", items: [{ big: "arr.connect" }, { stack: ["arr.wires", "arr.devices", "arr.grid"] }] },
  { label: "Ausrichten", items: [{ grid: ["align.left", "align.hcenter", "align.right", "align.top", "align.vcenter", "align.bottom", "align.hdist", "align.vdist"] }] },
];

/**
 * Whether a ribbon button gives up the keyboard focus after a click. A mouse click on a command (`detail` > 0) does, so Enter
 * and Esc reach the sheet again ("Enter zieht sie, Esc verwirft"); a key press on the button (`detail` 0) and a button that
 * opens a menu keep it.
 */
export const releasesFocus = (detail: number, opensMenu: boolean): boolean => detail > 0 && !opensMenu;

/** The command palette and tooltip retain the full command name. */
const captions: Record<string, string> = {
  "sheet.props": "Blattdaten", "sheet.prev": "Zurück", "sheet.next": "Weiter",
  "check.connections": "Verbindungen", "check.standard": "Standard",
  "proj.data": "Projektdaten", "proj.create": "Aus Schema", "proj.join": "Schema hinzufügen",
  "proj.buildings": "Gebäude", "proj.offers": "Offerten & Aufträge", "proj.documents": "Dokumente",
  "lists.manage": "Listen verwalten", "tpl.convert": "Ordner umwandeln", "tpl.export": "Vorlagen exportieren",
  "term.number": "Nummerieren", "term.plan": "Klemmenplan", "term.standard": "Firmenstandard",
  "cable.number": "Nummerieren", "view.ribbon": "Menüband", "view.left": "Links",
  "view.right": "Rechts", "view.bottom": "Unten", "ai.overview": "Chatverlauf",
};
export const ribbonCaption = (id: string, full: string) => captions[id] ?? full;

/** Only plain stacks may be collapsed. Keep nested menus and part pickers intact. */
export function compactCommands(group: RibbonGroup, menus: Record<string, string[]>): string[] | null {
  if (!group.compact) return null;
  const ids: string[] = [];
  for (const item of group.items) {
    if (!("stack" in item) || item.stack.some(id => menus[id])) return null;
    if (ids.length) ids.push("-");
    ids.push(...item.stack);
  }
  return ids.length ? ids : null;
}
