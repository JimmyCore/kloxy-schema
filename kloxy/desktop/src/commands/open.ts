// Opening a schematic: pick a folder (an .ewf or .kxs is a folder), the core opens it, the UI reloads.

import { confirm, open } from "@tauri-apps/plugin-dialog";
import { core, type Workspace } from "../ipc";
import { syncAi } from "../ai/sync";
import { loadProject } from "../project/sync";
import { afterOpen } from "./check";
import { docName } from "./docName";
import { applyFlags, store, view } from "../state";
import { selectionPatch } from "../selection";

/** Takes over the state of an opened schematic (at start and after opening). */
export function showWorkspace(w: Workspace) {
  const name = docName(w.path);
  const switched = store.get().ready && (w.path ?? "") !== store.get().docPath;
  applyFlags(w.flags);
  store.set({ ...(switched ? { ai: null, aiTask: null, aiList: false } : {}), pages: w.pages, docName: name, docPath: w.path ?? "", page: 0, ...selectionPatch([], -1), selectionGeneration: 0, message: w.error ?? w.notice ?? (name ? `${name} geöffnet: ${w.pages.length} Blätter` : "Kein Schema geöffnet") });
  if (switched) void syncAi().catch(e => store.set({ message: String(e) }));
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
  // reset simulation and marks; a released schematic asks whether a revision begins
  void afterOpen();
  // sheets changed in MacSchema and in kloxy: one choice per sheet
  if (w.twin_conflicts > 0) store.set({ dialog: "choose", choice: { title: "In MacSchema und in KXS geändert", cmd: "twin.resolve", kind: "twin", again: true } });
}

/** Takes over the sheet list after a sheet change (new, moved, removed, undo) and jumps to `goto`. */
export function applyPages(w: Workspace, goto: number, message?: string) {
  applyFlags(w.flags);
  store.set({ pages: w.pages, ...selectionPatch([], -1), selectionGeneration: 0, ...(message ? { message } : {}) });
  for (const c of view.all) {
    c.clearCache();
    c.setPages(w.pages);
    c.setSelection([], -1);
  }
  if (goto) view.sheet?.scrollToPage(goto);
  void loadProject();
}

/** What happens after the choice in the dialog for unsaved changes (`discard`: throw the changes away). */
let afterUnsaved: ((discard: boolean) => Promise<void>) | null = null;
export const unsavedAction = () => afterUnsaved;
export const clearUnsaved = () => {
  afterUnsaved = null;
};

/** Runs `proceed`; with unsaved changes the dialog asks first: save, discard or cancel. */
export function guardUnsaved(proceed: (discard: boolean) => Promise<void>) {
  if (!store.get().dirty) return void proceed(false).catch((e) => store.set({ message: String(e) }));
  afterUnsaved = proceed;
  store.set({ dialog: "unsaved" });
}

export async function openDocument() {
  try {
    const picked = await open({ directory: true, multiple: false, title: "Schema öffnen (Ordner .ewf oder .kxs)" });
    if (!picked || Array.isArray(picked)) return;
    guardUnsaved(async (discard) => {
      try {
        const revision = await core.relinkPreview(picked);
        if (revision) {
          const message = `Die bisherige EWF-Quelle fehlt. Die Dateien am neuen Ort stimmen mit der letzten Synchronisation überein. Arbeitskopie mit ${picked} verknüpfen?`;
          if (!(await confirm(message, { title: "EWF neu verknüpfen" }))) return;
        }
        showWorkspace(await core.openProject(picked, discard, revision ?? undefined));
      } catch (e) {
        store.set({ message: String(e) });
      }
    });
  } catch (e) {
    store.set({ message: String(e) });
  }
}
