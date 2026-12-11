// The own lists of company and project follow the open schematic: read when it changes and after the list editor
// saved, then shown in the menu «Liste», the command line and the titles of list tabs.

import { setOwnListCommands } from "../commands/registry";
import { proj } from "../project/ipc";
import { changeHooks } from "../project/sync";
import { store } from "../state";
import { menuLists, type DefEntry } from "./listDefs";
import { OWN_LISTS } from "./listKinds";

/** Takes the lists the project sees; list tabs read their list again. */
export function applyOwnLists(entries: DefEntry[]) {
  const own = menuLists(entries.filter((e) => e.origin !== "shipped"));
  OWN_LISTS.splice(0, OWN_LISTS.length, ...own);
  setOwnListCommands(own);
  for (const h of changeHooks.slice()) h();
}

export async function loadOwnLists() {
  try {
    applyOwnLists((await proj.listLibrary()).entries);
  } catch {
    // no core yet: the next schematic reads them
  }
}

/** Follow the open schematic (once at start). */
export function startOwnLists() {
  let path: string | undefined | null = null;
  const follow = () => {
    const p = store.get().docPath;
    if (p !== path) {
      path = p;
      void loadOwnLists();
    }
  };
  store.subscribe(follow);
  follow();
}
