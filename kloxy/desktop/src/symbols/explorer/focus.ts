// Focus handling of the explorer: the search field on request, giving the focus back to the sheet.

import { useEffect, type RefObject } from "react";
import { showTab } from "../../dock/actions";
import { isFloat } from "../../dock/model";
import { store } from "../../state";

let focusWanted = false;
const focusHooks = new Set<() => void>();

/** Shows the explorer (the tab wherever it is, also detached) and focuses the search field: command `tool.symbol`. */
export function openSymbolExplorer() {
  store.set({ message: "SYMBOL" });
  const z = showTab("symbole", { focus: true });
  // detached: the explorer window focuses its own search field (asked over the bridge)
  if (!z || !isFloat(z)) focusSymbolSearch();
}

/** Focuses the explorer's search field in this window (at once or as soon as the explorer appears). */
export function focusSymbolSearch() {
  focusWanted = true;
  focusHooks.forEach((f) => f());
}

/** Takes the focus out of the explorer so R (rotate), Esc and the sheet keys work again. */
export function releaseFocus() {
  const a = document.activeElement as HTMLElement | null;
  if (a && a !== document.body) a.blur();
}

/** Serves the focus request from `tool.symbol` for the search field. */
export function useFocusRequest(input: RefObject<HTMLInputElement | null>) {
  useEffect(() => {
    const go = () => {
      if (!focusWanted) return;
      focusWanted = false;
      requestAnimationFrame(() => {
        input.current?.focus();
        input.current?.select();
      });
    };
    focusHooks.add(go);
    go();
    return () => {
      focusHooks.delete(go);
    };
  }, []);
}
