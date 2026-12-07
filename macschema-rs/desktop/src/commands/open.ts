// Schema öffnen: Ordnerwahl (ein .ewf ist ein Ordner), Kern öffnet, Oberfläche lädt neu.

import { open } from "@tauri-apps/plugin-dialog";
import { core, type Workspace } from "../ipc";
import { loadProject } from "../project/sync";
import { afterOpen } from "./check";
import { applyFlags, store, view } from "../state";

/** Zustand aus einem geöffneten Schema übernehmen (beim Start und nach „Öffnen“). */
export function showWorkspace(w: Workspace) {
  const name = w.path ? w.path.split(/[\\/]/).pop()!.replace(/\.ewf$/i, "") : "";
  applyFlags(w.flags);
  store.set({ pages: w.pages, docName: name, docPath: w.path ?? "", page: 0, selection: 0, message: w.error ?? (name ? `${name} geöffnet: ${w.pages.length} Blätter` : "Kein Schema geöffnet") });
  for (const c of view.all) {
    c.clearCache();
    c.setPages(w.pages);
    c.setSelection([], -1);
    if (c.only === null) {
      c.fitWidth();
      c.scrollTo(0);
    } else c.fitPage();
  }
  void loadProject();
  // Simulation und Marken zurücksetzen; ein freigegebenes Schema fragt, ob eine Revision beginnt
  void afterOpen();
}

/** Blattliste nach einer Blattänderung (neu, verschoben, entfernt, Rückgängig) übernehmen und zu `goto` springen. */
export function applyPages(w: Workspace, goto: number, message?: string) {
  applyFlags(w.flags);
  store.set({ pages: w.pages, selection: 0, ...(message ? { message } : {}) });
  for (const c of view.all) {
    c.clearCache();
    c.setPages(w.pages);
    c.setSelection([], -1);
  }
  if (goto) view.sheet?.scrollToPage(goto);
  void loadProject();
}

/** Was nach der Entscheidung im Dialog „Ungespeichertes“ geschieht (`discard`: Änderungen verwerfen). */
let afterUnsaved: ((discard: boolean) => Promise<void>) | null = null;
export const unsavedAction = () => afterUnsaved;
export const clearUnsaved = () => {
  afterUnsaved = null;
};

/** Führt `proceed` aus; gibt es Ungespeichertes, fragt der Dialog erst: speichern, verwerfen oder abbrechen. */
export function guardUnsaved(proceed: (discard: boolean) => Promise<void>) {
  if (!store.get().dirty) return void proceed(false).catch((e) => store.set({ message: String(e) }));
  afterUnsaved = proceed;
  store.set({ dialog: "unsaved" });
}

export async function openDocument() {
  try {
    const picked = await open({ directory: true, multiple: false, title: "Schema öffnen (Ordner .ewf)" });
    if (!picked || Array.isArray(picked)) return;
    guardUnsaved(async (discard) => {
      try {
        showWorkspace(await core.openProject(picked, discard));
      } catch (e) {
        store.set({ message: String(e) });
      }
    });
  } catch (e) {
    store.set({ message: String(e) });
  }
}
