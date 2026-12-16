// Pure logic of the project windows (project data, company profile, translate, project settings). No React, no DOM.

import type { Attribute, FieldChoice, ProjectData, ProjectSettings, SheetType, SheetTypeRule, Target, TransAction, TransTable } from "./ipc";

// ---------------------------------------------------------------- attributes

/** One row of the attribute table: the attribute and the description of its current target. */
export interface AttrRow {
  a: Attribute;
  text: string;
}

type RectCompare = (a: number[], b: number[]) => boolean;

/** The key of the target select: none, a header cell (h0..), a known field (f0..) or the current field not in the list. */
export function targetKey(t: Target, fields: FieldChoice[], same: RectCompare): string {
  if (t === "None") return "none";
  if ("Header" in t) return `h${t.Header}`;
  const i = fields.findIndex((f) => same(f.rect, t.Field.rect));
  return i >= 0 ? `f${i}` : "cur";
}

/** The target for a select key (the inverse of `targetKey`). */
export function targetFrom(key: string, row: AttrRow, fields: FieldChoice[]): Target {
  if (key === "none") return "None";
  if (key === "cur") return row.a.target;
  if (key.startsWith("h")) return { Header: parseInt(key.slice(1), 10) };
  const f = fields[parseInt(key.slice(1), 10)];
  return { Field: { rect: f.rect, label: f.label } };
}

/** Why the labels cannot be saved (empty: they can). */
export function labelsOk(rows: AttrRow[]): string {
  const names = rows.map((r) => r.a.label.trim().toLowerCase());
  if (names.some((n) => !n)) return "Jedes Attribut braucht eine Bezeichnung.";
  if (new Set(names).size !== names.length) return "Zwei Attribute haben dieselbe Bezeichnung.";
  return "";
}

export const newAttribute = (): Attribute => ({ label: "", value: "", target: "None" });

/** Rows for the project data: each attribute with the text of its target. */
export const dataRows = (d: ProjectData): AttrRow[] => d.attributes.map((a, i) => ({ a, text: d.target_texts[i] ?? "" }));

/** Rows for the company texts (no target text). */
export const textRows = (attrs: Attribute[]): AttrRow[] => attrs.map((a) => ({ a, text: "" }));

export const replaceAt = <T>(list: T[], i: number, item: T): T[] => list.map((x, k) => (k === i ? item : x));
export const removeAt = <T>(list: T[], i: number): T[] => list.filter((_, k) => k !== i);

/** Hint line of the project data window: the last message, else where the data is saved. */
export function dataHint(note: string, d: ProjectData | null): string | undefined {
  return note || (d && (d.saved ? (d.sidecar ? `Gespeichert in ${d.sidecar}` : "Im Projekt gespeichert") : "Noch nicht gespeichert: es gelten die Vorgaben aus dem Schema.")) || undefined;
}

// ---------------------------------------------------------------- company profile

/** The logo size from an input: a decimal comma is allowed, anything else is ignored (null). */
export function parseLogoSize(text: string): number | null {
  const v = parseFloat(text.replace(",", "."));
  return isNaN(v) ? null : v;
}

/** Hint line of the company window. */
export function companyHint(note: string, exists: boolean | undefined): string | undefined {
  return note || (exists === false ? "Im Ordner liegt noch kein Profil: es gelten die Vorgaben, gespeichert wird beim ersten Speichern." : undefined);
}

// ---------------------------------------------------------------- translate

export const TRANS_ACTIONS: { id: TransAction; label: string; hint: string }[] = [
  { id: "ersetzen", label: "Im Schema ersetzen", hint: "Feste Texte der Blätter mit der Tabelle ersetzen. Kennzeichen, Artikel und Anschlüsse bleiben." },
  { id: "zurueck", label: "Zurückübersetzen", hint: "Mit der umgekehrten Tabelle zurück in die Ausgangssprache." },
  { id: "fehlend", label: "Fehlende Wörter als CSV", hint: "Texte, die die Tabelle nicht kennt, als CSV (Semikolon) zum Ergänzen. Das Schema bleibt unverändert." },
  { id: "pdf", label: "PDF mit übersetzten Texten", hint: "Alle Blätter als PDF mit übersetzten Texten. Das Schema bleibt unverändert." },
];

/** Whether the action writes a file the user names (the button then says "Speichern unter"). */
export const needsTarget = (action: TransAction): boolean => action === "fehlend" || action === "pdf";

