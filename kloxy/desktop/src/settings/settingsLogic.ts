// Pure logic of the settings windows (key list, typical, rename, sheet folders). No React, no DOM.

import type { ChoiceSetting, NumberSetting, RawSettings, Settings, SettingDef, FolderNode, FolderRule, FolderTree, RenameInfo, RenamePreview, TypicalInfo, TypicalList } from "./ipc";

// ---------------------------------------------------------------- key list

/** One row of the key list: group, keys, effect. */
export interface KeyRow {
  group: string;
  keys: string;
  what: string;
  tip?: string;
}

/** The part of a registry command that the key list reads. */
export interface KeyCommand {
  id: string;
  label: string;
  keys?: string;
  desc?: string;
}

/** Keys that do not belong to a register command (they live in `App.tsx` and in the tools). */
export const EXTRA_KEYS: KeyRow[] = [
  { group: "Allgemein", keys: "Strg+K", what: "Befehlszeile (Buchstaben tippen genügt)" },
  { group: "Allgemein", keys: "Enter, Leertaste", what: "Letzten Befehl wiederholen" },
  { group: "Allgemein", keys: "Esc", what: "Vorgang abbrechen, Werkzeug beenden" },
  { group: "Zeichnen", keys: "Tab (Leitung)", what: "Knick wechseln" },
  { group: "Zeichnen", keys: "Ziffern, Enter (Leitung)", what: "Länge tippen und zeichnen" },
  { group: "Zeichnen", keys: "Rechtsklick (Werkzeug)", what: "Vorgang abbrechen, Vieleck beenden" },
  { group: "Bearbeiten", keys: "Pfeiltasten", what: "Auswahl um einen Rasterschritt verschieben (Umschalt: fünf)" },
  { group: "Bearbeiten", keys: "Rechtsklick (Auswahl)", what: "Kontextmenü: Einträge zu Gerät, Leitung, Text und leerer Fläche" },
  { group: "Bearbeiten", keys: "Strg+Klick", what: "Verweis des Geräts folgen" },
  { group: "Navigation", keys: "Maus-Seitentasten", what: "Zurück und vor im Verlauf (wie Alt+←/→)" },
  { group: "Navigation", keys: "Strg+Mausrad", what: "Zoomen" },
  { group: "Navigation", keys: "Mittlere Maustaste ziehen", what: "Ansicht verschieben (läuft beim Loslassen kurz aus)" },
  { group: "Navigation", keys: "Umschalt+Mausrad", what: "Ansicht seitwärts verschieben (breite Blätter)" },
];

const GROUPS: [RegExp, string][] = [
  [/^file\./, "Datei"],
  [/^(edit|nav|xlink)\./, "Bearbeiten"],
  [/^(tool|mod|arr|align|insert)\./, "Zeichnen und Ändern"],
  [/^(view|ws|sheet)\./, "Ansicht und Blätter"],
  [/^(check|sim|rev|out)\./, "Prüfen"],
];

/** All rows: the commands that have keys, grouped by id prefix, then the extra keys. */
export function keyRows(commands: readonly KeyCommand[]): KeyRow[] {
  const rows: KeyRow[] = [];
  for (const c of commands) {
    if (!c.keys) continue;
    rows.push({ group: GROUPS.find(([re]) => re.test(c.id))?.[1] ?? "Allgemein", keys: c.keys, what: c.label, tip: c.desc });
  }
  return [...rows, ...EXTRA_KEYS];
}

/** Rows that contain every search word, and their groups in order of appearance. */
export function filterKeyRows(rows: KeyRow[], q: string): { shown: KeyRow[]; groups: string[] } {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = rows.filter((r) => words.every((w) => `${r.keys} ${r.what} ${r.group}`.toLowerCase().includes(w)));
  return { shown, groups: [...new Set(shown.map((r) => r.group))] };
}

// ---------------------------------------------------------------- settings

/** Parse the complete decimal input; named automatic values are selected separately. */
export function parseSettingNumber(raw: string, { min, max }: Pick<NumberSetting, "min" | "max">): number | null {
  const text = raw.trim().replace(",", ".");
  if (!/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:e[+-]?\d+)?$/i.test(text)) return null;
  const value = Number(text);
  return value >= min && value <= max ? value : null;
}

/** Cost limit input: not a number or negative means no limit. */
export const costLimit = (raw: string): number => Math.max(0, parseFloat(raw) || 0);

/** Patch for switching "automatic" mode: switching it off also leaves the mode if it was the current one. */
export function allowAutoPatch(allow: boolean, mode: string): { allow_auto: boolean; mode?: "freigabe" } {
  return { allow_auto: allow, ...(allow ? {} : mode === "automatisch" ? { mode: "freigabe" as const } : {}) };
}

