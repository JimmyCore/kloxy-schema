// Befehle für Bearbeiten und Navigation: Suche, Ziel von F2, Sprungbitte des Kerns, Web-Adressen.
// Typen entsprechen den Serialize-Strukturen in `crates/kxcore/src/{search,xlink}.rs`; die Tauri-Seite steht in
// `src-tauri/src/cmds_edit.rs`. Geändert wird über die Kernbefehle `edit.*`, `xlink.*` und `nav.*` (`execKernel`).

import { desktopClient } from "./desktopClient";

const invoke = desktopClient<{
  "SearchQuery": SearchQuery;
  "SearchResult": SearchResult;
  "RenameTarget": RenameTarget;
  "Goto": Goto;
}>();

/** Ein Ziel unter mehreren: die Oberfläche lässt wählen (`xlink.goto` mit `sym=…`). */
export interface LinkChoice {
  label: string;
  sym: number;
}

/** Bitte des Kerns an die Ansicht: Auswahl zeigen, zum Ziel scrollen, Adresse öffnen oder ein Ziel wählen lassen. */
export interface Goto {
  page: number;
  selection: number[];
  /** Blattpunkt, auf den die Ansicht springt */
  focus: [number, number] | null;
  /** Rahmen, der kurz aufleuchtet (x0, y0, x1, y1) */
  flash: [number, number, number, number] | null;
  /** Ansicht auf das Blatt setzen, auch ohne Punkt */
  scroll: boolean;
  message: string;
  url: string | null;
  choices: LinkChoice[];
}

export interface SearchQuery {
  text: string;
  /** Gross und Klein unterscheiden */
  case: boolean;
  /** nur ganzer Text */
  whole: boolean;
}

export interface SearchHit {
  page: number;
  obj: number;
  kind: string;
  text: string;
  /** Zeichenposition des ersten Treffers im Text */
  start: number;
  len: number;
  at: [number, number] | null;
  replaceable: boolean;
}

export interface SearchResult {
  hits: SearchHit[];
  truncated: boolean;
}

export interface RenameTarget {
  kind: "text" | "tag";
  idx: number;
  text: string;
}

export const edit = {
  search: (query: SearchQuery) => invoke("search_find", { query }),
  renameTarget: () => invoke("rename_target"),
  goto: () => invoke("edit_goto"),
  clipInfo: () => invoke("clip_info"),
  openUrl: (url: string) => invoke("open_url", { url }),
};

/** Argument der Suchbefehle: zeilenweise `schlüssel=wert` (der Suchtext darf `;` enthalten). */
export function searchArg(q: SearchQuery, extra: { replace?: string; page?: number; obj?: number; nr?: number } = {}): string {
  const lines = [`suche=${q.text.replace(/[\r\n]+/g, " ")}`];
  if (extra.replace !== undefined) lines.push(`ersatz=${extra.replace.replace(/[\r\n]+/g, " ")}`);
  if (q.case) lines.push("gross=ja");
  if (q.whole) lines.push("ganz=ja");
  if (extra.page !== undefined) lines.push(`seite=${extra.page}`);
  if (extra.obj !== undefined) lines.push(`objekt=${extra.obj}`);
  if (extra.nr !== undefined) lines.push(`nr=${extra.nr}`);
  return lines.join("\n");
}
