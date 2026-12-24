// Symbol explorer IPC matching the tree and search projections in kxcore.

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

export interface SymbolMeaning {
  device_class: string;
  title: string;
  role: import("./symbolKinds").SymRole;
  view: "electrical" | "principle" | "cabinet";
}

export interface TreeSym {
  meaning: SymbolMeaning;
  duplicate_id: boolean;
  id: string;
  name: string;
  kind: string;
  /** Code letter, if present. */
  letter: string;
  /** Display type. */
  art: string;
  device: boolean;
  pins: number;
  principle: boolean;
  /** Discipline group in the tree. */
  fach: string;
  /** Id of the first variant, otherwise empty. */
  family: string;
  /** Family name. */
  family_title: string;
  /** Variant label. */
  variant: string;
  /** Company version hiding this symbol outside the source tree. */
  shadowed: string;
}

/** One variant in a family. */
export interface SymVariant {
  id: string;
  label: string;
}

/** Discipline group independent of origin. */
export interface FachInfo {
  key: string;
  title: string;
  principle: boolean;
  /** Tooltip. */
  hint: string;
  /** Show on request, e.g. cabinet views. */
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
  origin?: { source: string; licence: string; version: string } | null;
  name: string;
  label: string;
  path: string;
  company: boolean;
  sectors: TreeSector[];
  count: number;
}

export interface SymTree {
  libs: TreeLib[];
  /** Discipline groups in display order. */
  fach: FachInfo[];
  total: number;
}

export interface SymLists {
  favs: string[];
  recent: string[];
  /** Library revision invalidating the tree and thumbnails. */
  rev: number;
}

/** Symbol search hit in core rank order. */
export interface SymFound {
  meaning: SymbolMeaning;
  id: string;
  name: string;
  principle: boolean;
  device: boolean;
  fach: string;
  /** Company library. */
  own: boolean;
  /** Library label. */
  library: string;
  /** Matched term when different from the name. */
  via: string;
  /** Different workspace or cabinet view. */
  aside: boolean;
  /** Family name, empty for standalone symbols. */
  family: string;
  /** Variants including this one, empty for standalone symbols. */
  variants: SymVariant[];
}

/** Per-symbol metadata in the company sidecar file. */
export interface SymPlace {
  /** Effective group. */
  fach: string;
  /** Inferred group. */
  auto: string;
  /** Explicit override. */
  set: boolean;
  words: string[];
  /** Override, empty for automatic grouping or a dash to opt out. */
  familie: string;
  /** Explicit variant label. */
  variante: string;
  /** Effective family and variant. */
  family: string;
  variant: string;
  variants: SymVariant[];
}

export interface RoleSym {
  id: string;
  name: string;
}

/** Symbol selected by the company standard for a role. */
export interface RoleRow {
  key: string;
  label: string;
  principle: boolean;
  /** Current choice, if available. */
  current: RoleSym | null;
  /** Default without the company standard. */
  default: RoleSym | null;
  /** Candidates on request. */
  choices: RoleSym[];
}

/** Library preference in display order. */
export interface LibPref {
  key: string;
  name: string;
  off: boolean;
  /** Discipline, inferred from the group name in auto mode. */
  field?: LibField;
}

/** Library discipline. */
export type LibField = "auto" | "elektro" | "prinzip";

/** One library in settings. */
export interface LibRow {
  key: string;
  /** Effective label. */
  name: string;
  /** Default label. */
  default_name: string;
  path: string;
  own: boolean;
  /** Removable user folder. */
  added: boolean;
  off: boolean;
  field: LibField;
  /** Number of principle symbols. */
  principle: number;
  count: number;
  /** Hidden by a company version. */
  shadowed: number;
  writable: boolean;
}

export interface LibList {
  libs: LibRow[];
  show_duplicates: boolean;
}

/** Article search hit. */
export interface ArtHit {
  order: string;
  reason: string;
  typ: string;
  name: string;
  maker: string;
  group: string;
  article_no: string;
  /** Article master or EWF article data. */
  source: string;
  price: number | null;
  /** Symbol for placement, if available. */
  symbol: string;
  /** Why placement is unavailable. */
  missing: string;
}

/** Every response reports the revision that invalidates caches. */
function seen(l: SymLists): SymLists {
  noteSymbolsRev(l.rev);
  return l;
}

export const symbolsIpc = {
  /** All symbol libraries. */
  tree: () => invoke("symbols_tree"),
  /** Favorites and recents. */
  lists: () => invoke("symbols_lists").then(seen),
  /** Set or clear favorite. */
  fav: (id: string, on: boolean) => invoke("symbols_fav", { id, on }).then(seen),
  /** Company roles and optional candidate lists. */
  roles: (choices = false) => invoke("symbols_roles", { choices }),
  /** Shared search, null for any workspace and zero for unlimited hits. */
  find: (query: string, principle: boolean | null, max = 0) => invoke("symbols_find", { query, principle, max }),
  /** Discipline and keywords. */
  placeGet: (id: string) => invoke("symbols_place_get", { id }),
  /** Set the discipline override and keywords. */
  placeSet: (id: string, p: { fach: string; words: string[]; familie: string; variante: string }) => invoke("symbols_place_set", { id, ...p }).then(symbolsChanged),
  /** Article hits with the symbol used for placement. */
  articles: (query: string, max = 0) => invoke("symbols_articles", { query, max }),
  /** Libraries in preference order. */
  libraries: () => invoke("symbols_libraries"),
  /** Order, labels, visibility and duplicate policy. */
  librariesSet: (prefs: LibPref[], showDuplicates: boolean) => invoke("symbols_libraries_set", { prefs, showDuplicates }).then(changed),
  /** Add library folder. */
  libraryAdd: (path: string) => invoke("symbols_library_add", { path }).then(changed),
  /** Remove user library folder. */
  libraryRemove: (path: string) => invoke("symbols_library_remove", { path }).then(changed),
};

/** Invalidate tree, drawing commands and thumbnails. */
function changed(l: LibList): LibList {
  symbolsChanged();
  return l;
}