export const tableLabel = (t: TransTable): string => `${t.language} (${t.id}, ${t.entries} Einträge)`;

/** File name of a chosen table for the select. */
export const fileLabel = (path: string): string | undefined => path.split(/[\\/]/).pop();

export const missingCsvName = (tag: string): string => `Fehlende_Texte_${tag}.csv`;

/** Default PDF name: the output name with the language tag before the extension. */
export const translatedPdfName = (base: string, tag: string): string => base.replace(/\.pdf$/i, `_${tag}.pdf`);

// ---------------------------------------------------------------- project settings

export const OPTION_LABELS: Record<string, string> = { snap: "Fangen", grid: "Raster", lines: "Linien", trace: "Spur", color: "Farbe", frame: "Rahmen", memos: "Notizen" };

export const TAG_MODES: [string, string][] = [
  ["man", "von Hand"],
  ["knn", "fortlaufend"],
  ["nrm", "je Anlage"],
  ["bks", "nach Blatt und Pfad: -101M2"],
  ["kbs", "nach Pfad, Buchstabe vorne: -M1012"],
];

const PATH_MODES = ["bks", "kbs"];

/** The numbering mode is the first part of the tag format ("bks_..."). */
export const tagMode = (format: string): string => format.split("_")[0] ?? "";

/** Whether the mode numbers by path (it then has a pattern, index, strips and cables). */
export const isPathMode = (mode: string): boolean => PATH_MODES.includes(mode);

export const modePattern = (m: string): string => (m === "kbs" ? "{bk}{blatt}{pfad}" : "{blatt}{bk}{pfad}");

/** The tag format with another mode (the rest of the format stays). */
export const withMode = (format: string, m: string): string => [m, ...format.split("_").slice(1)].join("_");

/** The pattern in use: the own one, else that of the mode. */
export const effectivePattern = (pattern: string, mode: string): string => pattern.trim() || modePattern(mode);

/** An example tag for a pattern. */
export const exampleTag = (p: string, bk: string, blatt: number, pfad: number): string => "-" + p.replace("{blatt}", String(blatt)).replace("{bk}", bk).replace("{pfad}", String(pfad));

/** The maximum page count from an input: digits only, anything else keeps the current value. */
export const parseMaxPages = (text: string, current: number): number => (/^\d*$/.test(text) ? parseInt(text || "0", 10) : current);

export const toggleOption = (options: string[], word: string, on: boolean): string[] => (on ? [...options, word] : options.filter((x) => x !== word));

/** The changes between the saved and the edited settings, as (key, value) pairs for the core. */
export function settingsChanges(s: ProjectSettings | null, v: ProjectSettings | null): [string, string][] {
  if (!s || !v) return [];
  const c: [string, string][] = [];
  if (v.norm !== s.norm) c.push(["norm", v.norm]);
  if (v.tag_format !== s.tag_format) c.push(["kennzeichen", v.tag_format]);
  if (v.max_pages !== s.max_pages) c.push(["blattzahl", String(v.max_pages)]);
  if (v.options.join(" ") !== s.options.join(" ")) c.push(["optionen", v.options.join(" ")]);
  if (v.hide !== s.hide) c.push(["hide", v.hide]);
  if (v.tag_profile !== s.tag_profile) c.push(["profil", v.tag_profile]);
  if (v.tag_pattern.trim() !== s.tag_pattern) c.push(["muster", v.tag_pattern.trim()]);
  if (v.tag_reorder !== s.tag_reorder) c.push(["index", v.tag_reorder ? "neu" : "stabil"]);
  if (v.tag_split_strips !== s.tag_split_strips) c.push(["leisten", v.tag_split_strips ? "aufteilen" : "ganz"]);
  if (v.tag_cables_serial !== s.tag_cables_serial) c.push(["kabel", v.tag_cables_serial ? "fortlaufend" : "pfad"]);
  return c;
}

/** The rule of `sheet`, empty when the company has none. */
export function sheetRule(rules: SheetTypeRule[] | undefined, sheet: SheetType): SheetTypeRule {
  return rules?.find((r) => r.sheet === sheet) ?? { sheet, form: null, dcc: "" };
}

/** The rules with `rule` in place of the one of its type; a rule without form and class is left out. */
export function withSheetRule(rules: SheetTypeRule[] | undefined, rule: SheetTypeRule): SheetTypeRule[] {
  const rest = (rules ?? []).filter((r) => r.sheet !== rule.sheet);
  return rule.form || rule.dcc?.trim() ? [...rest, rule] : rest;
}
