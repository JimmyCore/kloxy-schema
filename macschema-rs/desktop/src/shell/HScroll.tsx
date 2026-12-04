// Waagrecht schiebbare Leiste: nichts wird abgeschnitten. Passt der Inhalt nicht, erscheinen am Rand Pfeile, das Mausrad
// schiebt waagrecht, und beim Darüberfahren zeigt sich unten eine dünne Laufleiste. Ein gewähltes Element (`cur`) rückt ins Bild.
// Genutzt von Menüband, Reiterzeile des Menübands und den Reiterleisten der Spalten. Ohne Gleiten (nichts läuft nach).

import { CaretLeft, CaretRight } from "@phosphor-icons/react";
import { useEffect, useRef, useState, type ReactNode } from "react";

/** Weite eines Pfeilklicks: gut zwei Drittel der sichtbaren Breite, so bleibt ein Element als Anhaltspunkt stehen. */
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
}: {
  children: ReactNode;
  /** Klasse des äusseren Rahmens (Höhe, Hintergrund) */
  className?: string;
  /** Klasse der schiebenden Spur (Abstände zwischen den Elementen) */
  trackClassName?: string;
  role?: string;
  label?: string;
  /** CSS-Selektor des Elements, das sichtbar sein soll (z. B. der gewählte Reiter) */
  cur?: string | null;
  /** Wert, bei dessen Änderung neu gemessen wird (Anzahl Elemente, Reiter) */
  watch?: unknown;
  arrowSize?: number;
  /** bei Änderung von `watch` wieder ganz links beginnen (Menüband beim Reiterwechsel) */
  reset?: boolean;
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
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    for (const c of el.children) ro.observe(c);
    el.addEventListener("scroll", measure, { passive: true });
    // Rad senkrecht = waagrecht schieben (die Leiste hat keinen senkrechten Inhalt)
    const wheel = (e: WheelEvent) => {
      if (el.scrollWidth <= el.clientWidth + 0.5) return;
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
  }, [watch]);
  useEffect(() => {
    const el = ref.current;
    const t = cur ? el?.querySelector<HTMLElement>(cur) : null;
    if (!el || !t) return;
    const er = el.getBoundingClientRect();
    const tr = t.getBoundingClientRect();
    if (tr.left < er.left) el.scrollLeft -= er.left - tr.left;
    else if (tr.right > er.right) el.scrollLeft += tr.right - er.right;
    measure();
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
      <div ref={ref} className={`hs-track${trackClassName ? ` ${trackClassName}` : ""}`} role={role} aria-label={label}>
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
