// Pure logic of the settings window: the tree (a root per scope, pages below), what a page shows, what differs from the
// level above, search, edits. No React, no DOM. The window draws what the registry sends; nothing about a single setting
// is listed here.

import type { Placeholder, SettingDef, SettingKind, SettingLevel, SettingOrigin, SettingScope } from "./ipc";
import { parseSettingNumber } from "./settingsLogic";

/** The roots of the tree: the scope is the root. */
export const ROOTS: { scope: SettingScope; label: string }[] = [
  { scope: "user", label: "Programm" },
  { scope: "company", label: "Firmenstandard" },
  { scope: "project", label: "Projekt" },
];

export const rootLabel = (scope: SettingScope): string => ROOTS.find((r) => r.scope === scope)?.label ?? scope;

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

/** One line at the top of a page whose root this person cannot change; empty when it can. */
export function readOnlyNote(scope: SettingScope, who: Who): string {
  if (scope === "company" && !who.manager) return "Nur lesbar: Firmenwerte ändert, wer den Firmenstandard pflegt";
  if (scope === "project" && !who.project) return "Kein Projekt geöffnet";
  return "";
}

/** The company may fix the value for its projects: only in the company scope, only for the person who maintains the standard. */
export const canLock = (d: SettingDef, scope: SettingScope, who: Who): boolean => scope === "company" && who.manager && d.lockable && offers(d, "company");

/** The help worth an info button: empty when there is none or it only says the label again. */
export function usefulHelp(label: string, help: string): string {
  const words = (t: string) => normalize(t).split(/[^a-z0-9]+/).filter((w) => w.length > 2);
  const own = new Set(words(label));
  const said = words(help);
  return said.length === 0 || said.every((w) => own.has(w) || [...own].some((o) => o.startsWith(w) || w.startsWith(o))) ? "" : help.trim();
}

// ---------------------------------------------------------------- the tree and the pages

/** A part of the window that is no setting of the registry (a plug-in): it sits on a page and is found by the search. */
export interface Extra {
  id: string;
  /** the page */
  area: string;
  scope: SettingScope;
  label: string;
  synonyms: string[];
  /** the group title on the page; empty: none */
  section: string;
  /** before the settings of the page, else after them */
  first?: boolean;
  /** name and place of a page no setting names */
  page?: { label: string; rank: number };
}

/** A page under its root. */
export interface Page {
  scope: SettingScope;
  area: string;
  label: string;
}

export const pageId = (p: { scope: SettingScope; area: string }): string => `${p.scope}/${p.area}`;

export interface Root {
  scope: SettingScope;
  label: string;
  pages: Page[];
}

/** The pages and their names and places, from the settings and the plug-ins. */
function pageNames(defs: readonly SettingDef[], extras: readonly Extra[]): Map<string, { label: string; rank: number }> {
  const names = new Map<string, { label: string; rank: number }>();
  for (const d of defs) if (!names.has(d.area)) names.set(d.area, { label: d.area_label, rank: d.area_rank });
  for (const x of extras) if (!names.has(x.area) && x.page) names.set(x.area, x.page);
  return names;
}

/** The tree: every root, with the pages that have something in its scope, in one order for all roots. `only`: the
 * settings and plug-ins to keep (a search), `null`: all. Without a search a root stays even when it has no page; with one, only roots with hits stay. */
export function treeOf(defs: readonly SettingDef[], extras: readonly Extra[], only: ReadonlySet<string> | null = null): Root[] {
  const names = pageNames(defs, extras);
  return ROOTS.map((r) => {
    const areas = new Set<string>();
    for (const d of defs) if (offers(d, r.scope) && (!only || only.has(d.key))) areas.add(d.area);
    for (const x of extras) if (x.scope === r.scope && (!only || only.has(x.id))) areas.add(x.area);
    const pages = [...areas].filter((a) => names.has(a)).sort((a, b) => names.get(a)!.rank - names.get(b)!.rank);
    return { scope: r.scope, label: r.label, pages: pages.map((area) => ({ scope: r.scope, area, label: names.get(area)!.label })) };
  }).filter((r) => !only || r.pages.length > 0);
}

/** The first page of the tree, or of one root. */
export function firstPage(tree: readonly Root[], scope?: SettingScope): Page | null {
  for (const r of tree) if ((!scope || r.scope === scope) && r.pages.length) return r.pages[0];
  return null;
}

export const hasPage = (tree: readonly Root[], p: { scope: SettingScope; area: string }): boolean => tree.some((r) => r.scope === p.scope && r.pages.some((x) => x.area === p.area));

/** The settings of a page, in the order of the registry. */
export const pageDefs = (defs: readonly SettingDef[], p: { scope: SettingScope; area: string }): SettingDef[] => defs.filter((d) => d.area === p.area && offers(d, p.scope));

export type Item<X extends Extra = Extra> = { kind: "def"; def: SettingDef } | { kind: "extra"; extra: X };

export interface Group<X extends Extra = Extra> {
  key: string;
  /** the name of the group, or of the page when the group has none */
  title: string;
  items: Item<X>[];
}

const rank = <X extends Extra>(i: Item<X>): number => (i.kind === "def" && i.def.level === "experte" ? 1 : 0);

