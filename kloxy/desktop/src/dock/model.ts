// Dock-Layout: welche Reiter in welchem Bereich stehen (links oben/unten, rechts oben/unten, unten, gelöste Fenster).
// Nur Daten und reine Funktionen, ohne React und Tauri: die Oberfläche (DockArea.tsx) und die Fenster (windows.ts) bauen darauf.
// Ein Layout für alle Arbeitsbereiche: Reiter, die ein Arbeitsbereich nicht kennt, bleiben an ihrem Platz und sind dort nur
// ausgeblendet. So springt nichts, wenn der Arbeitsbereich beim Blättern der Blattart folgt.

export type Ws = "prinzip" | "elektro" | "sps";
/** Bereiche im Hauptfenster. `left2`/`right2` sind die unteren Gruppen der Seitenspalten. */
export type DockZone = "left" | "left2" | "right" | "right2" | "bottom";
/** Ein Bereich oder ein gelöstes Fenster (Kennung = Fenstername, beginnt mit `panel-`). */
export type ZoneId = DockZone | string;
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
  /** Arbeitsbereiche, in denen der Reiter gilt; ohne Angabe: alle */
  ws?: Ws[];
  /** Platz im Grundlayout */
  zone: DockZone;
  /** im Grundlayout ausgeblendet (Inhalt steckt schon in einem anderen Reiter) */
  off?: boolean;
  /** Inhalt: `scroll` = Liste mit Scrollbalken, `fill` = füllt die Fläche selbst, `auto` = so hoch wie der Inhalt (Eigenschaften) */
  body: "scroll" | "fill" | "auto";
  /** Grösse eines neu gelösten Fensters (logische px) */
  float: [number, number];
}

const SIDE: [number, number] = [380, 720];
const WIDE: [number, number] = [960, 380];

export const TABS: TabMeta[] = [
  { id: "projekt", label: "Projekt", zone: "left", body: "scroll", float: SIDE },
  { id: "blaetter", label: "Blätter", zone: "left", body: "scroll", float: SIDE },
  { id: "geraete", label: "Geräte", ws: ["elektro"], zone: "left", body: "scroll", float: SIDE, off: true },
  { id: "symbole", label: "Symbole", zone: "left2", body: "fill", float: SIDE },
  { id: "platz", label: "Zu platzieren", ws: ["elektro"], zone: "left2", body: "scroll", float: SIDE },
  { id: "aggregate", label: "Aggregate", ws: ["prinzip"], zone: "left2", body: "scroll", float: SIDE },
  { id: "katalog", label: "Katalog", ws: ["prinzip"], zone: "left2", body: "scroll", float: SIDE },
  { id: "steuerung", label: "SPS", ws: ["sps"], zone: "left2", body: "scroll", float: SIDE },
  // alte Steuergeräte, SPS-Katalog und E/A-Tabelle: durch den Reiter „SPS“ ersetzt (Karte = Gerät); Ids bleiben für gespeicherte Layouts
  { id: "module", label: "Steuergeräte", ws: [], zone: "left", body: "scroll", float: SIDE },
  { id: "sps-katalog", label: "SPS-Katalog", ws: [], zone: "left2", body: "scroll", float: SIDE },
  { id: "inspektor", label: "Eigenschaften", zone: "right", body: "auto", float: [380, 560] },
  { id: "chat", label: "KI", zone: "right2", body: "fill", float: [440, 760] },
  { id: "pruefen", label: "Prüfen", ws: ["elektro"], zone: "bottom", body: "scroll", float: WIDE },
  { id: "dp", label: "Datenpunkte", ws: ["prinzip"], zone: "bottom", body: "scroll", float: WIDE },
  { id: "sps-belegung", label: "E/A-Belegung", ws: ["sps"], zone: "bottom", body: "scroll", float: WIDE },
  { id: "sps-dp", label: "SPS-Datenpunkte", ws: ["sps"], zone: "bottom", body: "scroll", float: WIDE },
  { id: "sps-pruefen", label: "SPS-Prüfung", ws: ["sps"], zone: "bottom", body: "scroll", float: WIDE },
  { id: "ea", label: "E/A-Tabelle", ws: [], zone: "bottom", body: "scroll", float: WIDE },
  { id: "standard", label: "Standard", ws: ["elektro", "prinzip"], zone: "bottom", body: "scroll", float: WIDE },
  { id: "texte", label: "Texte", zone: "bottom", body: "scroll", float: WIDE },
  { id: "rohrnetz", label: "Rohrnetz", ws: ["elektro", "prinzip"], zone: "bottom", body: "scroll", float: WIDE },
  { id: "geraetecheck", label: "Geräte", ws: ["elektro"], zone: "bottom", body: "scroll", float: WIDE },
  { id: "auftraege", label: "Aufträge", zone: "bottom", body: "scroll", float: WIDE },
  { id: "versionen", label: "Versionen", zone: "bottom", body: "scroll", float: WIDE },
  { id: "listen", label: "Listen", zone: "bottom", body: "fill", float: WIDE },
  { id: "artikel", label: "Artikel", zone: "bottom", body: "fill", float: WIDE },
];

