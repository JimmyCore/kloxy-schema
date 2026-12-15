// Changes of the settings window wait here until "Übernehmen" or "OK": a value per scope and key, `null` takes the value
// of the company or the project layer away. Pure functions; the window holds the map and writes it in tree order.

import type { SettingDef, SettingScope } from "./ipc";
import { editable, offers, resetValue, ROOTS, sameValue, shown, type Shown, type Who } from "./windowLogic";

/** Staged values by `scope|key`. */
export type Staged = ReadonlyMap<string, unknown>;

export const stagedKey = (scope: SettingScope, key: string): string => `${scope}|${key}`;

export const isStaged = (staged: Staged, scope: SettingScope, key: string): boolean => staged.has(stagedKey(scope, key));

/** What the layer of the scope holds now, as written: the user always a value, company and project maybe nothing. */
function stored(d: SettingDef, scope: SettingScope): unknown {
  if (scope === "user") return d.value;
  return (scope === "company" ? d.company : d.project) ?? null;
}

/** The definition as it is once the staged value of the scope is written. */
export function withStaged(d: SettingDef, scope: SettingScope, staged: Staged): SettingDef {
  const k = stagedKey(scope, d.key);
  if (!staged.has(k)) return d;
  const v = staged.get(k);
  if (scope === "user") return { ...d, value: v, origin: "user" };
  if (scope === "company") return { ...d, company: v };
  const inherited = (d.followed === undefined ? d.company : d.followed) ?? d.default;
  return d.locked ? d : { ...d, project: v, value: v ?? inherited, origin: v === null ? (d.company === null ? "default" : "company") : "project" };
}

/** The row as the window shows it: the staged value over what is written. */
export const shownStaged = (d: SettingDef, scope: SettingScope, staged: Staged): Shown => shown(withStaged(d, scope, staged), scope);

/** Stages a value; a value equal to what the layer holds takes the staged change away again. */
export function stage(staged: Staged, d: SettingDef, scope: SettingScope, value: unknown): Map<string, unknown> {
  const next = new Map(staged);
  const k = stagedKey(scope, d.key);
  if (sameValue(value, stored(d, scope))) next.delete(k);
  else next.set(k, value);
  return next;
}

/** Stages the reset of the row: the level above applies again. */
export const stageReset = (staged: Staged, d: SettingDef, scope: SettingScope): Map<string, unknown> => stage(staged, d, scope, resetValue(d, scope));

/** The rows of a page that a reset of the page changes: what deviates and may be changed. */
export const resettable = (defs: readonly SettingDef[], scope: SettingScope, staged: Staged, who: Who): SettingDef[] =>
  defs.filter((d) => offers(d, scope) && editable(d, scope, who).ok && shownStaged(d, scope, staged).deviates);

/** Stages the reset of every row given. */
export const stageResetAll = (staged: Staged, defs: readonly SettingDef[], scope: SettingScope): Map<string, unknown> => defs.reduce<Map<string, unknown>>((m, d) => stageReset(m, d, scope), new Map(staged));

/** One staged change to write. */
export interface Pending {
  scope: SettingScope;
  def: SettingDef;
  value: unknown;
}

/** The staged changes in the order of the tree: roots, then pages, then the order of the registry. */
export function pendingInOrder(defs: readonly SettingDef[], staged: Staged): Pending[] {
  const out: (Pending & { at: number })[] = [];
  defs.forEach((def, at) => {
    for (const r of ROOTS) {
      const k = stagedKey(r.scope, def.key);
      if (staged.has(k)) out.push({ scope: r.scope, def, value: staged.get(k), at });
    }
  });
  const root = (s: SettingScope) => ROOTS.findIndex((r) => r.scope === s);
  return out.sort((a, b) => root(a.scope) - root(b.scope) || a.def.area_rank - b.def.area_rank || a.at - b.at).map(({ scope, def, value }) => ({ scope, def, value }));
}

/** Takes a written change out of the map. */
export function done(staged: Staged, p: Pick<Pending, "scope" | "def">): Map<string, unknown> {
  const next = new Map(staged);
  next.delete(stagedKey(p.scope, p.def.key));
  return next;
}

/** Whether a page has a staged change, for its mark in the tree. */
export const pageStaged = (staged: Staged, defs: readonly SettingDef[], p: { scope: SettingScope; area: string }): boolean => defs.some((d) => d.area === p.area && isStaged(staged, p.scope, d.key));
