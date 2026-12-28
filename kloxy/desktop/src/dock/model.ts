// One dock layout for all sheet kinds. Detached windows share the same tab catalogue.
/** The lower side groups are left2 and right2. */
export type DockZone = "left" | "left2" | "right" | "right2" | "bottom";
export type Side = "left" | "right" | "bottom";

export const DOCK_ZONES: DockZone[] = ["left", "left2", "right", "right2", "bottom"];
export const FLOAT_PREFIX = "panel-";
export const isFloat = (z: string) => z.startsWith(FLOAT_PREFIX);
export const isDockZone = (z: string): z is DockZone => (DOCK_ZONES as string[]).includes(z);
export const sideOf = (z: DockZone): Side => (z === "left2" ? "left" : z === "right2" ? "right" : z);

export const ZONE_NAME: Record<DockZone, string> = {
  left: "Links oben",
  left2: "Links unten",
  right: "Rechts oben",
  right2: "Rechts unten",
  bottom: "Unten",
};

export interface TabMeta {
  id: string;
  label: string;
  /** Retained only to recognise old saved layouts. */
  retired?: boolean;
  /** Default zone. */
  zone: DockZone;
  /** Hidden by default. */
  off?: boolean;
  /** Scrollable list, full panel or intrinsic content height. */
  body: "scroll" | "fill" | "auto";
  /** Initial detached window size in logical pixels. */
  float: [number, number];
}

const SIDE: [number, number] = [380, 720];
const WIDE: [number, number] = [960, 380];

export const TABS: TabMeta[] = [
  { id: "projekt", label: "Projekt", zone: "left", body: "scroll", float: SIDE },
  { id: "blaetter", label: "Blätter", zone: "left", body: "scroll", float: SIDE },
  { id: "geraete", label: "Geräte", zone: "left", body: "scroll", float: SIDE, off: true },
  { id: "inspektor", label: "Eigenschaften", zone: "left2", body: "auto", float: SIDE },
  { id: "symbole", label: "Symbole", zone: "left2", body: "fill", float: SIDE },
  { id: "platz", label: "Zu platzieren", zone: "left2", body: "scroll", float: SIDE },
  { id: "aggregate", label: "Aggregate", zone: "left2", body: "scroll", float: SIDE },
  { id: "katalog", label: "Katalog", zone: "left2", body: "scroll", float: SIDE },
  { id: "steuerung", label: "SPS", zone: "left2", body: "scroll", float: SIDE },
  // Keep the former PLC tab IDs for saved layouts.
  { id: "module", label: "Steuergeräte", retired: true, zone: "left", body: "scroll", float: SIDE },
  { id: "sps-katalog", label: "SPS-Katalog", retired: true, zone: "left2", body: "scroll", float: SIDE },
  { id: "chat", label: "Schema-Chat", zone: "right", body: "fill", float: [440, 760] },
  { id: "pruefen", label: "Prüfen", zone: "bottom", body: "scroll", float: WIDE },
  { id: "dp", label: "Datenpunkte", zone: "bottom", body: "scroll", float: WIDE },
  { id: "sps-belegung", label: "E/A-Belegung", zone: "bottom", body: "scroll", float: WIDE },
  { id: "sps-dp", label: "SPS-Datenpunkte", zone: "bottom", body: "scroll", float: WIDE },
  { id: "sps-pruefen", label: "SPS-Prüfung", zone: "bottom", body: "scroll", float: WIDE },
  { id: "ea", label: "E/A-Tabelle", retired: true, zone: "bottom", body: "scroll", float: WIDE },
  { id: "standard", label: "Standard", zone: "bottom", body: "scroll", float: WIDE },
  { id: "texte", label: "Texte", zone: "bottom", body: "scroll", float: WIDE },
  { id: "rohrnetz", label: "Rohrnetz", zone: "bottom", body: "scroll", float: WIDE },
  { id: "geraetecheck", label: "Geräte", zone: "bottom", body: "scroll", float: WIDE },
  { id: "auftraege", label: "Aufträge", zone: "bottom", body: "scroll", float: WIDE },
  { id: "versionen", label: "Versionen", zone: "bottom", body: "scroll", float: WIDE },
  { id: "listen", label: "Listen", zone: "bottom", body: "fill", float: WIDE },
  { id: "artikel", label: "Artikel", zone: "bottom", body: "fill", float: WIDE },
];

const META = new Map(TABS.map((t) => [t.id, t]));
export const tabMeta = (id: string): TabMeta | undefined => META.get(id);
export const tabLabel = (id: string) => META.get(id)?.label ?? id;
export const isDockTab = (id: string) => META.has(id) && !META.get(id)?.retired;