const META = new Map(TABS.map((t) => [t.id, t]));
export const tabMeta = (id: string): TabMeta | undefined => META.get(id);
export const tabLabel = (id: string) => META.get(id)?.label ?? id;
export const tabInWs = (id: string, ws: Ws) => {
  const m = META.get(id);
  return !!m && (!m.ws || m.ws.includes(ws));
};

/** Bildschirmrechteck eines gelösten Fensters in physischen Pixeln (aussen links oben, Innengrösse). */
export interface FloatRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface DockSizes {
  /** Breite der linken und rechten Spalte (px) */
  left: number;
  right: number;
  /** Höhe des unteren Bereichs ohne Befehlszeile (px); `null` = Vorgabe des Arbeitsbereichs */
  bottom: number | null;
  /** Anteil der oberen Gruppe einer Seitenspalte (0,15 … 0,85) */
  leftSplit: number;
  rightSplit: number;
}

/** Stand des Grundlayouts: ältere gespeicherte Layouts werden einmal auf das neue Grundlayout umgestellt (Breiten bleiben). */
export const DOCK_REV = 3;
/** Ab Stand 3 steht die Blattliste sichtbar neben dem Projektbaum: ältere Layouts bekommen sie einmal dazu. */
const PAGES_REV = 3;

export interface DockState {
  v: 1;
  /** Stand des Grundlayouts, nach dem das Layout entstand */
  rev?: number;
  /** Reiter je Bereich oder Fenster, in Reihenfolge */
  zones: Record<string, string[]>;
  /** gewählter Reiter je Bereich */
  active: Record<string, string>;
  /** ausgeblendete Reiter */
  hidden: string[];
  /** letzter Platz im Hauptfenster je Reiter (dorthin kehrt ein gelöster oder ausgeblendeter Reiter zurück) */
  home: Record<string, { zone: DockZone; index: number }>;
  /** gelöste Fenster: zuletzt bekanntes Rechteck (`null` = noch keins) */
  floats: Record<string, FloatRect | null>;
  size: DockSizes;
}

export const SIZE_LIMITS = { sideMin: 200, sideMax: 900, bottomMin: 90, bottomMax: 900, splitMin: 0.15, splitMax: 0.85 };
export const DEFAULT_SIZES: DockSizes = { left: 280, right: 320, bottom: null, leftSplit: 0.55, rightSplit: 0.62 };

