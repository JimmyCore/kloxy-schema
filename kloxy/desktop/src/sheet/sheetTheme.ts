// Vorlagen für das Aussehen des Blatts (nur die Zeichenfläche; Menüband und Fenster behalten das Designsystem aus tokens.css).
//
// Eine Vorlage (`SheetTheme`) ist reine Beschreibung: Farben als Hex, Stärken, Strichart. Vor dem Zeichnen wird sie einmal zu einer
// `SheetPalette` aufgelöst (fertige CSS-Farben mit Alpha), damit kein Zeichenaufruf Farben zerlegt. Die Farbtöne der Datei
// bleiben; die Vorlage bestimmt nur, wohin Grautöne (Papier ↔ Tinte) und die Helligkeit der Farben abgebildet werden.

import { DEFAULT_TONE, inkLook, LIGHT_LOOK, type Look, type Tone } from "./render";

/** Rasterstufe: Farbe, Deckkraft als Linie und als Punkt/Kreuz, Strichstärke in Bildschirmpixeln. */
export interface GridLevel {
  color: string;
  line: number;
  dot: number;
  width: number;
}

/** Hilfslinie: Farbe (mit Deckkraft), Strichart und Stärke. */
export interface GuideStroke {
  color: string;
  alpha: number;
  dash: number[];
  width: number;
}

export interface SheetTheme {
  id: string;
  name: string;
  /** ein Satz für die Kachel und den Tooltip */
  note: string;
  /** dunkles Blatt (für die Wahl „Blatt hell/dunkel“ der Einstellungen) */
  dark: boolean;
  paper: string;
  /** Tinte: wohin Schwarz abgebildet wird (nur bei dunklen Vorlagen; hell bleibt die Datei unverändert) */
  ink: string;
  /** Helligkeit der Farben auf dem dunklen Blatt; fehlt bei hellen Vorlagen */
  tone?: Tone;
  /** Grund ausserhalb des Blatts, Rand des Blatts, Beschriftung über dem Blatt */
  backdrop: string;
  frame: string;
  label: string;
  grid: { fine: GridLevel; major: GridLevel; /** jede n-te Linie ist Hauptraster */ every: number };
  /** Nullpunkt und Achsen (Linien nur in der Rasterform „Linien“, die Marke immer) */
  axes: { color: string; alpha: number; width: number };
  guide: { /** Fang-Spur und Führungen */ track: GuideStroke; /** Pfadeinteilung */ columns: GuideStroke };
  sel: { color: string; /** Deckkraft des Scheins hinter der Auswahl */ halo: number };
  hover: { color: string; alpha: number };
  /** Vorschau der Leitung und Geisterbild des Symbols */
  preview: string;
  /** Marke des Fangpunkts */
  snap: string;
  /** Vorschlag der KI (grün) */
  ai: string;
  /** Akzent (freie Anschlüsse, Nullpunkt) */
  accent: string;
  /** Marken der Revision nach Art der Änderung */
  rev: Record<string, string>;
  /** leichter Schein im Overlay: Unschärfe in Pixeln; `on`: ob die Vorlage ihn von sich aus einschaltet */
  glow: { blur: number; on: boolean };
}

const REV_LIGHT: Record<string, string> = {
  neu: "#00a046",
  "Blatt neu": "#00a046",
  "geändert": "#eb8200",
  verschoben: "#1e6ee6",
  entfallen: "#d63031",
  "Blatt entfallen": "#d63031",
};

const revDark = (neu: string, geaendert: string, verschoben: string, entfallen: string): Record<string, string> => ({
  neu,
  "Blatt neu": neu,
  "geändert": geaendert,
  verschoben,
  entfallen,
  "Blatt entfallen": entfallen,
});

