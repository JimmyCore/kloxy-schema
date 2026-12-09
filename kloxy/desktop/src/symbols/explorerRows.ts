// Rows of the symbol explorer: sections from the library tree, families, search hits, and the visible row list.

import { type SymExportScope } from "../catalog/ipc";
import { type ArtHit, type FachInfo, type SymFound, type SymLists, type SymTree, type TreeLib, type TreeSym } from "./ipc";

/** Knoten „Bibliotheken“ (die Ablage) */
export const LIBS = "libs";
/** Bibliotheken, die der Symbol-Editor ändern darf (`symbol_edit::overview`) */
export const EDITABLE = ["firma elektro", "firma hlk"];


export interface SymEntry {
  sym: TreeSym;
  /** Ordner der Bibliothek */
  lib: string;
  /** der Symbol-Editor darf es ändern */
  editable: boolean;
  /** Bibliothek › Gruppe › Untergruppe */
  where: string;
  /** aus einer eigenen Bibliothek (gibt es keine, gelten alle als eigene) */
  own: boolean;
  /** steht für eine Familie: alle Varianten in ihrer Reihenfolge (sich selbst eingeschlossen) */
  fam?: SymEntry[];
}

export interface Section {
  key: string;
  label: string;
  depth: number;
  lib?: boolean;
  /** Tooltip (was in der Fachgruppe liegt) */
  hint?: string;
  children: Section[];
  syms: SymEntry[];
}

export type Row =
  | { t: "node"; key: string; parent: string; depth: number; label: string; count: number; open: boolean; lib: boolean; hint?: string; def?: boolean }
  | { t: "sym"; key: string; parent: string; depth: number; e: SymEntry; fam?: { key: string; open: boolean; n: number }; variant?: boolean }
  | { t: "article"; key: string; parent: string; depth: number; a: ArtHit }
  | { t: "info"; key: string; parent: string; depth: number; text: string };

/** Baum in Abschnitte: die Fachgruppen (eigene Symbole direkt, fremde je Bibliothek als Unterknoten), darunter die
 * Bibliotheken als Ablage. In der Ablage zeigt eine Gruppe mit nur einer Untergruppe ihre Symbole direkt. */
export function sections(tree: SymTree): { roots: Section[]; byId: Map<string, SymEntry> } {
  const byId = new Map<string, SymEntry>();
  const anyOwn = tree.libs.some((l) => l.company);
  const all: SymEntry[] = [];
  const libSection = (lib: TreeLib, d: number): Section => {
    const lk = `L:${lib.path}`;
    const editable = EDITABLE.includes(lib.name.toLowerCase());
    const own = lib.company || !anyOwn;
    const secs: Section[] = lib.sectors.map((sec) => {
      const sk = `${lk}/${sec.code}`;
      const entries = (gname: string, syms: TreeSym[]) =>
        syms.map((sym) => {
          const where = gname ? `${lib.label} › ${sec.name} › ${gname}` : `${lib.label} › ${sec.name}`;
          const e: SymEntry = { sym, lib: lib.path, editable, where, own };
          if (!byId.has(sym.id.toUpperCase())) byId.set(sym.id.toUpperCase(), e);
          all.push(e);
          return e;
        });
      if (sec.groups.length === 1) return { key: sk, label: sec.name, depth: d + 1, children: [], syms: entries(sec.groups[0].name === sec.groups[0].code ? "" : sec.groups[0].name, sec.groups[0].syms) };
      return { key: sk, label: sec.name, depth: d + 1, children: sec.groups.map((g) => ({ key: `${sk}/${g.code}`, label: g.name, depth: d + 2, children: [], syms: entries(g.name, g.syms) })), syms: [] };
    });
    return { key: lk, label: lib.label, depth: d, lib: true, children: secs, syms: [] };
  };
  const store = tree.libs.map((l) => libSection(l, 1));
  const label = new Map(tree.libs.map((l) => [l.path, l.label]));
  // Familien (Schütz -10/-11): in den Fachgruppen eine Zeile, die Varianten darunter; die Ablage zeigt alle einzeln
  const roots: Section[] = tree.fach
    .map((f: FachInfo): Section => {
      // ohne fremde Symbole mit eigener Fassung (Einstellungen › Bibliotheken): die stehen nur in der Ablage
      const mine = families(all.filter((e) => e.sym.fach === f.key && !e.sym.shadowed));
      const others = new Map<string, SymEntry[]>();
      for (const e of mine.filter((e) => !e.own)) others.set(e.lib, [...(others.get(e.lib) ?? []), e]);
      const fk = `F:${f.key}`;
      return {
        key: fk,
        label: f.title,
        hint: f.hint,
        depth: 0,
        lib: true,
        syms: mine.filter((e) => e.own),
        children: [...others].map(([lib, es]) => ({ key: `${fk}|${lib}`, label: label.get(lib) ?? lib, depth: 1, children: [], syms: es })),
      };
    })
    .filter((s) => s.syms.length || s.children.length);
  roots.push({ key: LIBS, label: "Bibliotheken", hint: "Die Ablage: Bibliothek › Gruppe, zum Ausgeben und Einlesen", depth: 0, lib: true, children: store, syms: [] });
  return { roots, byId };
}

