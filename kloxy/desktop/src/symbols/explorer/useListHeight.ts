import { useLayoutEffect, useState, type RefObject } from "react";
import type { SymTree } from "../ipc";
import { mem } from "./memory";

/** Restores the scroll position and follows the height of the list (for the virtual rows). */
export function useListHeight(list: RefObject<HTMLDivElement | null>, tree: SymTree | null) {
  const [height, setHeight] = useState(480);
  useLayoutEffect(() => {
    const el = list.current;
    if (!el) return;
    el.scrollTop = mem.scroll;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    setHeight(el.clientHeight);
    return () => ro.disconnect();
  }, [tree]);
  return height;
}