/** Leitwarte: das dunkle Blatt von bisher (Standard); Orange nur als Akzent bei Fangpunkt, freien Anschlüssen und Nullpunkt. */
export const LEITWARTE: SheetTheme = {
  id: "leitwarte",
  name: "Leitwarte",
  note: "Dunkles Graphitblatt, ruhig und neutral",
  dark: true,
  paper: "#1a1d21",
  ink: "#cfd4da",
  tone: { ...DEFAULT_TONE, minContrast: 3.2 },
  backdrop: "#0e1012",
  frame: "#2a2e34",
  label: "#9aa1ab",
  grid: {
    fine: { color: "#9aa1ab", line: 0.15, dot: 0.62, width: 1 },
    major: { color: "#b4bcc7", line: 0.27, dot: 0.78, width: 1 },
    every: 5,
  },
  axes: { color: "#ec5b13", alpha: 0.3, width: 1 },
  guide: {
    track: { color: "#4fb8d0", alpha: 0.95, dash: [4, 4], width: 1 },
    columns: { color: "#9aa1ab", alpha: 0.5, dash: [4, 4], width: 1 },
  },
  sel: { color: "#5aa0ff", halo: 0.3 },
  hover: { color: "#5aa0ff", alpha: 0.55 },
  preview: "#b9d4ff",
  snap: "#ec5b13",
  ai: "#3fcf8e",
  accent: "#ec5b13",
  rev: revDark("#3fcf8e", "#ff9a3c", "#5aa0ff", "#ff6b6b"),
  glow: { blur: 6, on: false },
};

/** Blaupause: tiefes Blau, weisse und hellcyane Linien, feines Gitter, weisse gestrichelte Hilfslinien. */
export const BLAUPAUSE: SheetTheme = {
  id: "blaupause",
  name: "Blaupause",
  note: "Tiefblau mit weissen Linien und feinem Gitter",
  dark: true,
  paper: "#0a2a4d",
  ink: "#eaf4ff",
  tone: { lMin: 0.68, lMax: 0.88, sMax: 0.8, minContrast: 4.5 },
  backdrop: "#061c34",
  frame: "#2a5a8f",
  label: "#a3c8ee",
  grid: {
    fine: { color: "#a9d3ff", line: 0.18, dot: 0.62, width: 1 },
    major: { color: "#d6ebff", line: 0.32, dot: 0.8, width: 1 },
    every: 5,
  },
  axes: { color: "#d6ebff", alpha: 0.4, width: 1 },
  guide: {
    track: { color: "#ffffff", alpha: 0.9, dash: [6, 4], width: 1 },
    columns: { color: "#cfe6ff", alpha: 0.6, dash: [2, 4], width: 1 },
  },
  sel: { color: "#ffd23f", halo: 0.3 },
  hover: { color: "#6fe3ff", alpha: 0.62 },
  preview: "#ffe9a0",
  snap: "#ff9a5c",
  ai: "#5af2a0",
  accent: "#ff9a5c",
  rev: revDark("#5af2a0", "#ffb35c", "#7fb8ff", "#ff7b7b"),
  glow: { blur: 5, on: false },
};

/** Phosphor: fast schwarz, kühl-cyane Linien, sehr feines Gitter mit stärkerem Hauptraster, magenta und gelbe Hilfslinien, leichter Schein. */
export const PHOSPHOR: SheetTheme = {
  id: "phosphor",
  name: "Phosphor",
  note: "Fast schwarz, kühle Linien, Hilfslinien in Magenta und Gelb",
  dark: true,
  paper: "#060a0c",
  ink: "#8fe8e6",
  tone: { lMin: 0.62, lMax: 0.84, sMax: 0.9, minContrast: 4.5 },
  backdrop: "#020405",
  frame: "#17414a",
  label: "#6fc4c0",
  grid: {
    fine: { color: "#3fd0c4", line: 0.12, dot: 0.5, width: 1 },
    major: { color: "#5fe6d8", line: 0.24, dot: 0.7, width: 1 },
    every: 5,
  },
  axes: { color: "#5fe6d8", alpha: 0.4, width: 1 },
  guide: {
    track: { color: "#ff4fd8", alpha: 1, dash: [2, 4], width: 1 },
    columns: { color: "#ffe14d", alpha: 0.6, dash: [6, 4], width: 1 },
  },
  sel: { color: "#4db8ff", halo: 0.35 },
  hover: { color: "#4db8ff", alpha: 0.6 },
  preview: "#b794ff",
  snap: "#ff4fd8",
  ai: "#39ff88",
  accent: "#ffe14d",
  rev: revDark("#39ff88", "#ffb347", "#4db8ff", "#ff5a6a"),
  glow: { blur: 7, on: true },
};