/** Familien zusammenfassen: je Familie (gleiche Bibliothek und erste Kennung) ein Eintrag an der Stelle ihrer ersten
 * Variante, mit allen Varianten in `fam` (nach Kennung, wie der Kern sie ordnet). */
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
    // eine Familie, deren übrige Varianten in einer anderen Fachgruppe stehen, ist hier nur ein Symbol
    if (h.fam!.length < 2) delete h.fam;
    else Object.assign(h, { sym: h.fam![0].sym });
  }
  return out;
}

/** Zeilen eines Symbols: eine Familie mit Pfeil (aufgeklappt die Varianten darunter), sonst eine Zeile. */
export function symRows(rows: Row[], key: string, parent: string, depth: number, e: SymEntry, open: (k: string) => boolean) {
  if (!e.fam) {
    rows.push({ t: "sym", key, parent, depth, e });
    return;
  }
  const fk = `V:${e.lib}|${e.fam[0].sym.id}`;
  const isOpen = open(fk);
  rows.push({ t: "sym", key, parent, depth, e, fam: { key: fk, open: isOpen, n: e.fam.length } });
  if (isOpen) for (const v of e.fam) rows.push({ t: "sym", key: `${key}|${v.sym.id}`, parent: key, depth: depth + 1, e: v, variant: true });
}

/** Bibliothek, Sektor und Gruppe eines Knotens (`L:<Ordner>/<Sektor>/<Gruppe>`); null für „Weitere Bibliotheken“. */
export function scopeOfKey(key: string): SymExportScope | null {
  if (!key.startsWith("L:")) return null;
  const k = key.slice(2);
  const at = k.toLowerCase().lastIndexOf(".ewl");
  const library = at >= 0 ? k.slice(0, at + 4) : k;
  const [sector, group] = (at >= 0 ? k.slice(at + 4) : "").split("/").filter(Boolean);
  return { library, sector: sector ?? null, group: group ?? null };
}

/** Passt das Symbol zum Arbeitsbereich? Prinzip zeigt Prinzip-Symbole, Elektro und SPS die übrigen. */
export function fitsWorkspace(e: SymEntry, ws: string): boolean {
  return ws === "prinzip" ? e.sym.principle : !e.sym.principle;
}

/** Zeilen der Suche: eigene Treffer nach Fachgruppe (in der Reihenfolge ihres besten Treffers), dann fremde je Bibliothek,
 * dann andere Blattart und Schrankansichten. Fremde sind zugeklappt, solange es eigene Treffer gibt. `toggled`: Knoten,
 * die der Nutzer gegen die Vorgabe auf- oder zugeklappt hat. `want`: nur Symbole dieser Blattart (Trichter), sonst `null`. */
export function searchRows(found: SymFound[], byId: Map<string, SymEntry>, fach: Map<string, FachInfo>, toggled: Set<string>, want: boolean | null, arts: ArtHit[]): Row[] {
  // ein Treffer mit Varianten steht für seine Familie; aufklappen zeigt die Varianten (zugeklappt vorgegeben)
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
  const byFach = new Map<string, SymFound[]>();
  for (const h of own) byFach.set(h.fach, [...(byFach.get(h.fach) ?? []), h]);
  for (const [f, hs] of byFach) node(`Q:${f}`, fach.get(f)?.title ?? f, hs, true, fach.get(f)?.hint);
  // Artikel (Artikelstamm, Artikeldaten): ein Klick setzt ihr Symbol mit Typ und Anschlussnamen
  if (arts.length) {
    const key = "Q:art";
    const open = !toggled.has(key);
    rows.push({ t: "node", key, parent: "", depth: 0, label: "Artikel", count: arts.length, open, lib: true, def: true, hint: "Artikelstamm und Artikeldaten: Klick setzt das Symbol mit Typ und Anschlussnamen" });
    if (open) for (const a of arts) rows.push({ t: "article", key: `${key}|${a.source}|${a.typ}`, parent: key, depth: 1, a });
  }
  const byLib = new Map<string, SymFound[]>();
  for (const h of keep.filter((h) => !h.own && !h.aside)) byLib.set(h.library, [...(byLib.get(h.library) ?? []), h]);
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
    // Zahl der (passenden) Symbole im Abschnitt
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
