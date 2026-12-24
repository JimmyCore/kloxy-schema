// Rows of the symbol explorer: sections from the library tree, families, search hits, and the visible row list.

import type { SymExportScope } from "./ipcLibrary";
import type { ArtHit, FachInfo, SymFound, SymLists, SymTree, TreeLib, TreeSym } from "./ipc";

/** The "Bibliotheken" node (the store) */
export const LIBS = "libs";
/** Libraries the symbol editor may change (`symbol_edit::overview`) */
export const EDITABLE = ["firma elektro", "firma hlk"];

export type ExplorerView = "classes" | "trades" | "sources";

export interface SymEntry {
  sym: TreeSym;
  /** folder of the library */
  lib: string;
  source: string;
  company: boolean;
  /** the symbol editor may change it */
  editable: boolean;
  /** library > group > subgroup */
  where: string;
  /** from an own library (without any, all count as own) */
  own: boolean;
  /** stands for a family: all variants in their order (itself included) */
  fam?: SymEntry[];
}

const views = { electrical: "Elektro", principle: "Prinzip", cabinet: "Schrank" };
const roles = { main: "Hauptsymbol", part: "Teilsymbol", linked: "Verknüpfte Ansicht", linked_part: "Verknüpftes Teil", other: "" };

/** Placement role and drawing view are independent of the library that supplied the symbol. */
export function representation(sym: TreeSym): string {
  const { view, role } = sym.meaning;
  return [views[view], roles[role]].filter(Boolean).join(" · ");
}

/** The source tree already names the library, so use the limited space for the exact symbol id. */
export function symbolCaption(key: string, e: SymEntry): string {
  const origin = key.startsWith("L:") || key.startsWith("Q:L:") ? e.sym.id : e.source;
  return `${origin} · ${views[e.sym.meaning.view]}`;
}

export interface Section {
  key: string;
  label: string;
  depth: number;
  lib?: boolean;
  /** tooltip (what the subject group holds) */
  hint?: string;
  children: Section[];
  syms: SymEntry[];
}

export type Row =
  | { t: "node"; key: string; parent: string; depth: number; label: string; count: number; open: boolean; lib: boolean; hint?: string; def?: boolean }
  | { t: "sym"; key: string; parent: string; depth: number; e: SymEntry; fam?: { key: string; open: boolean; n: number }; variant?: boolean }
  | { t: "article"; key: string; parent: string; depth: number; a: ArtHit }
  | { t: "info"; key: string; parent: string; depth: number; text: string };

/** Preserve library order and the best hit within each group, even when display labels coincide. */
function groupBy<T>(items: T[], key: (item: T) => string): Map<string, T[]> {
  const groups = new Map<string, T[]>();
  for (const item of items) {
    const k = key(item);
    const bucket = groups.get(k);
    if (bucket) bucket.push(item);
    else groups.set(k, [item]);
  }
  return groups;
}

function deviceSections(entries: SymEntry[], fach: FachInfo[]): Section[] {
  const groups = groupBy(entries, (e) => e.sym.meaning.device_class);
  const titles = new Map(fach.map((f) => [f.key, f.title]));
  const roots = [...groups].map(([key, es]): Section => {
    // Generic classes can contain the entire graphics or principle library.
    const trades = key === "other" || key === "equipment" ? groupBy(es, (e) => e.sym.fach) : null;
    const children = trades && trades.size > 1
      ? [...trades].map(([trade, items]) => ({ key: `D:${key}|${trade}`, label: titles.get(trade) ?? trade, depth: 1, children: [], syms: families(items) }))
      : [];
    return {
      key: `D:${key}`,
      label: es[0].sym.meaning.title,
      depth: 0,
      lib: true,
      hint: "Darstellungen aus allen aktiven Bibliotheken. Vor dem Setzen Ausführung und Anschlüsse prüfen.",
      children,
      syms: children.length ? [] : families(es),
    };
  });
  return roots.sort((a, b) => a.label.localeCompare(b.label, "de-CH"));
}

