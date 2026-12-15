// Pure logic of the settings window: what a scope shows, where a value comes from, what differs, search, edits.
// No React, no DOM. The window draws what the registry sends; nothing about a single setting is listed here.

import type { Placeholder, SettingDef, SettingKind, SettingLevel, SettingOrigin, SettingScope } from "./ipc";
import { parseSettingNumber } from "./settingsLogic";

export const SCOPES: { id: SettingScope; label: string }[] = [
  { id: "user", label: "Benutzer" },
  { id: "company", label: "Firma" },
  { id: "project", label: "Projekt" },
];

export const ORIGIN_LABEL: Record<SettingOrigin, string> = { default: "Vorgabe", user: "Benutzer", company: "Firma", project: "Projekt" };

/** What the person may change: the role "maintains the company standard" and whether a project is open. */
export interface Who {
  manager: boolean;
  project: boolean;
}

// ---------------------------------------------------------------- values and origin

/** Same value, whatever the order of the keys of an object. */
export function sameValue(a: unknown, b: unknown): boolean {
  const norm = (v: unknown): unknown => (Array.isArray(v) ? v.map(norm) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).sort(([x], [y]) => (x < y ? -1 : 1)).map(([k, x]) => [k, norm(x)])) : v);
  return JSON.stringify(norm(a)) === JSON.stringify(norm(b));
}

/** A setting as one scope shows it. */
export interface Shown {
  value: unknown;
  origin: SettingOrigin;
  /** the company fixed the value: a project cannot change it */
  locked: boolean;
  /** what the level above gives when this layer holds nothing */
  inherited: unknown;
  /** this layer holds a value that differs from the level above */
  deviates: boolean;
}

export const offers = (d: SettingDef, scope: SettingScope): boolean => d.scopes.includes(scope);

export function shown(d: SettingDef, scope: SettingScope): Shown {
  if (scope === "company") {
    const own = d.company ?? null;
    return { value: own ?? d.default, origin: own === null ? "default" : "company", locked: d.locked, inherited: d.default, deviates: own !== null && !sameValue(own, d.default) };
  }
  if (scope === "project") {
    // the company layer as the project sees it: the version it follows
    const inherited = (d.followed === undefined ? d.company : d.followed) ?? d.default;
    const own = d.project ?? null;
    return { value: d.value, origin: d.origin, locked: d.locked, inherited, deviates: !d.locked && own !== null && !sameValue(own, inherited) };
  }
  return { value: d.value, origin: d.origin, locked: false, inherited: d.default, deviates: !sameValue(d.value, d.default) };
}

/** Whether the person may change the value in this scope, and if not, why (one line for the tooltip). */
export function editable(d: SettingDef, scope: SettingScope, who: Who): { ok: boolean; why: string } {
  if (!offers(d, scope)) return { ok: false, why: "In dieser Ebene nicht einstellbar" };
  if (scope === "company" && !who.manager) return { ok: false, why: "Firmenwerte ändert nur, wer den Firmenstandard pflegt" };
  if (scope === "project" && !who.project) return { ok: false, why: "Kein Projekt geöffnet" };
  if (scope === "project" && d.locked) return { ok: false, why: "Von der Firma festgelegt" };
  return { ok: true, why: "" };
}

/** What a reset writes: the user always has a value (the program's default), the company and the project take theirs away (`null`). */
export const resetValue = (d: SettingDef, scope: SettingScope): unknown => (scope === "user" ? d.default : null);

/** One line for the footer when the scope cannot be changed by this person; empty when it can. */
export function scopeNote(scope: SettingScope, who: Who): string {
  if (scope === "company" && !who.manager) return "Firmenwerte ändert nur, wer den Firmenstandard pflegt (Daten, Benutzer)";
  if (scope === "project" && !who.project) return "Kein Projekt geöffnet";
  return "";
}

/** The company may fix the value for its projects: only in the company scope, only for the person who maintains the standard. */
export const canLock = (d: SettingDef, scope: SettingScope, who: Who): boolean => scope === "company" && who.manager && d.lockable && offers(d, "company");

