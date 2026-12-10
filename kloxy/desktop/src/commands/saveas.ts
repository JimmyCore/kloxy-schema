// Save as: pick a name (an .ewf is a folder), the core writes the copy and opens it.

import { save } from "@tauri-apps/plugin-dialog";
import { core } from "../ipc";
import { store } from "../state";
import { execKernel } from "./registry";
import { docName } from "./docName";

export async function saveAs() {
  const name = store.get().docName;
  if (!name) return void store.set({ message: "Kein Schema geöffnet." });
  try {
    const path = await save({ title: "Speichern unter", defaultPath: `${name} Kopie.ewf`, filters: [{ name: "Schema", extensions: ["ewf"] }] });
    if (!path) return;
    const r = await execKernel("file.saveas", path);
    if (r.ok) {
      const w = await core.workspace();
      store.set({ docName: docName(w.path) || name });
    }
  } catch (e) {
    store.set({ message: String(e) });
  }
}
