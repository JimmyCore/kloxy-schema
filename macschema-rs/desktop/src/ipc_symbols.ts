// Befehle des Symbol-Explorers (linke Spalte, Reiter „Symbole“). Typen entsprechen den Serialize-Strukturen in
// `crates/mscore/src/base/symtree.rs`; die Tauri-Seite steht in `src-tauri/src/cmds_symbols.rs`.

import { invoke } from "@tauri-apps/api/core";
import { noteSymbolsRev } from "./shell/symbolCache";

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
  total: number;
}

export interface SymLists {
  favs: string[];
  recent: string[];
  /** Stand der Bibliotheken: ändert er sich, sind Baum und Vorschaubilder veraltet (`noteSymbolsRev`) */
  rev: number;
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
};
