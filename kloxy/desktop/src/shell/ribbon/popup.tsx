import { CaretDown } from "@phosphor-icons/react";
import { useLayoutEffect, useRef, useState } from "react";
import { navigationIndex } from "../navigation";
import { popPosition } from "../ribbonLogic";

export const Caret = () => <CaretDown size={8} weight="bold" aria-hidden="true" />;

/** Each popup owns its trigger. Do not dismiss on pointer-down before its toggle runs. */
export function useRibbonMenu(onClose: () => void) {
  const ref = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useLayoutEffect(() => {
    const menu = ref.current!;
    const sibling = menu.previousElementSibling;
    const trigger = sibling instanceof HTMLButtonElement ? sibling : null;
    const previous = trigger ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);
    const rect = menu.getBoundingClientRect();
    menu.style.left = Math.max(4, Math.min(rect.left, innerWidth - rect.width - 4)) + "px";
    menu.style.top = Math.max(4, Math.min(rect.top, innerHeight - rect.height - 4)) + "px";
    const items = () => [...menu.querySelectorAll<HTMLElement>('.sg-mi:not([aria-disabled=true])')];
    for (const item of items()) item.tabIndex = -1;
    const first = items().find(item => item.classList.contains("is-checked")) ?? items()[0] ?? menu;
    first.focus({ preventScroll: true });
    if (first !== menu) first.scrollIntoView({ block: "nearest" });

    const outside = (event: Event) => {
      const target = event.target as Node;
      if (!menu.contains(target) && !trigger?.contains(target)) close.current();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        close.current();
        previous?.focus({ preventScroll: true });
        return;
      }
      if (e.altKey || e.ctrlKey || e.metaKey || !menu.contains(e.target as Node)) return;
      const rows = items();
      const current = (e.target as Element).closest<HTMLElement>(".sg-mi");
      const next = navigationIndex(e.key, current ? rows.indexOf(current) : -1, rows.length, "vertical");
      if (next !== null) {
        e.preventDefault();
        e.stopPropagation();
        rows[next].focus();
      } else if (current && e.target === current && (e.key === "Enter" || e.key === " ")) {
        e.preventDefault();
        e.stopPropagation();
        previous?.focus({ preventScroll: true });
        current.click();
      }
    };
    const dismiss = () => close.current();
    const track = menu.closest(".hs-track");
    track?.addEventListener("scroll", dismiss);
    window.addEventListener("resize", dismiss);
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("focusin", outside, true);
    window.addEventListener("keydown", key, true);
    return () => {
      track?.removeEventListener("scroll", dismiss);
      window.removeEventListener("resize", dismiss);
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("focusin", outside, true);
      window.removeEventListener("keydown", key, true);
    };
  }, []);
  return { ref, tabIndex: -1, onPointerDown: (e: React.PointerEvent) => e.stopPropagation(),
    onContextMenu: (e: React.MouseEvent) => { e.preventDefault(); e.stopPropagation(); } };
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
