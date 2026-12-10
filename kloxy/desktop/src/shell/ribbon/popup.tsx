// Shared pieces of the ribbon's drop-down menus: the caret, closing on outside click and Esc, the fixed position, the
// button arrow that opens a menu.

import { CaretDown } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { popPosition } from "../ribbonLogic";

export const Caret = () => <CaretDown size={8} weight="bold" aria-hidden="true" />;

/** Closes on a click elsewhere and on Esc. */
export function useDismiss(onClose: () => void) {
  useEffect(() => {
    const down = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest?.("[data-ribbon-menu]")) onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("mousedown", down);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("mousedown", down);
      window.removeEventListener("keydown", key, true);
    };
  }, [onClose]);
}

export const popStyle = (at: DOMRect): React.CSSProperties => ({ position: "fixed", ...popPosition(at, window.innerWidth), width: "auto", minWidth: 220, zIndex: 40, textAlign: "left", fontSize: 13 });

/** Arrow on a button: opens the drop-down menu (the rectangle of the whole button is the anchor). */
export function usePop() {
  const [at, setAt] = useState<DOMRect | null>(null);
  const close = () => setAt(null);
  const toggle = (e: React.MouseEvent) => {
    e.stopPropagation();
    const r = (e.currentTarget.closest("[data-ribbon-split]") ?? e.currentTarget).getBoundingClientRect();
    setAt(at ? null : r);
  };
  return { at, close, toggle };
}
