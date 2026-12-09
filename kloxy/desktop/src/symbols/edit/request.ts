// Requests to open the symbol editor from elsewhere (explorer, context menu in the sheet).

import { openPanel } from "../../shell/panels/index";

/** Symbol the editor should select when it opens (explorer > edit). */
let editWanted: { id: string; library: string } | null = null;

/** Hands over the pending request of the explorer (once). */
export function takeEditWanted(): { id: string; library: string } | null {
  const w = editWanted;
  editWanted = null;
  return w;
}

/** Opens the symbol editor with this symbol (library chosen, symbol selected in the list). */
export function editSymbolInEditor(id: string, library: string) {
  editWanted = { id, library };
  window.dispatchEvent(new Event("kloxy:symedit"));
  openPanel("sym.edit");
}

/** Opens the symbol editor in the "Auswahl speichern" tab (context menu in the sheet: "Als Symbol speichern …"). */
export function saveSelectionAsSymbol() {
  window.dispatchEvent(new Event("kloxy:symsave"));
  openPanel("sym.edit");
  // a window that has just opened reads the selection on its first load and switches to the tab itself
}
