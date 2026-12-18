// Befehle des Symbol-Explorers (linke Spalte, Reiter „Symbole“). Typen entsprechen den Serialize-Strukturen in
// `crates/kxcore/src/base/symtree.rs`; die Tauri-Seite steht in `src-tauri/src/cmds_symbols.rs`.

import { desktopClient } from "../desktopClient";
import { noteSymbolsRev, symbolsChanged } from "./symbolCache";

const invoke = desktopClient<{
  "kxsdk :: api :: symbols :: libs :: LibPref": LibPref;
  "SymTree": SymTree;
  "SymLists": SymLists;
  "RoleRow": RoleRow;
  "SymHit": SymFound;
  "SymPlace": SymPlace;
  "kxdocs :: articles :: ArtHit": ArtHit;
  "kxcore :: symlibs :: LibList": LibList;
}>();

export interface TreeSym {
  id: string;
  name: string;
  kind: string;
  /** Kennbuchstabe aus der Art (`M`), leer, wenn keiner */
  letter: string;
  /** Art in Worten (Gerät, Kontakt …) */
  art: string;
  device: boolean;
  pins: number;
  principle: boolean;
  /** Fachgruppe (`antriebe`, `schutz` …), siehe `SymTree.fach` */
  fach: string;
  /** Familie (Schütz -10/-11): Kennung ihrer ersten Variante, leer, wenn das Symbol allein steht */
  family: string;
  /** Name der Familie («Schütz») */
  family_title: string;
  /** Name der Variante («-11») */
  variant: string;
  /** eine eigene Bibliothek hat das Symbol in eigener Fassung (deren Kennung): nur in der Ablage, nicht in den Fachgruppen */
  shadowed: string;
}

/** Eine Variante einer Familie. */
export interface SymVariant {
  id: string;
  label: string;
}

/** Fachgruppe (`kxsdk::symgroups::FACH`): die Sicht beim Zeichnen, unabhängig von der Bibliothek. */
export interface FachInfo {
  key: string;
  title: string;
  principle: boolean;
  /** was darin liegt (Tooltip) */
  hint: string;
  /** nur auf Wunsch (Schrankansichten) */
  aside: boolean;
}

export interface TreeGroup {
  code: string;
  name: string;
  syms: TreeSym[];
}

export interface TreeSector {
  code: string;
  name: string;
  groups: TreeGroup[];
  count: number;
}

export interface TreeLib {
  name: string;
  label: string;
  path: string;
  company: boolean;
  sectors: TreeSector[];
  count: number;
}

export interface SymTree {
  libs: TreeLib[];
  /** alle Fachgruppen in der Reihenfolge des Explorers */
  fach: FachInfo[];
  total: number;
}

export interface SymLists {
  favs: string[];
  recent: string[];
  /** Stand der Bibliotheken: ändert er sich, sind Baum und Vorschaubilder veraltet (`noteSymbolsRev`) */
  rev: number;
}

/** Treffer der Symbolsuche (`kxcore::symbols::SymHit`), Rangfolge des Kerns. */
export interface SymFound {
  id: string;
  name: string;
  principle: boolean;
  device: boolean;
  fach: string;
  /** aus einer eigenen Bibliothek (Firmenordner) */
  own: boolean;
  /** Bibliothek in Worten (Grundsymbole …) */
  library: string;
  /** Suchwort, über das der Treffer kam, wenn nicht über den Namen */
  via: string;
  /** anderer Arbeitsbereich oder Schrankansicht */
  aside: boolean;
  /** Name der Familie, leer, wenn das Symbol allein steht */
  family: string;
  /** alle Varianten der Familie (dieses Symbol eingeschlossen); leer, wenn allein */
  variants: SymVariant[];
}

/** Einordnung eines Symbols (Begleitdatei `Symbole/einordnung.json`). */
export interface SymPlace {
  /** Fachgruppe, die gilt */
  fach: string;
  /** Fachgruppe aus dem Symbol (ohne Eintrag) */
  auto: string;
  /** Fachgruppe in der Begleitdatei gesetzt */
  set: boolean;
  words: string[];
  /** Familie in der Begleitdatei: leer aus dem Namen, `-` keine, sonst ihr Name */
  familie: string;
  /** Name der Variante in der Begleitdatei (leer: aus dem Namen) */
  variante: string;
  /** Familie und Variante, die gelten (leer: steht allein) */
  family: string;
  variant: string;
  variants: SymVariant[];
}

export interface RoleSym {
  id: string;
  name: string;
}

