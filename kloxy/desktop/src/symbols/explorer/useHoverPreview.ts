import { useEffect, useRef, useState, type RefObject } from "react";
import { previewTop } from "../explorerState";
import type { SymEntry } from "../explorerRows";
import { PREVIEW } from "./constants";

export type Hover = { e: SymEntry; top: number; left: number };

/** The large preview beside a row after the pointer rested on it. Not while a drag runs. */
export function useHoverPreview(list: RefObject<HTMLDivElement | null>, dragging: RefObject<boolean>) {
  const [hover, setHover] = useState<Hover | null>(null);
  const hoverTimer = useRef(0);

  useEffect(() => () => window.clearTimeout(hoverTimer.current), []);

  const hideHover = () => {
    window.clearTimeout(hoverTimer.current);
    setHover(null);
  };
  const enterRow = (e: SymEntry, el: HTMLElement) => {
    if (dragging.current) return;
    window.clearTimeout(hoverTimer.current);
    hoverTimer.current = window.setTimeout(() => {
      const r = el.getBoundingClientRect();
      const host = list.current?.getBoundingClientRect();
      const top = previewTop(r.top, window.innerHeight, PREVIEW);
      setHover({ e, top, left: (host?.right ?? r.right) + 6 });
    }, 320);
  };
  /** The pointer left the list: a pending preview is dropped. */
  const cancelPending = () => window.clearTimeout(hoverTimer.current);

  return { hover, hideHover, enterRow, cancelPending };
}
