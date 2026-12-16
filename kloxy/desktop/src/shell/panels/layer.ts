// Whether a window is the one on top of the stack: a window below it ignores keys such as Esc.

import { createContext, useContext, useEffect, useRef } from "react";

export const OnTop = createContext(true);

/** Whether the window this is drawn in is the one on top. */
export const useOnTop = () => useContext(OnTop);

/** Esc closes the window this is drawn in, only while it is on top. */
export function useEscape(onClose: () => void) {
  const top = useOnTop();
  const latest = useRef(onClose);
  latest.current = onClose;
  useEffect(() => {
    if (!top) return;
    const h = (e: KeyboardEvent) => {
      if (e.key === "Escape") latest.current();
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [top]);
}