/** What a folder row shows: a chosen folder that does not exist is shown as missing, an empty one as the default. */
export function pathRowText(missing: string[], value: string, shown: string): { gone: boolean; title: string; text: string } {
  const gone = missing.includes(value) && !!value;
  return {
    gone,
    title: gone ? `Ordner fehlt, es gilt die Vorgabe: ${value}` : value || shown,
    text: gone ? `fehlt: ${value}` : value || (shown ? `Vorgabe: ${shown}` : "Vorgabe"),
  };
}

// ---------------------------------------------------------------- insert typical

/** Place of the pointer (the middle of the typical): only valid with finite numbers. */
export function typicalPlace(at?: { page: number; x: number; y: number }): { page: number; x: number; y: number } | null {
  return at && [at.page, at.x, at.y].every(Number.isFinite) ? at : null;
}

/** Why the typical cannot be inserted (empty: it can). */
export function typicalError(info: TypicalList | null, hasPlace: boolean): string {
  if (info && !info.is_project) return "Typicals gibt es nur in einem Schema, nicht im Einzelblatt.";
  if (info && !(hasPlace ? true : info.page_is_principle)) return `Blatt ${info.page} ist kein Prinzipschema: Typicals gehören auf ein Prinzip-Blatt.`;
  return "";
}

export const typicalCanInsert = (t: TypicalInfo | undefined, plant: string, info: TypicalList | null): boolean => !!t && !!plant.trim() && !!info?.is_project;

/** Sheet for the typical: the pointer's sheet, else the current one. */
export const typicalPage = (at: { page: number } | null, info: TypicalList | null): number => at?.page ?? info?.page ?? 0;

/** Argument of `pr.typical`: with a place the middle point is given. */
export function typicalInsertArg(id: string, plant: string, page: number, at: { x: number; y: number } | null): string {
  const place = at ? `;mitte=${at.x},${at.y}` : "";
  return `typ=${id};anlage=${plant.trim()};blatt=${page}${place}`;
}

/** Argument of `tool.typical` (place with the mouse). */
export const typicalPickArg = (id: string, plant: string): string => `typ=${id};anlage=${plant.trim()}`;

export function typicalSummary(t: TypicalInfo): string {
  return `Aggregate: ${t.aggregates.join(", ") || "keine"}, ${t.pipes} Rohre, etwa ${Math.round(t.size[0])} × ${Math.round(t.size[1])} pt`;
}

export const typicalPlaceText = (page: number, at: { x: number; y: number } | null): string => `Blatt ${page}: ${at ? `Mitte bei ${Math.round(at.x)} / ${Math.round(at.y)}` : "unten links"}`;

// ---------------------------------------------------------------- rename aggregate

/** Number and name fields for the chosen aggregate (empty when none). */
export function renameFields(info: RenameInfo, id: number | null): { num: string; name: string } {
  const a = info.rows.find((r) => r.id === id);
  return { num: a ? String(parseInt(a.num, 10)) : "", name: a?.name ?? "" };
}

export function renameError(info: RenameInfo | null): string {
  if (info && !info.is_project) return "Umbenennen geht nur in einem Schema.";
  if (info && info.rows.length === 0) return "Im Schema sind noch keine Aggregate.";
  return "";
}

/** Argument of `pr.rename`; a semicolon in the name would cut the argument. */
export const renameArg = (id: number, num: string, name: string): string => `id=${id};nummer=${num.trim()};name=${name.replace(/;/g, ",")}`;

export const aggregateLabel = (r: { anl: string; tag: string; name: string }): string => `=${r.anl}  ${r.tag}  ${r.name}`;

/** The preview message that only asks for input is muted, any other message is an error. */
export const previewIsHint = (p: RenamePreview): boolean => p.message.startsWith("Nummer und Bezeichnung");

/** The first few edits of the preview and how many are left out. */
export function previewEdits(p: RenamePreview, limit = 5): { shown: RenamePreview["edits"]; more: number } {
  return { shown: p.edits.slice(0, limit), more: Math.max(0, p.edits.length - limit) };
}

// ---------------------------------------------------------------- sheet folders

/** Rule fields as the inputs hold them (numbers as text). */
export interface RuleFields {
  anl: string;
  ort: string;
  from: string;
  to: string;
  text: string;
}

export const EMPTY_RULE: RuleFields = { anl: "", ort: "", from: "", to: "", text: "" };

/** The tree as a flat list in display order, with the depth of each folder. */
export const flatFolders = (n: FolderNode[], depth = 0): { n: FolderNode; depth: number }[] => n.flatMap((x) => [{ n: x, depth }, ...flatFolders(x.children, depth + 1)]);