/** Keep both grid controls next to the shared preview. Always reveal search results and direct links. */
export function splitGroup<X extends Extra>(items: Item<X>[], reveal: boolean, foldWhole = false) {
  if (reveal) return { main: items, advanced: [] };
  const grid = (item: Item<X>) => item.kind === "def" && item.def.preview === "grid";
  const advanced = items.filter((item) => rank(item) && !grid(item));
  if (!foldWhole && advanced.length === items.length) return { main: items, advanced: [] };
  const main = [...items.filter(grid), ...items.filter((item) => !grid(item) && !rank(item))];
  return { main, advanced };
}

/** The page in groups: plug-ins marked `first`, the settings, the other plug-ins, each group in the order it first
 * appears; inside a group the basic rows come before the expert rows. `only`: the hits of a search. */
export function pageLayout<X extends Extra>(defs: readonly SettingDef[], extras: readonly X[], p: { scope: SettingScope; area: string; label: string }, only: ReadonlySet<string> | null = null): Group<X>[] {
  const rows = pageDefs(defs, p).filter((d) => !only || only.has(d.key));
  const plugs = extras.filter((x) => x.area === p.area && x.scope === p.scope && (!only || only.has(x.id)));
  const ofDef = (d: SettingDef) => ({ section: d.section, item: { kind: "def", def: d } as Item<X> });
  const ofExtra = (x: X) => ({ section: x.section, item: { kind: "extra", extra: x } as Item<X> });
  const out: Group<X>[] = [];
  for (const { section, item } of [...plugs.filter((x) => x.first).map(ofExtra), ...rows.map(ofDef), ...plugs.filter((x) => !x.first).map(ofExtra)]) {
    const g = out.find((x) => x.key === section);
    if (g) g.items.push(item);
    else out.push({ key: section, title: section || p.label, items: [item] });
  }
  for (const g of out) g.items.sort((x, y) => rank(x) - rank(y));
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
    const area = labels.get(x.area) ?? x.page?.label ?? x.area;
    consider({ id: x.id, label: x.label, where: area, scopes: [x.scope], level: "basis", area: x.area, extra: true }, x.label, x.synonyms, x.id, area, "");
  }
  return found.sort((a, b) => b.score - a.score || a.at - b.at).map((f) => f.hit);
}

/** Where the window goes to: the scope, the page and the setting to highlight. */
export interface Target {
  key?: string;
  scope?: SettingScope;
  area?: string;
}

/** Where a deep link goes to: its setting or plug-in decides page and scope; a scope that does not offer it is replaced. */
export function resolveTarget(defs: readonly SettingDef[], extras: readonly Extra[], t: Target, current: SettingScope): { scope: SettingScope; area: string | null; key: string | null } {
  const x = t.key ? extras.find((e) => e.id === t.key) : undefined;
  if (x) return { scope: x.scope, area: x.area, key: x.id };
  const d = t.key ? defs.find((e) => e.key === t.key) : undefined;
  if (!d) return { scope: t.scope ?? current, area: t.area ?? null, key: null };
  const scope = t.scope && d.scopes.includes(t.scope) ? t.scope : d.scopes.includes(current) ? current : (d.scopes[0] ?? current);
  return { scope, area: d.area, key: d.key };
}

/** The parts of a text a search hits, for marking them: the words of the query, umlauts and case as the search takes them. */
export function marks(text: string, query: string): { text: string; hit: boolean }[] {
  const words = normalize(query).split(/\s+/).filter(Boolean);
  if (!words.length || !text) return [{ text, hit: false }];
  // the normalized text, each character with the stretch of the original it stands for
  let norm = "";
  const from: number[] = [];
  const to: number[] = [];
  let merged = false;
  for (let i = 0; i < text.length; i++) {
    const n = normalize(text[i]);
    if (n === "e" && !merged && /[aou]/.test(norm.slice(-1)) && to[to.length - 1] === i) {
      to[to.length - 1] = i + 1;
      merged = true;
      continue;
    }
    merged = false;
    for (const c of n) {
      norm += c;
      from.push(i);
      to.push(i + 1);
    }
  }
  const on = new Array<boolean>(text.length).fill(false);
  for (const w of words) {
    for (let at = norm.indexOf(w); at >= 0; at = norm.indexOf(w, at + 1)) for (let k = from[at]; k < to[at + w.length - 1]; k++) on[k] = true;
  }
  const out: { text: string; hit: boolean }[] = [];
  for (let i = 0; i < text.length; i++) {
    const last = out[out.length - 1];
    if (last && last.hit === on[i]) last.text += text[i];
    else out.push({ text: text[i], hit: on[i] });
  }
  return out;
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

/** A value as one short text: for the tooltip of a reset. */
export function valueText(d: Pick<SettingDef, "kind" | "unit">, v: unknown): string {
  const k = d.kind;
  if (k.type === "switch") return v === true ? "ein" : "aus";
  if (k.type === "choice") return k.options.find((o) => o.value === String(v))?.label ?? String(v ?? "");
  if (k.type === "number") return typeof v !== "number" ? "" : k.automatic && v === k.automatic.value ? k.automatic.label : `${decimal(v)}${d.unit ? ` ${d.unit}` : ""}`;
  if (k.type === "list" || k.type === "record") return valueSummary(v);
  return typeof v === "string" && v ? v : "leer";
}
