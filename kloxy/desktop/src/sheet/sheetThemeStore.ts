// Gewählte Blatt-Design: kleiner Speicher mit Ablage im Browserspeicher (Schlüssel `sg.sheetTheme`).
// Vorerst hier; später kann die Wahl in die Einstellungen des Kerns (`einstellungen.json`) umziehen, die Schnittstelle bleibt.

import { parseColors, withColors, type TemplateColors } from "./sheetColors";
import { useSyncExternalStore } from "react";
import { LEITWARTE, PAPIER, themeById, type SheetTheme } from "./sheetTheme";

export interface SheetPref {
  /** gewählte Vorlage; `null`: keine gewählt, die Blattfarbe der Einstellungen (hell/dunkel) bestimmt Papier oder Leitwarte */
  id: string | null;
  colors: TemplateColors;
  /** Hauptraster zeigen */
  major: boolean;
  /** jede n-te Linie ist Hauptraster (2 bis 10); `null` = wie die Vorlage */
  every: number | null;
  /** Schein: `null` = wie die Vorlage */
  glow: boolean | null;
}

const KEY = "sg.sheetTheme";
const DEFAULT: SheetPref = { id: null, major: true, every: null, glow: null, colors: {} };
const BROKEN: SheetPref = { id: LEITWARTE.id, major: true, every: null, glow: null, colors: {} };

/** Gespeicherten Wert lesen; ein beschädigter oder unbekannter Wert gibt „Leitwarte“, kein Wert die Vorgabe. */
export function parsePref(raw: string | null): SheetPref {
  if (raw === null) return DEFAULT;
  try {
    const o = JSON.parse(raw) as Record<string, unknown> | null;
    if (!o || typeof o !== "object" || Array.isArray(o)) return BROKEN;
    const id = o.id === null || o.id === undefined ? null : typeof o.id === "string" && themeById(o.id) ? o.id : LEITWARTE.id;
    const every = typeof o.every === "number" && Number.isInteger(o.every) && o.every >= 2 && o.every <= 10 ? o.every : null;
    return { id, colors: parseColors(o.colors), major: typeof o.major === "boolean" ? o.major : true, every, glow: typeof o.glow === "boolean" ? o.glow : null };
  } catch {
    return BROKEN;
  }
}

function load(): SheetPref {
  try {
    return parsePref(localStorage.getItem(KEY));
  } catch {
    // Browserspeicher gesperrt: die Wahl gilt bis zum Ende der Sitzung
    return DEFAULT;
  }
}

let pref: SheetPref = load();
const listeners = new Set<() => void>();

export const getSheetPref = (): SheetPref => pref;

export function subscribeSheetPref(f: () => void): () => void {
  listeners.add(f);
  return () => listeners.delete(f);
}

/** Wahl ändern und ablegen; alle Hörer (Blatt, Einstellungen, Menüband) werden benachrichtigt. */
export function setSheetPref(patch: Partial<SheetPref>) {
  pref = { ...pref, ...patch };
  try {
    localStorage.setItem(KEY, JSON.stringify(pref));
  } catch {
    // nicht ablegbar: die Wahl gilt trotzdem für diese Sitzung
  }
  for (const f of listeners) f();
}

export function useSheetPref(): SheetPref {
  return useSyncExternalStore(subscribeSheetPref, getSheetPref);
}

/** Die Vorlage, die gilt: die gewählte, sonst nach der Blattfarbe der Einstellungen. */
export const baseTheme = (p: SheetPref, autoDark: boolean): SheetTheme => themeById(p.id) ?? (autoDark ? LEITWARTE : PAPIER);
export function effectiveTheme(p: SheetPref, autoDark: boolean): SheetTheme {
  const base = baseTheme(p, autoDark);
  return withColors(base, p.colors[base.id]);
}

if (typeof window !== "undefined") {
  window.addEventListener("storage", (event) => {
    if (event.key !== KEY) return;
    pref = parsePref(event.newValue);
    for (const notify of listeners) notify();
  });
}