/** Papier: weisses Blatt, klassisch; Hilfslinien blau und orange. */
export const PAPIER: SheetTheme = {
  id: "papier",
  name: "Papier",
  note: "Weiss wie der Ausdruck, Hilfslinien blau und orange",
  dark: false,
  paper: "#ffffff",
  ink: "#000000",
  backdrop: "#e8eaed",
  frame: "#c4c9d1",
  label: "#5a606a",
  grid: {
    fine: { color: "#5b6a80", line: 0.18, dot: 0.6, width: 1 },
    major: { color: "#3d4b60", line: 0.3, dot: 0.8, width: 1 },
    every: 5,
  },
  axes: { color: "#d9480f", alpha: 0.35, width: 1 },
  guide: {
    track: { color: "#1f6feb", alpha: 0.95, dash: [4, 4], width: 1 },
    columns: { color: "#e07b00", alpha: 0.8, dash: [6, 4], width: 1 },
  },
  sel: { color: "#0b62d6", halo: 0.22 },
  hover: { color: "#0b62d6", alpha: 0.5 },
  preview: "#3a7be0",
  snap: "#d9480f",
  ai: "#1e7f4e",
  accent: "#d9480f",
  rev: REV_LIGHT,
  glow: { blur: 4, on: false },
};

/** Graphit: neutral und reduziert, kaum Farbe ausser Auswahl. */
export const GRAPHIT: SheetTheme = {
  id: "graphit",
  name: "Graphit",
  note: "Neutrales Grau, reduziert",
  dark: true,
  paper: "#24272b",
  ink: "#e2e5e9",
  tone: { ...DEFAULT_TONE, minContrast: 4.5 },
  backdrop: "#16181b",
  frame: "#3a3e44",
  label: "#9097a1",
  grid: {
    fine: { color: "#aab0b9", line: 0.13, dot: 0.55, width: 1 },
    major: { color: "#c5cad1", line: 0.21, dot: 0.68, width: 1 },
    every: 5,
  },
  axes: { color: "#aab0b9", alpha: 0.35, width: 1 },
  guide: {
    track: { color: "#c3c8cf", alpha: 0.85, dash: [4, 4], width: 1 },
    columns: { color: "#8b929c", alpha: 0.65, dash: [2, 4], width: 1 },
  },
  sel: { color: "#a9c7ff", halo: 0.28 },
  hover: { color: "#a9c7ff", alpha: 0.5 },
  preview: "#d7dbe1",
  snap: "#ffffff",
  ai: "#5fd1a0",
  accent: "#d9822b",
  rev: revDark("#5fd1a0", "#f0a04a", "#8ab4f8", "#ff7676"),
  glow: { blur: 5, on: false },
};