// ---------------------------------------------------------------- what the window lists

/** What the window shows: one scope, simple mode (basic level only) or all levels, the differences only, one area or all. */
export interface View {
  scope: SettingScope;
  simple: boolean;
  deviations: boolean;
  /** `null`: all areas */
  area: string | null;
}

const inScope = (d: SettingDef, v: Pick<View, "scope" | "simple" | "deviations">): boolean => offers(d, v.scope) && (!v.simple || d.level === "basis") && (!v.deviations || shown(d, v.scope).deviates);

/** The settings the list shows, in the order of the registry. */
export const rowsOf = (defs: readonly SettingDef[], v: View): SettingDef[] => defs.filter((d) => inScope(d, v) && (v.area === null || d.area === v.area));

export interface AreaEntry {
  id: string;
  label: string;
  /** how many settings the area shows now */
  count: number;
}

/** The areas of the tree: every area that has a setting at all, in the order of the plan, with what each shows in this view. */
export function areaEntries(defs: readonly SettingDef[], v: View, extras: readonly Extra[] = []): AreaEntry[] {
  const found = new Map<string, { label: string; rank: number; count: number }>();
  for (const d of defs) {
    const e = found.get(d.area) ?? { label: d.area_label, rank: d.area_rank, count: 0 };
    if (inScope(d, v)) e.count += 1;
    found.set(d.area, e);
  }
  // a part that is no setting but is the area's content in this scope counts like a row
  for (const x of extras) if (x.counted && x.scope === v.scope && !v.deviations) {
    const e = found.get(x.area);
    if (e) e.count += 1;
  }
  return [...found].sort((a, b) => a[1].rank - b[1].rank).map(([id, e]) => ({ id, label: e.label, count: e.count }));
}

/** The first area of the tree that shows something, else the first. */
export function firstArea(entries: readonly AreaEntry[]): string | null {
  return (entries.find((e) => e.count > 0) ?? entries[0])?.id ?? null;
}

export interface Group {
  key: string;
  /** empty: no header (a single group needs none) */
  title: string;
  defs: SettingDef[];
}

/** The rows under their headers: by group inside an area, by area and group when the list spans all areas. */
export function groupRows(rows: readonly SettingDef[], allAreas: boolean): Group[] {
  const sorted = rows.map((d, i) => [d, i] as const).sort((a, b) => a[0].area_rank - b[0].area_rank || a[1] - b[1]).map(([d]) => d);
  const out: Group[] = [];
  for (const d of sorted) {
    const key = allAreas ? `${d.area}/${d.section}` : d.section;
    const g = out.find((x) => x.key === key);
    if (g) g.defs.push(d);
    else out.push({ key, title: "", defs: [d] });
  }
  for (const g of out) {
    const d = g.defs[0];
    if (allAreas) {
      const many = out.filter((x) => x.defs[0].area === d.area).length > 1;
      g.title = many && d.section !== d.area_label ? `${d.area_label}: ${d.section}` : d.area_label;
    } else g.title = out.length > 1 ? d.section : "";
  }
  return out;
}

// ---------------------------------------------------------------- search

/** Lower case without accents; "oe", "ae" and "ue" count as the umlauts, so "Groesse" finds "Grösse". */
export function normalize(text: string): string {
  return text
    .toLowerCase()
    .replace(/ß/g, "ss")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/ae/g, "a")
    .replace(/oe/g, "o")
    .replace(/ue/g, "u");
}

/** A part of the window that is no setting of the registry (a plug-in), found by the search like one. */
export interface Extra {
  id: string;
  area: string;
  scope: SettingScope;
  label: string;
  synonyms: string[];
  /** the part is content of its area: the area shows in the tree even when it has no setting in this scope */
  counted?: boolean;
}

export interface Hit {
  /** the key of the setting, or the id of the plug-in */
  id: string;
  label: string;
  /** "Area: group" for the list */
  where: string;
  scopes: SettingScope[];
  level: SettingLevel;
  area: string;
  extra: boolean;
}