/** Rolle mit ihrem Symbol nach dem Firmenstandard (`kxcore::symtree::RoleRow`). */
export interface RoleRow {
  key: string;
  label: string;
  principle: boolean;
  /** gilt heute; null: kein Symbol in den Bibliotheken */
  current: RoleSym | null;
  /** ohne Wahl des Firmenstandards */
  default: RoleSym | null;
  /** Auswahl (nur mit `choices`) */
  choices: RoleSym[];
}

/** Einstellung einer Bibliothek (`kxsdk::symlibs::LibPref`), in den Einstellungen in ihrer Reihenfolge. */
export interface LibPref {
  key: string;
  name: string;
  off: boolean;
  /** Fachgebiet; `auto`: am Namen der Gruppe erkannt */
  field?: LibField;
}

/** Fachgebiet einer Bibliothek (`kxsdk::symgroups::Field`). */
export type LibField = "auto" | "elektro" | "prinzip";

/** Eine Bibliothek in Einstellungen › Bibliotheken (`kxcore::symlibs::LibRow`). */
export interface LibRow {
  key: string;
  /** Name, der gilt */
  name: string;
  /** Name ohne eigene Wahl */
  default_name: string;
  path: string;
  own: boolean;
  /** hinzugefügter Ordner: lässt sich entfernen */
  added: boolean;
  off: boolean;
  field: LibField;
  /** davon Prinzip-Symbole (nach dem Fachgebiet) */
  principle: number;
  count: number;
  /** ausgeblendet, weil eine eigene Bibliothek sie in eigener Fassung hat */
  shadowed: number;
  writable: boolean;
}

export interface LibList {
  libs: LibRow[];
  show_duplicates: boolean;
}

/** Ein Artikel als Treffer der Symbolsuche (`kxcore::articles::ArtHit`). */
export interface ArtHit {
  typ: string;
  name: string;
  maker: string;
  group: string;
  article_no: string;
  /** `katalog` (Artikelstamm) oder `artikeldaten` (EWF) */
  source: string;
  price: number | null;
  /** Symbol, das «Setzen» an den Zeiger hängt; leer: keines */
  symbol: string;
  /** warum kein Symbol */
  missing: string;
}

/** Jede Antwort trägt den Stand der Bibliotheken: ein neuer verwirft die Zwischenspeicher (Baum, Vorschaubilder). */
function seen(l: SymLists): SymLists {
  noteSymbolsRev(l.rev);
  return l;
}

export const symbolsIpc = {
  /** Baum aller Symbolbibliotheken */
  tree: () => invoke("symbols_tree"),
  /** Favoriten und zuletzt verwendet */
  lists: () => invoke("symbols_lists").then(seen),
  /** Favorit setzen oder entfernen */
  fav: (id: string, on: boolean) => invoke("symbols_fav", { id, on }).then(seen),
  /** Rollen (Klemme, Leiter, Verweis …) mit dem Symbol des Firmenstandards; `choices`: auch die Auswahl je Rolle */
  roles: (choices = false) => invoke("symbols_roles", { choices }),
  /** Suche (dieselbe wie Wähler und KI): `principle` die Blattart, `null` egal; `max` 0: alle */
  find: (query: string, principle: boolean | null, max = 0) => invoke("symbols_find", { query, principle, max }),
  /** Fachgruppe und Suchwörter eines Symbols */
  placeGet: (id: string) => invoke("symbols_place_get", { id }),
  /** Fachgruppe (leer: aus dem Symbol) und Suchwörter setzen */
  placeSet: (id: string, p: { fach: string; words: string[]; familie: string; variante: string }) => invoke("symbols_place_set", { id, ...p }).then(symbolsChanged),
  /** Artikel zum Suchtext (Katalog und Artikeldaten) mit dem Symbol, das «Setzen» nimmt; `max` 0: alle */
  articles: (query: string, max = 0) => invoke("symbols_articles", { query, max }),
  /** Bibliotheken in ihrer Reihenfolge (Einstellungen › Bibliotheken) */
  libraries: () => invoke("symbols_libraries"),
  /** Reihenfolge, Namen und ein/aus setzen; `showDuplicates`: fremde Symbole mit eigener Fassung trotzdem anbieten */
  librariesSet: (prefs: LibPref[], showDuplicates: boolean) => invoke("symbols_libraries_set", { prefs, showDuplicates }).then(changed),
  /** Bibliotheksordner hinzufügen */
  libraryAdd: (path: string) => invoke("symbols_library_add", { path }).then(changed),
  /** hinzugefügten Bibliotheksordner entfernen */
  libraryRemove: (path: string) => invoke("symbols_library_remove", { path }).then(changed),
};

/** Nach einer Änderung an den Bibliotheken: Baum, Zeichenlisten und Vorschaubilder verwerfen. */
function changed(l: LibList): LibList {
  symbolsChanged();
  return l;
}