/** Physical pixels, outer position and inner size. */
export interface FloatRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface DockSizes {
  /** Side column widths in pixels. */
  left: number;
  right: number;
  /** Bottom height excluding the command bar. Null uses the workspace default. */
  bottom: number | null;
  /** Fraction of a side column occupied by the upper group. */
  leftSplit: number;
  rightSplit: number;
}

/** Saved layout revision. */
export const DOCK_REV = 4;
/** Revision that added the sheet list beside the project tree. */
const PAGES_REV = 3;

export interface DockState {
  v: 1;
  rev?: number;
  /** Ordered tabs per zone or window. */
  zones: Record<string, string[]>;
  /** Selected tab per zone. */
  active: Record<string, string>;
  hidden: string[];
  /** Last dock position per tab, used when restoring it. */
  home: Record<string, { zone: DockZone; index: number }>;
  /** Last known rectangle per detached window. */
  floats: Record<string, FloatRect | null>;
  size: DockSizes;
}

export const SIZE_LIMITS = { sideMin: 200, sideMax: 900, bottomMin: 90, bottomMax: 900, splitMin: 0.15, splitMax: 0.85 };
export const DEFAULT_SIZES: DockSizes = { left: 272, right: 380, bottom: null, leftSplit: 0.55, rightSplit: 0.62 };