/** How well one word fits a setting: the label first, then synonyms, key, group and area, the help last; 0 = not at all. */
function score(word: string, label: string, synonyms: string[], key: string, place: string, help: string): number {
  if (label.startsWith(word)) return 100;
  if (label.includes(word)) return 80;
  if (synonyms.some((s) => s.startsWith(word))) return 70;
  if (synonyms.some((s) => s.includes(word))) return 60;
  if (key.includes(word)) return 40;
  if (place.includes(word)) return 30;
  if (help.includes(word)) return 20;
  return 0;
}

/** Every setting and plug-in that has all words of the query, best first; the level does not matter. */
export function searchHits(defs: readonly SettingDef[], extras: readonly Extra[], query: string): Hit[] {
  const words = normalize(query).split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const labels = new Map(defs.map((d) => [d.area, d.area_label]));
  const found: { hit: Hit; score: number; at: number }[] = [];
  const consider = (hit: Hit, label: string, synonyms: string[], key: string, place: string, help: string) => {
    const scores = words.map((w) => score(w, normalize(label), synonyms.map(normalize), normalize(key), normalize(place), normalize(help)));
    if (scores.every((s) => s > 0)) found.push({ hit, score: scores.reduce((a, b) => a + b, 0), at: found.length });
  };
  for (const d of defs) {
    const where = d.section && d.section !== d.area_label ? `${d.area_label}: ${d.section}` : d.area_label;
    consider({ id: d.key, label: d.label, where, scopes: d.scopes, level: d.level, area: d.area, extra: false }, d.label, d.synonyms, d.key, `${d.area_label} ${d.section}`, d.help);
  }
  for (const x of extras) {
    const area = labels.get(x.area) ?? x.area;
    consider({ id: x.id, label: x.label, where: area, scopes: [x.scope], level: "basis", area: x.area, extra: true }, x.label, x.synonyms, x.id, area, "");
  }
  return found.sort((a, b) => b.score - a.score || a.at - b.at).map((f) => f.hit);
}

/** Where the window goes to: the scope, the area and the setting to highlight. */
export interface Target {
  key?: string;
  scope?: SettingScope;
  area?: string;
}

/** Opening a hit: stays in the scope when the setting is there, else the first scope it has; an expert setting ends simple mode. */
export function openHit(hit: Hit, current: SettingScope): { scope: SettingScope; area: string; key: string; simple: boolean | null } {
  return { scope: hit.scopes.includes(current) ? current : (hit.scopes[0] ?? current), area: hit.area, key: hit.id, simple: hit.level === "experte" ? false : null };
}

/** Where a deep link goes to: its setting decides area and scope; a scope that does not offer it is replaced. */
export function resolveTarget(defs: readonly SettingDef[], t: Target, current: SettingScope): { scope: SettingScope; area: string | null; key: string | null; simple: boolean | null } {
  const d = t.key ? defs.find((x) => x.key === t.key) : undefined;
  // a part of the window that is no setting (a plug-in) is named by its area and its id
  if (!d) return { scope: t.scope ?? current, area: t.area ?? null, key: t.area ? (t.key ?? null) : null, simple: null };
  const scope = t.scope && d.scopes.includes(t.scope) ? t.scope : d.scopes.includes(current) ? current : (d.scopes[0] ?? current);
  return { scope, area: d.area, key: d.key, simple: d.level === "experte" ? false : null };
}

// ---------------------------------------------------------------- keyboard

/** The index after an arrow key, Home or End in a list of `n` entries; `null` when the key does not move. */
export function stepIndex(i: number, key: string, n: number): number | null {
  if (n <= 0) return null;
  if (key === "ArrowDown") return Math.min(n - 1, i + 1);
  if (key === "ArrowUp") return Math.max(0, i - 1);
  if (key === "Home") return 0;
  if (key === "End") return n - 1;
  return null;
}

// ---------------------------------------------------------------- editing

