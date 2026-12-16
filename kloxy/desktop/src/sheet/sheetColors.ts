// Personal display colours are sparse overrides per template. No project data or print colours are changed.
import { contrast, hexRgb, LEITWARTE, PAPIER, SHEET_THEMES, type SheetTheme } from "./sheetTheme";

type Field = { label: string; group: string; read: (theme: SheetTheme) => string; write: (theme: SheetTheme, color: string) => void };
const direct = (key: "paper" | "ink" | "backdrop" | "frame" | "label" | "preview" | "snap" | "ai", label: string, group: string): Field =>
  ({ label, group, read: (t) => t[key], write: (t, color) => { t[key] = color; } });
const nested = (target: (theme: SheetTheme) => { color: string }, label: string, group: string): Field =>
  ({ label, group, read: (t) => target(t).color, write: (t, color) => { target(t).color = color; } });

const paper = "Blatt", grid = "Raster und Hilfslinien", tools = "Auswahl und Vorschau";
export const colorFields = {
  paper: direct("paper", "Papierfarbe", paper),
  ink: direct("ink", "Linien und Text", paper),
  backdrop: direct("backdrop", "Hintergrund", paper),
  frame: direct("frame", "Blattrand", paper),
  label: direct("label", "Blatttitel", paper),
  fine: nested((t) => t.grid.fine, "Feinraster", grid),
  major: nested((t) => t.grid.major, "Hauptraster", grid),
  axes: nested((t) => t.axes, "Achsen", grid),
  track: nested((t) => t.guide.track, "Fangspur", grid),
  columns: nested((t) => t.guide.columns, "Pfadeinteilung", grid),
  selection: nested((t) => t.sel, "Auswahl", tools),
  hover: nested((t) => t.hover, "Unter dem Zeiger", tools),
  preview: direct("preview", "Leitungsvorschau", tools),
  snap: direct("snap", "Fangpunkt", tools),
  ai: direct("ai", "KI-Vorschlag", tools),
};
export type ColorKey = keyof typeof colorFields;
export type SheetColors = Partial<Record<ColorKey, string>>;
export type TemplateColors = Record<string, SheetColors>;
export const colorKeys = Object.keys(colorFields) as ColorKey[];
export const isHex = (s: unknown): s is string => typeof s === "string" && /^#[0-9a-f]{6}$/i.test(s);

export function parseColors(raw: unknown): TemplateColors {
  const out: TemplateColors = {};
  if (!raw || typeof raw !== "object") return out;
  for (const { id } of SHEET_THEMES) {
    const saved = (raw as TemplateColors)[id];
    for (const key of colorKeys) {
      const color = saved?.[key];
      if (isHex(color)) (out[id] ??= {})[key] = color.toLowerCase();
    }
  }
  return out;
}

// Keep object identity stable across unrelated UI changes. Each edit replaces the affected override object.
const resolved = new WeakMap<SheetColors, { base: SheetTheme; value: SheetTheme }>();
export function withColors(base: SheetTheme, colors?: SheetColors): SheetTheme {
  if (!colors) return base;
  const hit = resolved.get(colors);
  if (hit?.base === base) return hit.value;
  const value = structuredClone(base);
  for (const key of colorKeys) {
    const color = colors[key];
    if (isHex(color)) colorFields[key].write(value, color);
  }
  if (colors.paper) {
    // Follow a change from light to dark paper unless the person also chose a specific ink.
    const bg = hexRgb(value.paper);
    value.dark = contrast(bg, hexRgb(PAPIER.paper)) > contrast(bg, hexRgb(PAPIER.ink));
    if (value.dark !== base.dark) {
      const fallback = value.dark ? LEITWARTE : PAPIER;
      value.tone = fallback.tone;
      if (!colors.ink) value.ink = fallback.ink;
    }
  }
  resolved.set(colors, { base, value });
  return value;
}

export function updateColor(all: TemplateColors, id: string, key: ColorKey, color: string | null): TemplateColors {
  if (color !== null && !isHex(color)) return all;
  const next = { ...all }, fields = { ...all[id] };
  if (color === null) delete fields[key];
  else fields[key] = color.toLowerCase();
  if (Object.keys(fields).length) next[id] = fields;
  else delete next[id];
  return next;
}
