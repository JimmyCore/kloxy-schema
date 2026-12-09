// Ctrl+Shift+A: shows or hides the task list.

import { showTab } from "../../dock/actions";
import { store } from "../../state";

export function toggleTaskList() {
  showTab("chat");
  store.set({ aiList: !store.get().aiList });
}
