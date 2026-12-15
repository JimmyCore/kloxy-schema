// Opens the settings window, at one setting when a key is given (deep link). A check finding that names a rule, a menu
// entry and the command line use this.

import { openPanel } from "../shell/panels/index";
import { store } from "../state";
import { setTarget } from "./target";
import type { Target } from "./windowLogic";

export function openSettings(target: Target = {}) {
  setTarget(target);
  if (store.get().panel !== "app.settings") openPanel("app.settings");
}
