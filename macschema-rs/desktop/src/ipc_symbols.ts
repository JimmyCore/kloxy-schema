// Befehle des Symbol-Explorers (linke Spalte, Reiter „Symbole“). Typen entsprechen den Serialize-Strukturen in
// `crates/mscore/src/base/symtree.rs`; die Tauri-Seite steht in `src-tauri/src/cmds_symbols.rs`.

import { invoke } from "@tauri-apps/api/core";
import { noteSymbolsRev, symbolsChanged } from "./shell/symbolCache";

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
}

/** Eine Variante einer Familie. */
export interface SymVariant {
  id: string;
  label: string;
}

/** Fachgruppe (`msproject::symgroups::FACH`): die Sicht beim Zeichnen, unabhängig von der Bibliothek. */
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

/** Treffer der Symbolsuche (`mscore::symbols::SymHit`), Rangfolge des Kerns. */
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

/** Rolle mit ihrem Symbol nach dem Firmenstandard (`mscore::symtree::RoleRow`). */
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

/** Jede Antwort trägt den Stand der Bibliotheken: ein neuer verwirft die Zwischenspeicher (Baum, Vorschaubilder). */
function seen(l: SymLists): SymLists {
  noteSymbolsRev(l.rev);
  return l;
}

export const symbolsIpc = {
  /** Baum aller Symbolbibliotheken */
  tree: () => invoke<SymTree>("symbols_tree"),
  /** Favoriten und zuletzt verwendet */
  lists: () => invoke<SymLists>("symbols_lists").then(seen),
  /** Favorit setzen oder entfernen */
  fav: (id: string, on: boolean) => invoke<SymLists>("symbols_fav", { id, on }).then(seen),
  /** Rollen (Klemme, Leiter, Verweis …) mit dem Symbol des Firmenstandards; `choices`: auch die Auswahl je Rolle */
  roles: (choices = false) => invoke<RoleRow[]>("symbols_roles", { choices }),
  /** Suche (dieselbe wie Wähler und KI): `principle` die Blattart, `null` egal; `max` 0: alle */
  find: (query: string, principle: boolean | null, max = 0) => invoke<SymFound[]>("symbols_find", { query, principle, max }),
  /** Fachgruppe und Suchwörter eines Symbols */
  placeGet: (id: string) => invoke<SymPlace>("symbols_place_get", { id }),
  /** Fachgruppe (leer: aus dem Symbol) und Suchwörter setzen */
  placeSet: (id: string, p: { fach: string; words: string[]; familie: string; variante: string }) => invoke<void>("symbols_place_set", { id, ...p }).then(symbolsChanged),
};
