// Decisions of the symbol explorer without React or DOM: search highlighting, status line, expand/collapse state,
// keyboard navigation and list geometry.

import type { Row } from "./explorerRows";
import type { ArtHit, SymFound } from "./ipc";

/** A piece of a name; `hit` pieces are drawn highlighted. */
export interface Segment {
  text: string;
  hit: boolean;
}

/** Splits `text` into runs that match one of the (lower case) search words and runs that do not. */
export function markSegments(text: string, ws: string[]): Segment[] {
  if (!ws.length) return [{ text, hit: false }];
  const low = text.toLowerCase();
  const mark = new Array<boolean>(text.length).fill(false);
  for (const w of ws) {
    for (let i = low.indexOf(w); i >= 0; i = low.indexOf(w, i + 1)) for (let k = i; k < i + w.length; k++) mark[k] = true;
  }
  const out: Segment[] = [];
  let i = 0;
  while (i < text.length) {
    let j = i;
    while (j < text.length && mark[j] === mark[i]) j++;
    out.push({ text: text.slice(i, j), hit: mark[i] });
    i = j;
  }
  return out;
}

/** An article in words for the row and its tooltip: maker, name, number, group, origin, symbol. */
export function articleTip(a: ArtHit): string {
  const lines = [`${a.maker} ${a.typ}`.trim(), a.name, a.article_no && `Artikelnummer ${a.article_no}`, a.group && `Artikelgruppe ${a.group}`, a.source === "katalog" ? "Artikelstamm" : "Artikeldaten (EWF)"];
  if (a.order) lines.push(`Bestellnummer ${a.order}`);
  if (a.reason) lines.push(a.reason);
  lines.push(a.symbol ? `Setzen: Symbol ${a.symbol} mit Typ und Anschlussnamen` : a.missing);
  return lines.filter(Boolean).join("\n");
}

/** How many hits count: those of the wanted sheet kind (`want` null: all) that exist in the tree. -1 when not searching. */
export function countHits(found: SymFound[] | null, known: { has(id: string): boolean }, want: boolean | null): number {
  if (!found) return -1;
  return found.filter((h) => (want === null || h.principle === want) && known.has(h.id.toUpperCase())).length;
}

export interface InfoCtx {
  /** the tree has been read */
  loaded: boolean;
  total: number;
  searching: boolean;
  /** the core has answered the current search */
  answered: boolean;
  hits: number;
  arts: number;
}

/** The line above the list: symbol count, or the progress and result of the search. */
export function infoText(c: InfoCtx): string {
  if (!c.loaded) return "";
  if (!c.searching) return `${c.total} Symbole`;
  if (!c.answered) return "Suche …";
  const artInfo = c.arts ? `, ${c.arts} Artikel` : "";
  if (c.hits === 0) return c.arts ? `Kein Symbol${artInfo}` : "Kein Symbol passt";
  return `${c.hits} Treffer${artInfo}`;
}

/** Default state of a node row while searching (rows without a default are open). */
export function nodeDefault(r: Row | undefined): boolean {
  return r?.t === "node" ? (r.def ?? true) : true;
}

/** Search: `toggled` holds the nodes the user flipped against their default; setting a node to its default clears the flip. */
export function toggleTo(toggled: Set<string>, key: string, to: boolean, def: boolean): Set<string> {
  const n = new Set(toggled);
  if (to === def) n.delete(key);
  else n.add(key);
  return n;
}

/** Flips one key in the set. */
export function flip(s: Set<string>, key: string): Set<string> {
  const n = new Set(s);
  if (n.has(key)) n.delete(key);
  else n.add(key);
  return n;
}

/** Sets one key open or closed. */
export function openTo(open: Set<string>, key: string, to: boolean): Set<string> {
  const n = new Set(open);
  if (to) n.add(key);
  else n.delete(key);
  return n;
}

/** Collapse all while searching: every node that is open by default counts as flipped. */
export function collapseSearch(rows: Row[]): Set<string> {
  return new Set(rows.filter((r) => r.t === "node" && (r.def ?? true)).map((r) => r.key));
}

/** Collapse all: favorites and recent stay open. */
export function collapseOpen(open: Set<string>): Set<string> {
  return new Set([...open].filter((k) => k === "fav" || k === "recent"));
}

