// Speichern unter: Namen wählen (ein .ewf ist ein Ordner), Kern schreibt die Kopie und öffnet sie.

import { save } from "@tauri-apps/plugin-dialog";
import { core } from "../ipc";
import { store } from "../state";
import { execKernel } from "./registry";

export async function saveAs() {
  const name = store.get().docName;
  if (!name) return void store.set({ message: "Kein Schema geöffnet." });
  try {
    const path = await save({ title: "Speichern unter", defaultPath: `${name} Kopie.ewf`, filters: [{ name: "Schema", extensions: ["ewf"] }] });
    if (!path) return;
    const r = await execKernel("file.saveas", path);
    if (r.ok) {
      const w = await core.workspace();
      store.set({ docName: w.path ? w.path.split(/[\/]/).pop()!.replace(/\.ewf$/i, "") : name });
    }
  } catch (e) {
    store.set({ message: String(e) });
  }
}
