// Arming the symbol tool from the explorer (click, Enter, drag) and the symbol index for quick insert.

import { execKernel } from "../../commands/registry";
import { store, view } from "../../state";
import type { ArtHit } from "../ipc";
import { disarmPart } from "../parts";
import { loadSymbol } from "../SymbolPicker";
import { sections, type SymEntry } from "../explorerRows";
import { loadTree } from "./tree";

/** Arms the symbol tool with the symbol; the ghost appears at once, the core's plan follows. */
export async function arm(id: string) {
  disarmPart();
  await execKernel("tool.place", id);
  // ghost only while the symbol tool still runs (dragging into the parts bar cancels it)
  void loadSymbol(id).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(id, d?.items ?? null));
}

/** Places an article: its symbol hangs on the pointer, the device gets type and pin names
 * (`tool.place.article`, like "Setzen" in the article tab). Without a symbol the status line says why. */
export async function armArticle(a: ArtHit) {
  if (!a.symbol) {
    store.set({ message: a.missing || `Kein Symbol für ${a.typ}` });
    return;
  }
  disarmPart();
  const r = await execKernel("tool.place.article", a.typ);
  if (!r.ok) return;
  void loadSymbol(a.symbol).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(a.symbol, d?.items ?? null));
}

/** Arms a symbol (preview at the pointer), like a click in the explorer. */
export const armSymbol = (id: string) => arm(id);

/** All symbols with their place and search text (for quick insert at the pointer). */
export async function symbolIndex(): Promise<{ all: SymEntry[]; byId: Map<string, SymEntry> }> {
  const { byId } = sections(await loadTree());
  return { all: [...byId.values()], byId };
}