/** Key of the first symbol or article row (the one Enter takes after a search), empty when there is none. */
export function firstPick(rows: Row[]): string {
  return rows.find((r) => r.t === "sym" || r.t === "article")?.key ?? "";
}

/** Index limited to the list (0 for an empty list). */
export function clampIndex(i: number, n: number): number {
  return Math.max(0, Math.min(n - 1, i));
}

/** New scroll position that brings row `i` into view, or `null` when it is visible already. */
export function scrollFor(i: number, row: number, scrollTop: number, viewport: number): number | null {
  if (i < 0) return null;
  if (i * row < scrollTop) return i * row;
  if ((i + 1) * row > scrollTop + viewport) return (i + 1) * row - viewport;
  return null;
}

/** Rows to render for a virtual list: the visible ones plus a margin of 4 on both sides. */
export function visibleRange(scroll: number, viewport: number, row: number, count: number): [number, number] {
  return [Math.max(0, Math.floor(scroll / row) - 4), Math.min(count, Math.ceil((scroll + viewport) / row) + 4)];
}

/** How many rows PageUp/PageDown jump: one page less one row, at least one. */
export function pageRows(viewport: number, row: number): number {
  return Math.max(1, Math.floor(viewport / row) - 1);
}

/** Top edge of the large preview next to a row: level with the row, kept inside the window. */
export function previewTop(rowTop: number, windowHeight: number, previewHeight: number): number {
  return Math.max(8, Math.min(rowTop - 8, windowHeight - previewHeight - 120));
}

/** What a key press does in the explorer. */
export type KeyAct =
  | { t: "select"; i: number }
  | { t: "family"; key: string }
  | { t: "node"; key: string; open: boolean }
  | { t: "pick" }
  | { t: "article" }
  | { t: "clear" }
  | { t: "release" }
  | { t: "focus" }
  | { t: "none" };

export interface KeyCtx {
  rows: Row[];
  /** index of the selected row, -1 for none */
  selIdx: number;
  /** the key goes to the search field */
  inInput: boolean;
  /** the search field is not empty */
  hasQuery: boolean;
  /** rows per PageUp/PageDown */
  page: number;
  /** no Ctrl, Alt or Meta held */
  plain: boolean;
}

/** Maps a key to its action; `null`: the explorer does not handle it. Every action except `focus` swallows the key. */
export function keyAction(key: string, c: KeyCtx): KeyAct | null {
  const { rows, selIdx, inInput, hasQuery, page } = c;
  const r = rows[selIdx];
  const lr = !inInput || !hasQuery;
  const sel = (i: number): KeyAct => ({ t: "select", i });
  if (key === "ArrowDown") return sel(selIdx < 0 ? 0 : selIdx + 1);
  if (key === "ArrowUp") return sel(selIdx < 0 ? 0 : selIdx - 1);
  if (key === "PageDown") return sel(Math.max(0, selIdx) + page);
  if (key === "PageUp") return sel(Math.max(0, selIdx) - page);
  if ((key === "Home" || key === "End") && !inInput) return sel(key === "Home" ? 0 : rows.length - 1);
  if (key === "ArrowRight" && lr && r) {
    if (r.t === "sym" && r.fam) return r.fam.open ? sel(selIdx + 1) : { t: "family", key: r.fam.key };
    if (r.t !== "node") return null;
    return r.open ? sel(selIdx + 1) : { t: "node", key: r.key, open: true };
  }
  if (key === "ArrowLeft" && lr && r) {
    if (r.t === "sym" && r.fam?.open) return { t: "family", key: r.fam.key };
    if (r.t === "node" && r.open) return { t: "node", key: r.key, open: false };
    if (r.parent) return sel(rows.findIndex((x) => x.key === r.parent));
    return { t: "none" };
  }
  if (key === "Enter" && r) {
    if (r.t === "sym") return { t: "pick" };
    if (r.t === "article") return { t: "article" };
    if (r.t === "node") return { t: "node", key: r.key, open: !r.open };
    return { t: "none" };
  }
  if (key === "Escape") return hasQuery ? { t: "clear" } : { t: "release" };
  if (!inInput && key.length === 1 && c.plain) return { t: "focus" };
  return null;
}
