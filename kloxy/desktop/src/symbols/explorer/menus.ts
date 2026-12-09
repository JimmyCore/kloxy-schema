// Right click menus of the explorer: on a symbol, and on a library, group or subgroup.

import type { MouseEvent } from "react";
import { sym as symEdit, type RoleUse } from "../../catalog/ipc";
import { showSymbol } from "../../plant/DeviceTree";
import { openLocalMenu } from "../../shell/ContextMenu";
import { store } from "../../state";
import type { SymTree } from "../ipc";
import { EDITABLE, scopeOfKey, type SymEntry } from "../explorerRows";
import { editSymbolInEditor } from "../SymbolEditPanel";
import { exportSymbols, openSymbolImport, pickImportSource } from "../SymbolIoPanels";
import type { NodeRowData, SymRowData } from "./types";

export interface MenuCtx {
  hideHover: () => void;
  setSel: (key: string) => void;
  /** arms the symbol (menu entry "Setzen") */
  pick: (e: SymEntry) => void;
  toggleFav: (id: string) => void;
  favSet: Set<string>;
}

/** Right click on a symbol: place, favorite, find in project, edit, copy into the company library, use for a role
 * (only an own version of a role's symbol). */
export function menuOnSym(ev: MouseEvent, r: SymRowData, ctx: MenuCtx) {
  ev.preventDefault();
  ctx.hideHover();
  ctx.setSel(r.key);
  const e = r.e;
  const at = { x: ev.clientX, y: ev.clientY };
  const title = `${e.sym.name || e.sym.id} (${e.sym.id})`;
  const fav = ctx.favSet.has(e.sym.id.toUpperCase());
  const report = (p: Promise<{ message: string } | string>) => void p.then((m) => store.set({ message: typeof m === "string" ? m : m.message })).catch((err) => store.set({ message: String(err) }));
  const copy = () =>
    void symEdit
      .copy(e.sym.id)
      .then((s) => {
        store.set({ message: s.message });
        editSymbolInEditor(s.id, s.library);
      })
      .catch((err) => store.set({ message: String(err) }));
  // "Im Projekt suchen": the devices with this symbol, a click jumps there
  const find = () =>
    void symEdit
      .devices(e.sym.id)
      .then((ds) => {
        if (!ds.length) return store.set({ message: `${e.sym.id} ist im Projekt nicht gesetzt.` });
        const MAX = 30;
        openLocalMenu(
          `${title}: ${ds.length} im Projekt`,
          [
            ...ds.slice(0, MAX).map((d) => ({ label: `${d.tag || "ohne Kennzeichen"}, Blatt ${d.page}`, run: () => void showSymbol(d.page, d.sym) })),
            ...(ds.length > MAX ? [{ label: `${ds.length - MAX} weitere`, enabled: false }] : []),
          ],
          at,
        );
      })
      .catch((err) => store.set({ message: String(err) }));
  void symEdit
    .roleOffers(e.sym.id)
    .catch((): RoleUse[] => [])
    .then((offers) =>
      openLocalMenu(
        title,
        [
          { label: "Setzen", run: () => ctx.pick(e) },
          { label: fav ? "Aus den Favoriten" : "Zu den Favoriten", run: () => ctx.toggleFav(e.sym.id) },
          { label: "Im Projekt suchen …", run: find },
          { sep: true, label: "" },
          { label: "Bearbeiten …", enabled: e.editable, run: () => editSymbolInEditor(e.sym.id, e.lib) },
          { label: "Kopie in Firmenbibliothek …", run: copy },
          ...offers.map((o) => ({ label: `Für «${o.label}» verwenden`, run: () => report(symEdit.useForRoles(e.sym.id, [o.key])) })),
          { sep: true, label: "" },
          { label: "Als Paket ausgeben …", run: () => void exportSymbols({ library: e.lib, symbol: e.sym.id }, e.sym.id, false) },
        ],
        at,
      ),
    );
}

/** Right click on a library, group or subgroup: export (package or .ewl folder), import. */
export function menuOnNode(ev: MouseEvent, r: NodeRowData, tree: SymTree | null, ctx: Pick<MenuCtx, "hideHover" | "setSel">) {
  ev.preventDefault();
  ctx.hideHover();
  ctx.setSel(r.key);
  const scope = scopeOfKey(r.key);
  const lib = scope ? tree?.libs.find((l) => l.path === scope.library) : undefined;
  const own = !!lib && EDITABLE.includes(lib.name.toLowerCase());
  const fromFile = (folder: boolean) =>
    void pickImportSource(folder)
      .then((s) => s && openSymbolImport(s, own && lib ? lib.path : ""))
      .catch((err) => store.set({ message: String(err) }));
  openLocalMenu(
    r.label,
    [
      { label: "Als Paket ausgeben …", enabled: !!scope, run: () => scope && void exportSymbols(scope, r.label, false) },
      { label: "Als Bibliotheksordner ausgeben …", enabled: !!scope, run: () => scope && void exportSymbols(scope, r.label, true) },
      { sep: true, label: "" },
      { label: "Symbole einlesen …", run: () => fromFile(false) },
      { label: "Bibliotheksordner einlesen …", run: () => fromFile(true) },
      { label: "Symbole aus dem Projekt holen …", run: () => openSymbolImport("projekt", own && lib ? lib.path : "") },
    ],
    { x: ev.clientX, y: ev.clientY },
  );
}