/** The patch of the user's settings file for one setting: the key is the path in the file (`sheet.grid`). */
export function userPatch(key: string, value: unknown): Record<string, Record<string, unknown>> {
  const [group, field] = key.split(".");
  return { [group]: { [field]: value } };
}

export const decimal = (n: number): string => String(n).replace(".", ",");

type NumberKind = Extract<SettingKind, { type: "number" }>;

export const rangeText = (k: Pick<NumberKind, "min" | "max">, unit: string): string => `${decimal(k.min)} bis ${decimal(k.max)}${unit ? ` ${unit}` : ""}`;

/** What the field holds for a value: empty for the automatic value (its label shows as placeholder). */
export const numberText = (value: unknown, k: Pick<NumberKind, "automatic">): string => (typeof value !== "number" || value === k.automatic?.value ? "" : decimal(value));

/** The text of the field as a number: empty or the label of the automatic value is that value. */
export function parseNumber(raw: string, k: NumberKind, unit: string): { ok: true; value: number } | { ok: false; why: string } {
  const text = (unit && raw.trim().endsWith(unit) ? raw.trim().slice(0, -unit.length) : raw).trim();
  if (k.automatic && (text === "" || normalize(text) === normalize(k.automatic.label))) return { ok: true, value: k.automatic.value };
  const value = parseSettingNumber(text, k);
  return value === null ? { ok: false, why: `Zulässig: ${rangeText(k, unit)}` } : { ok: true, value };
}

/** The words a number field offers: the automatic value first, then the presets. */
export const numberChoices = (k: NumberKind, unit: string): string[] => [...(k.automatic ? [k.automatic.label] : []), ...k.presets.map((p) => `${decimal(p)}${unit ? ` ${unit}` : ""}`)];

/** The stored value for a chosen option: a number when the setting stores numbers (`2`), else the text. */
export const choiceValue = (code: string, current: unknown): string | number => (typeof current === "number" ? Number(code) : code);

/** A choice of few short options is a row of switches, else a list. */
export const choiceAsSwitches = (options: readonly { label: string }[]): boolean => options.length <= 3 && options.reduce((n, o) => n + o.label.length, 0) <= 26;

/** The pattern with a sample value for every placeholder. */
export function patternSample(pattern: string, placeholders: readonly Placeholder[]): string {
  return placeholders.reduce((text, p) => text.split(p.token).join(p.sample), pattern);
}

/** Why the pattern cannot be right (an unknown or unclosed placeholder); empty when it can be. */
export function patternProblem(pattern: string, placeholders: readonly Placeholder[]): string {
  const rest = placeholders.reduce((text, p) => text.split(p.token).join(""), pattern);
  const open = rest.match(/\{[^}]*\}?/);
  return open ? `Unbekannter Platzhalter ${open[0]}` : rest.includes("}") ? "Eine Klammer ist nicht geöffnet" : "";
}

/** The items of a list setting, one per line in the editor. */
export const listLines = (value: unknown): string[] => (Array.isArray(value) ? value.filter((x): x is string => typeof x === "string") : []);

export const parseLines = (text: string): string[] => text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);

/** The value of a list or record as one short line for the row. */
export function valueSummary(value: unknown): string {
  const n = Array.isArray(value) ? value.length : value && typeof value === "object" ? Object.keys(value).length : value ? 1 : 0;
  return n === 0 ? "leer" : n === 1 ? "1 Eintrag" : `${n} Einträge`;
}

export const jsonText = (value: unknown): string => JSON.stringify(value, null, 2);

export function parseJson(text: string): { ok: true; value: unknown } | { ok: false; why: string } {
  try {
    return { ok: true, value: JSON.parse(text) };
  } catch (e) {
    return { ok: false, why: e instanceof Error ? e.message : String(e) };
  }
}

/** How many settings differ in this scope (all levels): what the "Abweichungen" button shows. */
export const deviationCount = (defs: readonly SettingDef[], scope: SettingScope): number => defs.filter((d) => offers(d, scope) && shown(d, scope).deviates).length;
