// Layout of the part bar per workspace: order, hidden standard parts and favourites.

import { store } from "../state";
import { favoriteIds, isFav, setFav, symInfo } from "./favorites";
import { PART_SETS, type Part } from "./partSets";
import { emit } from "./partsRev";

/** Entry of the bar: `p:<part>` (standard) or `f:<symbol id>` (favourite). */
export type BarKey = string;

interface BarPrefs {
  order: Record<string, BarKey[]>;
  hidden: Record<string, string[]>;
  /** Show the standard parts (default: yes) */
  std: Record<string, boolean>;
}

const BAR_KEY = "kloxy.partbar.v1";
let bar: BarPrefs = readBar();

function readBar(): BarPrefs {
  try {
    const v = JSON.parse(localStorage.getItem(BAR_KEY) ?? "null");
    if (v && typeof v === "object") return { order: v.order ?? {}, hidden: v.hidden ?? {}, std: v.std ?? {} };
  } catch {
    /* default */
  }
  return { order: {}, hidden: {}, std: {} };
}

function writeBar(next: BarPrefs) {
  bar = next;
  try {
    localStorage.setItem(BAR_KEY, JSON.stringify(next));
  } catch {
    /* holds until restart */
  }
  emit();
}

export function showsStd(ws: string): boolean {
  return bar.std[ws] !== false;
}

/** Favourites of the sheet kind: principle symbols in principle, all others in electrical and PLC. Only after the tree is loaded. */
function favsFor(ws: string): string[] {
  const out: string[] = [];
  for (const f of favoriteIds()) {
    const s = symInfo(f);
    if (!s) continue;
    if ((ws === "prinzip") === s.principle && !out.includes(s.id)) out.push(s.id);
  }
  return out;
}

/** The entries of the bar in order: saved order first, new ones at the end (standard before favourites). */
export function barKeys(ws: string): BarKey[] {
  const hidden = new Set(bar.hidden[ws] ?? []);
  const std = showsStd(ws) ? (PART_SETS[ws] ?? []).filter((p) => !hidden.has(p.id)).map((p) => `p:${p.id}`) : [];
  const fav = favsFor(ws).map((id) => `f:${id}`);
  const all = new Set([...std, ...fav]);
  const ordered = (bar.order[ws] ?? []).filter((k) => all.has(k));
  const rest = [...std, ...fav].filter((k) => !ordered.includes(k));
  return [...ordered, ...rest];
}

export function partById(ws: string, id: string): Part | undefined {
  return (PART_SETS[ws] ?? []).find((p) => p.id === id);
}

/** Move an entry to a new place (index in today's order, counted before the move). */
export function moveKey(ws: string, key: BarKey, to: number) {
  const keys = barKeys(ws);
  const from = keys.indexOf(key);
  if (from < 0) return;
  keys.splice(from, 1);
  keys.splice(Math.max(0, Math.min(keys.length, to > from ? to - 1 : to)), 0, key);
  writeBar({ ...bar, order: { ...bar.order, [ws]: keys } });
}

/** Take out of the bar: hide a standard part, remove a favourite. */
export function removeKey(ws: string, key: BarKey) {
  if (key.startsWith("f:")) {
    void setFav(key.slice(2), false);
    return;
  }
  const id = key.slice(2);
  writeBar({ ...bar, hidden: { ...bar.hidden, [ws]: [...new Set([...(bar.hidden[ws] ?? []), id])] } });
}

export function toggleStd(ws: string) {
  writeBar({ ...bar, std: { ...bar.std, [ws]: !showsStd(ws) } });
}

/** Reset order and hidden standard parts; favourites stay. */
export function resetBar(ws: string) {
  const drop = <T,>(r: Record<string, T>) => Object.fromEntries(Object.entries(r).filter(([k]) => k !== ws));
  writeBar({ order: drop(bar.order), hidden: drop(bar.hidden), std: drop(bar.std) });
}

/** Put a symbol into the bar (as favourite), on request at a given place. */
export async function addToBar(ws: string, id: string, at?: number) {
  const s = symInfo(id);
  const sid = s?.id ?? id;
  if (!isFav(sid)) await setFav(sid, true);
  if (s && (ws === "prinzip") !== s.principle) {
    store.set({ message: `${s.name} steht in der Leiste von ${s.principle ? "Prinzip" : "Elektro"}` });
    return;
  }
  if (at !== undefined) moveKey(ws, `f:${sid}`, at);
}

/** Insertion place in the bar under the pointer position (the middle of the buttons is the border). */
export function dropIndexAt(x: number): number {
  const tiles = [...document.querySelectorAll<HTMLElement>("[data-partbar] [data-barkey]")];
  const i = tiles.findIndex((t) => {
    const r = t.getBoundingClientRect();
    return x < r.left + r.width / 2;
  });
  return i < 0 ? tiles.length : i;
}

/** Is the pointer position over the part bar? */
export function overBar(x: number, y: number): boolean {
  return !!document.elementFromPoint(x, y)?.closest("[data-partbar]");
}
