// Small helpers of the check and simulation commands: message, current sheet, open document.

import { store } from "../state";

export const say = (message: string) => store.set({ message });

export function curPage(): number {
  return store.get().page || store.get().pages[0]?.num || 0;
}

export const hasDoc = () => !!store.get().docName;