/** Feldbus: dunkles Blatt im Design der Webseite: Tannenschwarz, Fang und Nullpunkt grün, KI lindgrün, Auswahl blau, freie Anschlüsse gelb. */
export const FELDBUS: SheetTheme = {
  id: "feldbus",
  name: "Feldbus",
  note: "Tannenschwarz mit Grün, Lindgrün und Blau",
  dark: true,
  paper: "#141d19",
  ink: "#d3ddd7",
  tone: { ...DEFAULT_TONE, minContrast: 3.2 },
  backdrop: "#0c1914",
  frame: "#20332b",
  label: "#a9b8b0",
  grid: {
    fine: { color: "#9fb2a8", line: 0.15, dot: 0.62, width: 1 },
    major: { color: "#bccbc3", line: 0.27, dot: 0.78, width: 1 },
    every: 5,
  },
  axes: { color: "#1fb46a", alpha: 0.3, width: 1 },
  guide: {
    track: { color: "#1fb46a", alpha: 0.9, dash: [4, 4], width: 1 },
    columns: { color: "#9fb2a8", alpha: 0.5, dash: [4, 4], width: 1 },
  },
  sel: { color: "#4b8dfa", halo: 0.3 },
  hover: { color: "#4b8dfa", alpha: 0.55 },
  preview: "#b9d4ff",
  snap: "#1fb46a",
  ai: "#b4df4c",
  accent: "#f2b81f",
  rev: revDark("#3fcf8e", "#ff9a3c", "#5aa0ff", "#ff6b6b"),
  glow: { blur: 6, on: false },
};

/** Dracula: die Farben des bekannten Dracula-Themas; Fang pink, Nullpunkt violett, KI grün, Auswahl cyan, freie Anschlüsse orange. */
export const DRACULA: SheetTheme = {
  id: "dracula",
  name: "Dracula",
  note: "Violettgrau mit Pastellfarben",
  dark: true,
  paper: "#282a36",
  ink: "#f8f8f2",
  tone: { ...DEFAULT_TONE, minContrast: 3.6 },
  backdrop: "#1e1f29",
  frame: "#44475a",
  label: "#bfc3d9",
  grid: {
    fine: { color: "#6272a4", line: 0.22, dot: 0.7, width: 1 },
    major: { color: "#8b97c6", line: 0.34, dot: 0.85, width: 1 },
    every: 5,
  },
  axes: { color: "#bd93f9", alpha: 0.4, width: 1 },
  guide: {
    track: { color: "#ff79c6", alpha: 0.9, dash: [4, 4], width: 1 },
    columns: { color: "#6272a4", alpha: 0.75, dash: [2, 4], width: 1 },
  },
  sel: { color: "#8be9fd", halo: 0.3 },
  hover: { color: "#8be9fd", alpha: 0.55 },
  preview: "#bd93f9",
  snap: "#ff79c6",
  ai: "#50fa7b",
  accent: "#ffb86c",
  rev: revDark("#50fa7b", "#ffb86c", "#8be9fd", "#ff5555"),
  glow: { blur: 6, on: false },
};

export const SHEET_THEMES: SheetTheme[] = [LEITWARTE, BLAUPAUSE, PHOSPHOR, PAPIER, GRAPHIT, FELDBUS, DRACULA];

export const themeById = (id: string | null | undefined): SheetTheme | undefined => SHEET_THEMES.find((t) => t.id === id);

// ---------------------------------------------------------------- Auflösen

export const hexRgb = (h: string): [number, number, number] => {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(h);
  return m ? [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)] : [128, 128, 128];
};

/** `#rrggbb` + Deckkraft → `rgba(…)`. */
export const rgba = (hex: string, a: number): string => {
  const [r, g, b] = hexRgb(hex);
  return `rgba(${r},${g},${b},${a})`;
};

export interface PaletteStroke {
  color: string;
  dash: number[];
  width: number;
}