export function defaultDock(): DockState {
  const zones: Record<string, string[]> = { left: [], left2: [], right: [], right2: [], bottom: [] };
  const hidden: string[] = [];
  const home: DockState["home"] = {};
  for (const t of TABS) {
    if (t.off || t.retired) {
      hidden.push(t.id);
      home[t.id] = { zone: t.zone, index: zones[t.zone].length };
    } else zones[t.zone].push(t.id);
  }
  return { v: 1, rev: DOCK_REV, zones, active: { left: "blaetter", left2: "inspektor", right: "chat", bottom: "pruefen" }, hidden, home, floats: {}, size: { ...DEFAULT_SIZES } };
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const num = (v: unknown, d: number) => (typeof v === "number" && Number.isFinite(v) ? v : d);

/** Keep each known tab exactly once and place new tabs in their default zones. */
export function normalizeDock(raw: unknown): DockState {
  const d = defaultDock();
  if (!raw || typeof raw !== "object") return d;
  const o = raw as Partial<DockState>;
  // Preserve the column widths when upgrading older layouts.
  if ((o.rev ?? 1) < 2) {
    const s = (o.size ?? {}) as Partial<DockSizes>;
    d.size.left = clamp(num(s.left, DEFAULT_SIZES.left), SIZE_LIMITS.sideMin, SIZE_LIMITS.sideMax);
    d.size.right = clamp(num(s.right, DEFAULT_SIZES.right), SIZE_LIMITS.sideMin, SIZE_LIMITS.sideMax);
    return d;
  }
  const seen = new Set<string>();
  const zones: Record<string, string[]> = { left: [], left2: [], right: [], right2: [], bottom: [] };
  const take = (id: unknown): id is string => typeof id === "string" && META.has(id) && !seen.has(id) && (seen.add(id), true);
  const src = o.zones && typeof o.zones === "object" ? o.zones : {};
  for (const [z, list] of Object.entries(src)) {
    if (!isDockZone(z) && !isFloat(z)) continue;
    if (!Array.isArray(list)) continue;
    const ok = list.filter((id) => isDockTab(id) && take(id));
    if (ok.length || isDockZone(z)) zones[z] = [...(zones[z] ?? []), ...ok];
  }
  const hidden = Array.isArray(o.hidden) ? o.hidden.filter(take) : [];
  // New tabs use the normal location. Retired tabs cannot occupy an empty zone.
  for (const t of TABS) {
    if (seen.has(t.id)) continue;
    if (t.retired) hidden.push(t.id);
    else if (t.id === "projekt") zones[t.zone].unshift(t.id);
    else zones[t.zone].push(t.id);
  }
  const floats: Record<string, FloatRect | null> = {};
  const fsrc = o.floats && typeof o.floats === "object" ? o.floats : {};
  for (const z of Object.keys(zones)) {
    if (!isFloat(z)) continue;
    const r = (fsrc as Record<string, unknown>)[z] as Partial<FloatRect> | null | undefined;
    floats[z] = r && typeof r === "object" && [r.x, r.y, r.w, r.h].every((v) => typeof v === "number" && Number.isFinite(v)) && r.w! > 50 && r.h! > 50 ? { x: r.x!, y: r.y!, w: r.w!, h: r.h! } : null;
  }
  const active: Record<string, string> = {};
  const asrc = o.active && typeof o.active === "object" ? o.active : {};
  for (const [z, id] of Object.entries(asrc)) if (typeof id === "string" && Object.hasOwn(zones, z) && zones[z].includes(id)) active[z] = id;
  const home: DockState["home"] = {};
  const hsrc = o.home && typeof o.home === "object" ? o.home : {};
  for (const [id, h] of Object.entries(hsrc)) {
    const hz = (h as { zone?: unknown })?.zone;
    if (META.has(id) && typeof hz === "string" && isDockZone(hz)) home[id] = { zone: hz, index: Math.max(0, Math.round(num((h as { index?: unknown }).index, 0))) };
  }
  const s = (o.size ?? {}) as Partial<DockSizes>;
  const size: DockSizes = {
    left: clamp(num(s.left, DEFAULT_SIZES.left), SIZE_LIMITS.sideMin, SIZE_LIMITS.sideMax),
    right: clamp(num(s.right, DEFAULT_SIZES.right), SIZE_LIMITS.sideMin, SIZE_LIMITS.sideMax),
    bottom: s.bottom == null ? null : clamp(num(s.bottom, 160), SIZE_LIMITS.bottomMin, SIZE_LIMITS.bottomMax),
    leftSplit: clamp(num(s.leftSplit, 0.5), SIZE_LIMITS.splitMin, SIZE_LIMITS.splitMax),
    rightSplit: clamp(num(s.rightSplit, 0.5), SIZE_LIMITS.splitMin, SIZE_LIMITS.splitMax),
  };
  // Show the sheet list next to the project tree on first upgrade.
  if ((o.rev ?? 1) < PAGES_REV && hidden.includes("blaetter")) {
    hidden.splice(hidden.indexOf("blaetter"), 1);
    const z = Object.keys(zones).find((k) => zones[k].includes("projekt") && isDockZone(k)) ?? "left";
    const at = zones[z].indexOf("projekt");
    zones[z].splice(at + 1, 0, "blaetter");
    active[z] = "blaetter";
  }
  // Only migrate the old factory arrangement. Keep custom docks, active tools and user widths.
  if ((o.rev ?? 1) < 4 && zones.right.join() === "inspektor" && zones.right2.join() === "chat" &&
      zones.left2.join() === "symbole,platz,aggregate,katalog,steuerung") {
    zones.left2.unshift("inspektor");
    zones.right = ["chat"];
    zones.right2 = [];
    active.right = "chat";
    delete active.right2;
    if (!active.left2 || active.left2 === "symbole") active.left2 = "inspektor";
    if (size.right === 320) size.right = DEFAULT_SIZES.right;
  }
  return { v: 1, rev: DOCK_REV, zones, active, hidden, home, floats, size };
}

/** A hidden tab has no zone. */
export function zoneOfTab(s: DockState, id: string): string | null {
  for (const [z, list] of Object.entries(s.zones)) if (list.includes(id)) return z;
  return null;
}

/** Active tab, falling back to the first tab in the zone. */
export function activeTab(s: DockState, zone: string): string | null {
  const vis = s.zones[zone] ?? [];
  const a = s.active[zone];
  return a && vis.includes(a) ? a : vis[0] ?? null;
}

/** Only occupied sides take space. */
export function sideHasTabs(s: DockState, side: Side): boolean {
  if (side === "bottom") return (s.zones.bottom ?? []).length > 0;
  return (s.zones[side] ?? []).length + (s.zones[`${side}2`] ?? []).length > 0;
}

function clone(s: DockState): DockState {
  const zones: Record<string, string[]> = {};
  for (const [z, l] of Object.entries(s.zones)) zones[z] = [...l];
  return { ...s, zones, active: { ...s.active }, hidden: [...s.hidden], home: { ...s.home }, floats: { ...s.floats }, size: { ...s.size } };
}

/** Activate the nearest remaining tab and close empty windows. */
function detachFrom(s: DockState, id: string) {
  s.hidden = s.hidden.filter((t) => t !== id);
  for (const [z, list] of Object.entries(s.zones)) {
    const i = list.indexOf(id);
    if (i < 0) continue;
    list.splice(i, 1);
    if (s.active[z] === id) {
      const next = list[Math.min(i, list.length - 1)];
      if (next) s.active[z] = next;
      else delete s.active[z];
    }
    if (isFloat(z) && list.length === 0) {
      delete s.zones[z];
      delete s.floats[z];
      delete s.active[z];
    }
  }
}

/** Record the last dock position before detaching or hiding a tab. */
function rememberHome(s: DockState, id: string) {
  for (const z of DOCK_ZONES) {
    const i = s.zones[z]?.indexOf(id) ?? -1;
    if (i >= 0) s.home[id] = { zone: z, index: i };
  }
}

/** Move and select a tab, appending it when no index is given. */
export function moveTab(s0: DockState, id: string, zone: string, index?: number): DockState {
  if (!isDockTab(id) || (!isDockZone(zone) && !(isFloat(zone) && Object.hasOwn(s0.zones, zone)))) return s0;
  const s = clone(s0);
  // Within a zone the old slot disappears before insertion.
  const before = s.zones[zone] ?? [];
  const old = before.indexOf(id);
  let at = index ?? before.length;
  if (old >= 0 && old < at) at -= 1;
  if (old >= 0) {
    // Reorder in place to preserve a single-tab window and its position.
    before.splice(old, 1);
    before.splice(Math.max(0, Math.min(at, before.length)), 0, id);
    s.active[zone] = id;
    if (isDockZone(zone)) rememberHome(s, id);
    return s;
  }
  detachFrom(s, id);
  const list = s.zones[zone] ?? (s.zones[zone] = []);
  list.splice(Math.max(0, Math.min(at, list.length)), 0, id);
  s.active[zone] = id;
  if (isFloat(zone) && !(zone in s.floats)) s.floats[zone] = null;
  if (isDockZone(zone)) rememberHome(s, id);
  return s;
}

/** Detach tabs into a new window. */
export function floatTabs(s0: DockState, ids: string[], label: string, rect: FloatRect | null = null): DockState {
  ids = ids.filter(isDockTab);
  if (!ids.length || !isFloat(label)) return s0;
  const from = zoneOfTab(s0, ids[0]);
  const was = from ? s0.active[from] : undefined;
  let s = clone(s0);
  s.zones[label] ??= [];
  for (const id of ids) rememberHome(s, id);
  for (const id of ids) s = moveTab(s, id, label);
  s.floats[label] = rect;
  s.active[label] = was && ids.includes(was) ? was : ids[0];
  return s;
}

export function homeOf(s: DockState, id: string): { zone: DockZone; index: number } {
  return s.home[id] ?? { zone: tabMeta(id)?.zone ?? "left", index: Number.MAX_SAFE_INTEGER };
}

export function dockTab(s0: DockState, id: string): DockState {
  const h = homeOf(s0, id);
  return moveTab(s0, id, h.zone, h.index);
}

/** Return all tabs to their saved dock positions. */
export function dockFloat(s0: DockState, label: string): DockState {
  if (!isFloat(label)) return s0;
  const ids = s0.zones[label] ?? [];
  let s = s0;
  for (const id of ids) s = dockTab(s, id);
  if (label in s.zones || label in s.floats) {
    s = clone(s);
    delete s.zones[label];
    delete s.floats[label];
    delete s.active[label];
  }
  return s;
}

export function hideTab(s0: DockState, id: string): DockState {
  if (!isDockTab(id) || s0.hidden.includes(id)) return s0;
  const s = clone(s0);
  rememberHome(s, id);
  detachFrom(s, id);
  s.hidden.push(id);
  return s;
}

export function setActive(s0: DockState, zone: string, id: string): DockState {
  if (!Object.hasOwn(s0.zones, zone) || s0.active[zone] === id || !s0.zones[zone].includes(id)) return s0;
  return { ...s0, active: { ...s0.active, [zone]: id } };
}

export function setSizes(s0: DockState, patch: Partial<DockSizes>): DockState {
  const n = normalizeDock({ ...s0, size: { ...s0.size, ...patch } }).size;
  const same = (Object.keys(n) as (keyof DockSizes)[]).every((k) => n[k] === s0.size[k]);
  return same ? s0 : { ...s0, size: n };
}

export function setFloatRect(s0: DockState, label: string, rect: FloatRect): DockState {
  if (!isFloat(label) || !Object.hasOwn(s0.zones, label)) return s0;
  const o = s0.floats[label];
  if (o && o.x === rect.x && o.y === rect.y && o.w === rect.w && o.h === rect.h) return s0;
  return { ...s0, floats: { ...s0.floats, [label]: rect } };
}

/** Keep enough of the title bar on one monitor to allow dragging. */
export function rectVisible(r: FloatRect, monitors: { x: number; y: number; w: number; h: number }[]): boolean {
  return monitors.some((m) => {
    const w = Math.min(r.x + r.w, m.x + m.w) - Math.max(r.x, m.x);
    const top = r.y >= m.y - 8 && r.y < m.y + m.h - 40;
    return w >= 120 && top;
  });
}