/** Build one projection of the configured library tree and the index for id-based actions. */
export function sections(tree: SymTree, view: ExplorerView = "trades"): { roots: Section[]; byId: Map<string, SymEntry> } {
  const byId = new Map<string, SymEntry>();
  const anyOwn = tree.libs.some((l) => l.company);
  const all: SymEntry[] = [];
  const labels = groupBy(tree.libs, (l) => l.label);
  const libSection = (lib: TreeLib, d: number): Section => {
    const lk = `L:${lib.path}`;
    const editable = EDITABLE.includes(lib.name.toLowerCase());
    const own = lib.company || !anyOwn;
    const source = labels.get(lib.label)!.length > 1 ? `${lib.label} (${lib.name})` : lib.label;
    const secs: Section[] = lib.sectors.map((sec) => {
      const sk = `${lk}/${sec.code}`;
      const entries = (gname: string, syms: TreeSym[]) =>
        syms.map((sym) => {
          const where = gname ? `${source} › ${sec.name} › ${gname}` : `${source} › ${sec.name}`;
          const e: SymEntry = { sym, lib: lib.path, source, company: lib.company, editable, where, own };
          if (!sym.duplicate_id) {
            byId.set(sym.id.toUpperCase(), e);
            if (!sym.shadowed) all.push(e);
          }
          return e;
        });
      if (sec.groups.length === 1) return { key: sk, label: sec.name, depth: d + 1, children: [], syms: entries(sec.groups[0].name === sec.groups[0].code ? "" : sec.groups[0].name, sec.groups[0].syms) };
      return { key: sk, label: sec.name, depth: d + 1, children: sec.groups.map((g) => ({ key: `${sk}/${g.code}`, label: g.name, depth: d + 2, children: [], syms: entries(g.name, g.syms) })), syms: [] };
    });
    const hint = lib.origin ? [lib.path, lib.origin.source, lib.origin.version, lib.origin.licence].join(" · ") : lib.path + " · Herkunft, Version oder Lizenz nicht belegt";
    return { key: lk, label: source, hint, depth: d, lib: true, children: secs, syms: [] };
  };
  const store = tree.libs.map((l) => libSection(l, view === "sources" ? 0 : 1));
  if (view === "sources") return { roots: store, byId };
  if (view === "classes") return { roots: deviceSections(all, tree.fach), byId };
  const byFach = groupBy(all, (e) => e.sym.fach);
  // families (contactor -10/-11): one row in the subject groups, the variants below; the store shows all singly
  const roots: Section[] = tree.fach
    .map((f: FachInfo): Section => {
      // without foreign symbols that have an own version (settings > libraries): those appear only in the store
      const mine = families(byFach.get(f.key) ?? []);
      const others = groupBy(mine.filter((e) => !e.own), (e) => e.lib);
      const fk = `F:${f.key}`;
      return {
        key: fk,
        label: f.title,
        hint: f.hint,
        depth: 0,
        lib: true,
        syms: mine.filter((e) => e.own),
        children: [...others].map(([lib, es]) => ({ key: `${fk}|${lib}`, label: es[0].source, depth: 1, children: [], syms: es })),
      };
    })
    .filter((s) => s.syms.length || s.children.length);
  roots.push({ key: LIBS, label: "Bibliotheken", hint: "Die Ablage: Bibliothek › Gruppe, zum Ausgeben und Einlesen", depth: 0, lib: true, children: store, syms: [] });
  return { roots, byId };
}

/** Merges families: one entry per family (same library and first id) at the place of its first variant, with all
 * variants in `fam` (by id, as the core orders them). */