export function defaultDock(): DockState {
  const zones: Record<string, string[]> = { left: [], left2: [], right: [], right2: [], bottom: [] };
  const hidden: string[] = [];
  const home: DockState["home"] = {};
  for (const t of TABS) {
    if (t.off) {
      hidden.push(t.id);
      home[t.id] = { zone: t.zone, index: zones[t.zone].length };
    } else zones[t.zone].push(t.id);
  }
  return { v: 1, rev: DOCK_REV, zones, active: { left: "blaetter", left2: "symbole", right: "inspektor", right2: "chat", bottom: "pruefen" }, hidden, home, floats: {}, size: { ...DEFAULT_SIZES } };
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const num = (v: unknown, d: number) => (typeof v === "number" && Number.isFinite(v) ? v : d);

/** Gespeichertes Layout prüfen und ergänzen: jeder bekannte Reiter steht genau einmal (in einem Bereich, Fenster oder ausgeblendet),
 *  unbekannte fallen weg, fehlende kommen an ihren Platz im Grundlayout. Beschädigtes ergibt das Grundlayout. */
export function normalizeDock(raw: unknown): DockState {
  const d = defaultDock();
  if (!raw || typeof raw !== "object") return d;
  const o = raw as Partial<DockState>;
  // älteres Grundlayout: einmal auf das neue umstellen, nur die Breiten bleiben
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
    const ok = list.filter(take);
    if (ok.length || isDockZone(z)) zones[z] = [...(zones[z] ?? []), ...ok];
  }
  const hidden = Array.isArray(o.hidden) ? o.hidden.filter(take) : [];
  // fehlende Reiter (neu im Programm) an ihren Platz im Grundlayout
  // der Projektbaum steht vorn in seiner Spalte, auch in gespeicherten Layouts
  for (const t of TABS) if (!seen.has(t.id)) (t.id === "projekt" ? zones[t.zone].unshift(t.id) : zones[t.zone].push(t.id));
  // (Reiter mit `off` kommen so in ihren Bereich: neu im Programm heisst sichtbar)
  const floats: Record<string, FloatRect | null> = {};
  const fsrc = o.floats && typeof o.floats === "object" ? o.floats : {};
  for (const z of Object.keys(zones)) {
    if (!isFloat(z)) continue;
    const r = (fsrc as Record<string, unknown>)[z] as Partial<FloatRect> | null | undefined;
    floats[z] = r && typeof r === "object" && [r.x, r.y, r.w, r.h].every((v) => typeof v === "number" && Number.isFinite(v)) && r.w! > 50 && r.h! > 50 ? { x: r.x!, y: r.y!, w: r.w!, h: r.h! } : null;
  }
  const active: Record<string, string> = {};
  const asrc = o.active && typeof o.active === "object" ? o.active : {};
  for (const [z, id] of Object.entries(asrc)) if (zones[z]?.includes(id as string)) active[z] = id as string;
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
  // Blattliste (Stand 3): aus «ausgeblendet» holen und direkt nach dem Projektbaum in dessen Spalte stellen, einmal gewählt
  if ((o.rev ?? 1) < PAGES_REV && hidden.includes("blaetter")) {
    hidden.splice(hidden.indexOf("blaetter"), 1);
    const z = Object.keys(zones).find((k) => zones[k].includes("projekt") && isDockZone(k)) ?? "left";
    const at = zones[z].indexOf("projekt");
    zones[z].splice(at + 1, 0, "blaetter");
    active[z] = "blaetter";
  }
  return { v: 1, rev: DOCK_REV, zones, active, hidden, home, floats, size };
}

/** Bereich oder Fenster, in dem der Reiter steht (`null` = ausgeblendet). */
export function zoneOfTab(s: DockState, id: string): string | null {
  for (const [z, list] of Object.entries(s.zones)) if (list.includes(id)) return z;
  return null;
}

/** Reiter eines Bereichs, die im Arbeitsbereich gelten (gelöste Fenster zeigen alle ihre Reiter). */
export function visibleTabs(s: DockState, zone: string, ws: Ws): string[] {
  const list = s.zones[zone] ?? [];
  return isFloat(zone) ? list : list.filter((t) => tabInWs(t, ws));
}

/** Gewählter Reiter eines Bereichs, mit Rückfall auf den ersten sichtbaren. */
export function activeTab(s: DockState, zone: string, ws: Ws): string | null {
  const vis = visibleTabs(s, zone, ws);
  const a = s.active[zone];
  return a && vis.includes(a) ? a : vis[0] ?? null;
}

/** Hat eine Seite überhaupt Reiter (auch solche anderer Arbeitsbereiche)? Davon hängt ab, ob die Spalte Platz bekommt. */
export function sideHasTabs(s: DockState, side: Side): boolean {
  if (side === "bottom") return (s.zones.bottom ?? []).length > 0;
  return (s.zones[side] ?? []).length + (s.zones[`${side}2`] ?? []).length > 0;
}

function clone(s: DockState): DockState {
  const zones: Record<string, string[]> = {};
  for (const [z, l] of Object.entries(s.zones)) zones[z] = [...l];
  return { ...s, zones, active: { ...s.active }, hidden: [...s.hidden], home: { ...s.home }, floats: { ...s.floats }, size: { ...s.size } };
}

/** Reiter aus seinem Bereich nehmen; der Bereich wählt dann den Nachbarn. Leere Fenster fallen weg. */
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