export const ruleFields = (r: FolderRule): RuleFields => ({ anl: r.anl, ort: r.ort, from: r.from?.toString() ?? "", to: r.to?.toString() ?? "", text: r.text });

/** Rule part of a folder argument; a semicolon in the text would cut the argument. */
export const ruleArg = (rule: RuleFields): string => `anl=${rule.anl};ort=${rule.ort};von=${rule.from};bis=${rule.to};text=${rule.text.replace(/;/g, ",")}`;

export const cleanFolderName = (name: string): string => name.trim().replace(/;/g, ",");

/** Arguments of `proj.folders`. */
export const folderArg = {
  create: (clean: string, parent?: number): string => `aktion=neu;name=${clean}${parent === undefined ? "" : `;eltern=${parent}`}`,
  rename: (id: number, clean: string): string => `aktion=umbenennen;id=${id};name=${clean}`,
  remove: (id: number): string => `aktion=loeschen;id=${id}`,
  smart: (clean: string, rule: RuleFields): string => `aktion=intelligent;name=${clean};${ruleArg(rule)}`,
  rule: (id: number, rule: RuleFields): string => `aktion=regel;id=${id};${ruleArg(rule)}`,
  addPage: (id: number, page: string): string => `aktion=blatt_dazu;id=${id};blatt=${page}`,
  removePage: (id: number, page: number): string => `aktion=blatt_weg;id=${id};blatt=${page}`,
  standard: "aktion=standard",
  cleanup: "aktion=abgleich;fehlende=ja",
};

export const foldersError = (tree: FolderTree | null): string => (tree && !tree.available ? "Ordner für Blätter gibt es nur in einem Schema, nicht im Einzelblatt." : "");

/** Pages that are not yet in the folder. */
export const addablePages = (tree: FolderTree, cur: FolderNode) => tree.pages.filter((p) => !cur.pages.some((x) => x.num === p.num));

export const folderTitle = (cur: FolderNode): string => `${cur.name}${cur.smart ? `, intelligent: ${cur.rule_text}` : ""}`;

export const unsortedText = (tree: FolderTree): string => `${tree.unsorted.length} von ${tree.pages.length} Blättern liegen in keinem Ordner.`;

// ---------------------------------------------------------------- registry views

/** A number setting as the number row reads it; `undefined` when the definition is not a number. */
export function numberView(d: SettingDef | undefined): NumberSetting | undefined {
  if (!d || d.kind.type !== "number") return undefined;
  const { min, max, presets, automatic } = d.kind;
  return { label: d.label, help: d.help, min, max, unit: d.unit, presets, automatic };
}

/** A choice setting as the choice row reads it. */
export function choiceView<T extends string>(d: SettingDef | undefined): ChoiceSetting<T> | undefined {
  if (!d || d.kind.type !== "choice") return undefined;
  return { label: d.label, help: d.help, options: d.kind.options as { value: T; label: string }[] };
}

/** The settings of the program with the views the controls read, all made from the definitions of the registry. */
export function withViews(raw: RawSettings): Settings {
  const def = (key: string) => raw.definitions.find((d) => d.key === key);
  const need = <T,>(v: T | undefined, key: string): T => {
    if (!v) throw new Error(`Einstellung ${key} fehlt in der Registry`);
    return v;
  };
  return {
    ...raw,
    numbers: {
      "sheet.grid": need(numberView(def("sheet.grid")), "sheet.grid"),
      "sheet.snap_radius_px": need(numberView(def("sheet.snap_radius_px")), "sheet.snap_radius_px"),
    },
    choices: {
      "numbering.terminal_insert": need(choiceView(def("numbering.terminal_insert")), "numbering.terminal_insert"),
      "ui.scroll": need(choiceView(def("ui.scroll")), "ui.scroll"),
      "sheet.grid_style": need(choiceView(def("sheet.grid_style")), "sheet.grid_style"),
      "sheet.crosshair": need(choiceView(def("sheet.crosshair")), "sheet.crosshair"),
    },
  };
}

/** The definitions the window shows at a level: the simple mode shows only the basic settings, a search finds all. */
export function visibleDefs(defs: readonly SettingDef[], simple: boolean, query: string): SettingDef[] {
  const q = query.trim().toLowerCase();
  if (q) return defs.filter((d) => [d.label, d.key, d.help, ...d.synonyms].some((t) => t.toLowerCase().includes(q)));
  return defs.filter((d) => !simple || d.level === "basis");
}

/** The list a setting holds (empty when the definition is missing or holds no list). */
export function listSetting(defs: readonly SettingDef[], key: string): string[] {
  const v = defs.find((d) => d.key === key)?.value;
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
}