export function families(es: SymEntry[]): SymEntry[] {
  const out: SymEntry[] = [];
  const at = new Map<string, SymEntry>();
  for (const e of es) {
    if (!e.sym.family) {
      out.push(e);
      continue;
    }
    const k = `${e.lib}|${e.sym.family}`;
    const head = at.get(k);
    if (head) head.fam!.push(e);
    else {
      const h: SymEntry = { ...e, fam: [e] };
      at.set(k, h);
      out.push(h);
    }
  }
  for (const h of at.values()) {
    h.fam!.sort((a, b) => a.sym.id.localeCompare(b.sym.id));
    // a family whose other variants sit in another subject group is just one symbol here
    if (h.fam!.length < 2) delete h.fam;
    else Object.assign(h, { sym: h.fam![0].sym });
  }
  return out;
}

/** Rows of a symbol: a family with an arrow (variants below when open), otherwise one row. */
export function symRows(rows: Row[], key: string, parent: string, depth: number, e: SymEntry, open: (k: string) => boolean) {
  if (e.sym.duplicate_id) {
    rows.push({ t: "info", key, parent, depth, text: `${e.sym.id} · Kennung belegt · ${e.sym.name}` });
    return;
  }
  if (!e.fam) {
    rows.push({ t: "sym", key, parent, depth, e });
    return;
  }
  const fk = `V:${e.lib}|${e.fam[0].sym.id}`;
  const isOpen = open(fk);
  rows.push({ t: "sym", key, parent, depth, e, fam: { key: fk, open: isOpen, n: e.fam.length } });
  if (isOpen) for (const v of e.fam) rows.push({ t: "sym", key: `${key}|${v.sym.id}`, parent: key, depth: depth + 1, e: v, variant: true });
}

/** Library, sector and group of a node (`L:<folder>/<sector>/<group>`); null for "Weitere Bibliotheken". */
export function scopeOfKey(key: string): SymExportScope | null {
  if (!key.startsWith("L:")) return null;
  const k = key.slice(2);
  const at = k.toLowerCase().lastIndexOf(".ewl");
  const library = at >= 0 ? k.slice(0, at + 4) : k;
  const [sector, group] = (at >= 0 ? k.slice(at + 4) : "").split("/").filter(Boolean);
  return { library, sector: sector ?? null, group: group ?? null };
}

/** Does the symbol fit the workspace? Principle shows principle symbols, electrical and PLC the rest. */
export function fitsWorkspace(e: SymEntry, ws: string): boolean {
  return ws === "prinzip" ? e.sym.principle : !e.sym.principle;
}

/** Rows of the search: own hits by subject group (in the order of their best hit), then foreign ones per library, then
 * other sheet kinds and cabinet views. Foreign ones are collapsed while own hits exist. `toggled`: nodes the user opened
 * or closed against their default. `want`: only symbols of this sheet kind (funnel), otherwise `null`. */