/** Platz im Hauptfenster merken (für Andocken und Einblenden). */
function rememberHome(s: DockState, id: string) {
  for (const z of DOCK_ZONES) {
    const i = s.zones[z]?.indexOf(id) ?? -1;
    if (i >= 0) s.home[id] = { zone: z, index: i };
  }
}

/** Reiter in einen Bereich oder ein Fenster setzen (an `index`, sonst ans Ende) und dort wählen. */
export function moveTab(s0: DockState, id: string, zone: string, index?: number): DockState {
  if (!META.has(id) || (!isDockZone(zone) && !isFloat(zone))) return s0;
  const s = clone(s0);
  // Stelle im Zielbereich ohne den Reiter selbst: beim Verschieben innerhalb eines Bereichs zählt der alte Platz nicht
  const before = s.zones[zone] ?? [];
  const old = before.indexOf(id);
  let at = index ?? before.length;
  if (old >= 0 && old < at) at -= 1;
  if (old >= 0) {
    // im selben Bereich nur umsortieren (ein Fenster mit einem Reiter verliert so weder sich selbst noch seine Lage)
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

/** Reiter in ein neues Fenster lösen. `label` = Fenstername (`panel-…`). */
export function floatTabs(s0: DockState, ids: string[], label: string, rect: FloatRect | null = null): DockState {
  ids = ids.filter((id) => META.has(id));
  if (!ids.length || !isFloat(label)) return s0;
  const from = zoneOfTab(s0, ids[0]);
  const was = from ? s0.active[from] : undefined;
  let s = clone(s0);
  for (const id of ids) rememberHome(s, id);
  for (const id of ids) s = moveTab(s, id, label);
  s.floats[label] = rect;
  s.active[label] = was && ids.includes(was) ? was : ids[0];
  return s;
}

/** Platz, an den ein Reiter beim Andocken oder Einblenden zurückkehrt. */
export function homeOf(s: DockState, id: string): { zone: DockZone; index: number } {
  return s.home[id] ?? { zone: tabMeta(id)?.zone ?? "left", index: Number.MAX_SAFE_INTEGER };
}

/** Reiter zurück an seinen letzten Platz im Hauptfenster. */
export function dockTab(s0: DockState, id: string): DockState {
  const h = homeOf(s0, id);
  return moveTab(s0, id, h.zone, h.index);
}

/** Alle Reiter eines Fensters zurück an ihre Plätze (Fenster geschlossen, „Andocken“). */
export function dockFloat(s0: DockState, label: string): DockState {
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
  if (!META.has(id) || s0.hidden.includes(id)) return s0;
  const s = clone(s0);
  rememberHome(s, id);
  detachFrom(s, id);
  s.hidden.push(id);
  return s;
}

export function setActive(s0: DockState, zone: string, id: string): DockState {
  if (s0.active[zone] === id || !s0.zones[zone]?.includes(id)) return s0;
  return { ...s0, active: { ...s0.active, [zone]: id } };
}

export function setSizes(s0: DockState, patch: Partial<DockSizes>): DockState {
  const n = normalizeDock({ ...s0, size: { ...s0.size, ...patch } }).size;
  const same = (Object.keys(n) as (keyof DockSizes)[]).every((k) => n[k] === s0.size[k]);
  return same ? s0 : { ...s0, size: n };
}

export function setFloatRect(s0: DockState, label: string, rect: FloatRect): DockState {
  if (!(label in s0.zones)) return s0;
  const o = s0.floats[label];
  if (o && o.x === rect.x && o.y === rect.y && o.w === rect.w && o.h === rect.h) return s0;
  return { ...s0, floats: { ...s0.floats, [label]: rect } };
}

/** Liegt das Rechteck zu einem guten Teil auf einem der Bildschirme? (sonst kommt das Fenster aufs Hauptfenster) */
export function rectVisible(r: FloatRect, monitors: { x: number; y: number; w: number; h: number }[]): boolean {
  // die Titelleiste (obere 40 px) muss auf einem Bildschirm liegen, mindestens 120 px breit: sonst kann man das Fenster nicht greifen
  return monitors.some((m) => {
    const w = Math.min(r.x + r.w, m.x + m.w) - Math.max(r.x, m.x);
    const top = r.y >= m.y - 8 && r.y < m.y + m.h - 40;
    return w >= 120 && top;
  });
}
