// Check and simulation in the UI: entry point of the commands in `sim`, `revMarks`, `checks` and `exports`, and what
// ties them together (reset after opening a schematic, follow-up after changes).

import { check } from "../check/ipc";
import { changeHooks } from "../project/sync";
import { checkUi } from "../sheet";
import { openPanel } from "../shell/panels/open";
import { view } from "../state";
import { hasDoc } from "./checkCommon";
import { invalidateMarks, refreshMarks } from "./revMarks";
import { invalidateSim, refreshSim } from "./sim";

export * from "./checks";
export * from "./exports";
export * from "./revMarks";
export * from "./sim";

/** The schematic was opened: reset everything and, for a released state, ask whether a revision starts. */
export async function afterOpen() {
  invalidateSim();
  invalidateMarks();
  checkUi.reset();
  const c = view.sheet;
  c?.setSim(null);
  c?.setRevMarks(null);
  c?.setAreaBox(null);
  if (!hasDoc()) return;
  try {
    const a = await check.revOpenAsk();
    if (a.ask) {
      checkUi.set({ ask: a });
      openPanel("rev.ask");
    }
  } catch {
    // no revisions, no question
  }
}

changeHooks.push(() => {
  const u = checkUi.get();
  checkUi.set({ stale: { std: u.std !== null, texts: u.texts !== null, pipes: u.pipes !== null, devices: u.devices !== null } });
  void refreshSim();
  void refreshMarks();
});