export function searchRows(found: SymFound[], byId: Map<string, SymEntry>, fach: Map<string, FachInfo>, toggled: Set<string>, want: boolean | null, arts: ArtHit[], view: ExplorerView = "trades"): Row[] {
  // a hit with variants stands for its family; opening shows the variants (closed by default)
  const entry = (h: SymFound): SymEntry => {
    const e = byId.get(h.id.toUpperCase())!;
    const fam = h.variants.map((v) => byId.get(v.id.toUpperCase())).filter((x): x is SymEntry => !!x);
    return fam.length > 1 ? { ...e, fam } : e;
  };
  const rows: Row[] = [];
  const keep = found.filter((h) => (want === null || h.principle === want) && byId.has(h.id.toUpperCase()));
  const own = keep.filter((h) => h.own && !h.aside);
  const node = (key: string, label: string, hs: SymFound[], def: boolean, hint?: string) => {
    if (!hs.length) return;
    const open = def !== toggled.has(key);
    rows.push({ t: "node", key, parent: "", depth: 0, label, count: hs.length, open, lib: true, hint, def });
    if (!open) return;
    for (const h of hs) symRows(rows, `${key}|${h.id}`, key, 1, entry(h), (k) => toggled.has(k));
  };
  const fromTree = (h: SymFound) => byId.get(h.id.toUpperCase())!;
  if (view === "classes") {
    for (const [k, hs] of groupBy(keep, (h) => fromTree(h).sym.meaning.device_class)) {
      node(`Q:D:${k}`, fromTree(hs[0]).sym.meaning.title, hs, !hs[0].aside || !rows.length);
    }
  } else if (view === "sources") {
    for (const [lib, hs] of groupBy(keep, (h) => fromTree(h).lib)) {
      node(`Q:L:${lib}`, fromTree(hs[0]).source, hs, !hs[0].aside || !rows.length, lib);
    }
  } else {
    for (const [f, hs] of groupBy(own, (h) => h.fach)) node(`Q:${f}`, fach.get(f)?.title ?? f, hs, true, fach.get(f)?.hint);
  }
  // articles (article master, article data): a click places their symbol with type and pin names
  if (arts.length) {
    const key = "Q:art";
    const open = !toggled.has(key);
    rows.push({ t: "node", key, parent: "", depth: 0, label: "Artikel", count: arts.length, open, lib: true, def: true, hint: "Artikelstamm und Artikeldaten: Klick setzt das Symbol mit Typ und Anschlussnamen" });
    if (open) for (const a of arts) rows.push({ t: "article", key: `${key}|${a.source}|${a.typ}`, parent: key, depth: 1, a });
  }
  if (view !== "trades") return rows;
  const byLib = groupBy(keep.filter((h) => !h.own && !h.aside), (h) => h.library);
  for (const [lib, hs] of byLib) node(`Q:lib:${lib}`, `Weitere aus ${lib}`, hs, own.length === 0);
  const aside = keep.filter((h) => h.aside);
  const other = aside.filter((h) => fach.get(h.fach)?.aside !== true);
  node("Q:aside", other.length === aside.length ? "Andere Blattart" : other.length ? "Andere Blattart und Schrankansichten" : "Schrankansichten", aside, rows.length === 0);
  return rows;
}

export function words(q: string): string[] {
  return q.toLowerCase().split(/\s+/).filter(Boolean);
}

export function buildRows(roots: Section[], byId: Map<string, SymEntry>, lists: SymLists, open: Set<string>, fit: ((e: SymEntry) => boolean) | null = null): Row[] {
  const rows: Row[] = [];
  const special = (key: string, label: string, ids: string[]) => {
    const es = ids.map((id) => byId.get(id.toUpperCase())).filter((e): e is SymEntry => !!e);
    if (es.length === 0) return;
    const isOpen = open.has(key);
    rows.push({ t: "node", key, parent: "", depth: 0, label, count: es.length, open: isOpen, lib: true });
    if (!isOpen) return;
    for (const e of es) symRows(rows, `${key}|${e.sym.id}`, key, 1, e, (k) => open.has(k));
  };
  special("fav", "Favoriten", lists.favs);
  special("recent", "Zuletzt verwendet", lists.recent);
  const walk = (s: Section, parent: string): void => {
    const own = fit ? s.syms.filter(fit) : s.syms;
    // number of (fitting) symbols in the section
    const countOf = (x: Section): number => (fit ? x.syms.filter(fit).length : x.syms.length) + x.children.reduce((n, c) => n + countOf(c), 0);
    const count = countOf(s);
    if (fit && count === 0) return;
    const isOpen = open.has(s.key);
    rows.push({ t: "node", key: s.key, parent, depth: s.depth, label: s.label, count, open: isOpen, lib: !!s.lib, hint: s.hint });
    if (!isOpen) return;
    for (const e of own) symRows(rows, `${s.key}|${e.sym.id}`, s.key, s.depth + 1, e, (k) => open.has(k));
    for (const c of s.children) walk(c, s.key);
  };
  for (const r of roots) walk(r, "");
  return rows;
}