/** Fertige Farben einer Vorlage für das Zeichnen. Felder `bg`, `label`, `sel`, `hover`, `ai`, `font` heissen wie früher in `readTheme`. */
export interface SheetPalette {
  id: string;
  dark: boolean;
  /** Grund ausserhalb des Blatts */
  bg: string;
  /** Rand des Blatts */
  line: string;
  label: string;
  font: string;
  sel: string;
  /** Schein hinter der Auswahl (Farbe mit Deckkraft) */
  selHalo: string;
  hover: string;
  /** Füllung des Aufziehrahmens */
  hoverFill: string;
  preview: string;
  snap: string;
  ai: string;
  accent: string;
  rev: Record<string, string>;
  grid: { fine: { line: string; dot: string; width: number }; major: { line: string; dot: string; width: number }; every: number; majorOn: boolean };
  axes: { color: string; width: number };
  track: PaletteStroke;
  columns: PaletteStroke;
  /** Unschärfe des Scheins in Pixeln; 0 = aus */
  glow: number;
  /** Kasten des Hinweises am Fangpunkt */
  hintBg: string;
  hintFg: string;
  /** Vorschau, die abgelehnt würde (neben dem Blatt); wie `--danger` der Oberfläche */
  danger: string;
  /** Grund neben dem Blatt: schräge Schraffur, der Bereich ist gesperrt */
  hatch: string;
}

export interface ThemeOptions {
  /** Hauptraster zeigen */
  major: boolean;
  /** jede n-te Linie ist Hauptraster; fehlt oder `null`: wie die Vorlage */
  every?: number | null;
  /** Schein: `null` = wie die Vorlage */
  glow: boolean | null;
  font: string;
}

const stroke = (g: GuideStroke): PaletteStroke => ({ color: rgba(g.color, g.alpha), dash: g.dash, width: g.width });

export function resolveSheetTheme(t: SheetTheme, o: ThemeOptions): SheetPalette {
  const glowOn = o.glow ?? t.glow.on;
  const every = o.every ?? t.grid.every;
  return {
    id: t.id,
    dark: t.dark,
    bg: t.backdrop,
    line: t.frame,
    label: t.label,
    font: o.font,
    sel: t.sel.color,
    selHalo: rgba(t.sel.color, t.sel.halo),
    hover: rgba(t.hover.color, t.hover.alpha),
    hoverFill: rgba(t.hover.color, 0.12),
    preview: t.preview,
    snap: t.snap,
    ai: t.ai,
    accent: t.accent,
    rev: t.rev,
    grid: {
      fine: { line: rgba(t.grid.fine.color, t.grid.fine.line), dot: rgba(t.grid.fine.color, t.grid.fine.dot), width: t.grid.fine.width },
      major: { line: rgba(t.grid.major.color, t.grid.major.line), dot: rgba(t.grid.major.color, t.grid.major.dot), width: t.grid.major.width },
      every,
      majorOn: o.major && every > 1,
    },
    axes: { color: rgba(t.axes.color, t.axes.alpha), width: t.axes.width },
    track: stroke(t.guide.track),
    columns: stroke(t.guide.columns),
    glow: glowOn ? t.glow.blur : 0,
    hintBg: "rgba(20,24,28,0.92)",
    hintFg: "#f0f0f0",
    danger: t.dark ? "#ff6b5e" : "#c4291c",
    hatch: t.dark ? "rgba(150,156,164,0.16)" : "rgba(96,102,110,0.16)",
  };
}

const looks = new WeakMap<SheetTheme, Look>();

/** Farbabbildung des Blatts einer Vorlage (einmal je Vorlage gebaut, mit ihrem Farb-Zwischenspeicher). */
export function lookOf(t: SheetTheme): Look {
  let l = looks.get(t);
  if (!l) {
    l = !t.tone && t.paper === PAPIER.paper && t.ink === PAPIER.ink
      ? LIGHT_LOOK
      : inkLook(hexRgb(t.paper), hexRgb(t.ink), t.tone ?? null);
    looks.set(t, l);
  }
  return l;
}

// ---------------------------------------------------------------- Kontrast (für Prüfung und Kacheln)

const lin = (v: number) => {
  const c = v / 255;
  return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
};
const lum = ([r, g, b]: [number, number, number]) => 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);

/** Kontrastverhältnis zweier Farben (WCAG), 1 … 21. */
export function contrast(a: [number, number, number], b: [number, number, number]): number {
  const la = lum(a);
  const lb = lum(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}
