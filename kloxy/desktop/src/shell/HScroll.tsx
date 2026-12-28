// Scrollable toolbar with fixed edge controls.

import { CaretLeft, CaretRight } from "@phosphor-icons/react";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { navigationIndex } from "./navigation";

const STEP = 0.7;

export function HScroll({
  children,
  className,
  trackClassName,
  role,
  label,
  cur,
  watch,
  arrowSize = 12,
  reset,
  onActivate,
}: {
  children: ReactNode;
  className?: string;
  trackClassName?: string;
  role?: string;
  label?: string;
  cur?: string | null;
  watch?: unknown;
  arrowSize?: number;
  reset?: boolean;
  onActivate?: (index: number) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [edge, setEdge] = useState<{ l: boolean; r: boolean }>({ l: false, r: false });
  const measure = () => {
    const el = ref.current;
    if (!el) return;
    const l = el.scrollLeft > 0.5;
    const r = el.scrollLeft + el.clientWidth < el.scrollWidth - 0.5;
    setEdge((e) => (e.l === l && e.r === r ? e : { l, r }));
  };
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    for (const c of el.children) ro.observe(c);
    el.addEventListener("scroll", measure, { passive: true });

    const wheel = (e: WheelEvent) => {
      if ((e.target as Element).closest("[data-ribbon-menu]") || el.scrollWidth <= el.clientWidth + 0.5) return;
      const d = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      if (!d) return;
      e.preventDefault();
      el.scrollLeft += e.deltaMode === 1 ? d * 24 : d;
    };
    el.addEventListener("wheel", wheel, { passive: false });
    if (reset) el.scrollLeft = 0;
    measure();
    return () => {
      ro.disconnect();
      el.removeEventListener("scroll", measure);
      el.removeEventListener("wheel", wheel);
    };
  }, [watch, reset]);
  useLayoutEffect(() => {
    const el = ref.current;
    const t = cur ? el?.querySelector<HTMLElement>(cur) : null;
    if (!el || !t) return;
    const reveal = () => {
      const er = el.getBoundingClientRect();
      const tr = t.getBoundingClientRect();
      if (tr.left < er.left) el.scrollLeft -= er.left - tr.left;
      else if (tr.right > er.right) el.scrollLeft += tr.right - er.right;
      measure();
    };
    reveal();
    const observer = new ResizeObserver(reveal);
    observer.observe(el.parentElement ?? el);
    return () => observer.disconnect();
  }, [cur, watch]);
  const shift = (dir: -1 | 1) => {
    const el = ref.current;
    if (el) el.scrollLeft += dir * Math.max(60, el.clientWidth * STEP);
  };
  return (
    <div className={`hs${className ? ` ${className}` : ""}`}>
      {edge.l && (
        <button type="button" className="hs-arrow" tabIndex={-1} aria-label="Nach links schieben" onClick={() => shift(-1)}>
          <CaretLeft size={arrowSize} weight="bold" />
        </button>
      )}
      <div ref={ref} className={`hs-track${trackClassName ? ` ${trackClassName}` : ""}`} role={role} aria-label={label}
        onKeyDown={e => {
          if (role !== "tablist" || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
          const tabs = [...e.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]')];
          const index = tabs.indexOf(e.target as HTMLElement);
          if (index < 0) return;
          const next = navigationIndex(e.key, index, tabs.length, "horizontal");
          if (next == null) return;
          e.preventDefault();
          tabs[next].focus({ preventScroll: true });
          if (onActivate) onActivate(next);
          else tabs[next].click();
        }}>
        {children}
      </div>
      {edge.r && (
        <button type="button" className="hs-arrow" tabIndex={-1} aria-label="Nach rechts schieben" onClick={() => shift(1)}>
          <CaretRight size={arrowSize} weight="bold" />
        </button>
      )}
    </div>
  );
}
