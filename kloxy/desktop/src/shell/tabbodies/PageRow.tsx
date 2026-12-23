import { useUi, view } from "../../state";
import type { MenuAt } from "./PageMenu";
import { wasDragged } from "./pageDrag";

/** A row of the sheet list. `depth` indents sheets in folders (like `.sg-tree`). */
export function PageRow({ num, title, depth = 0, missing, onMenu, drag }: { num: number; title: string; depth?: number; missing?: boolean; onMenu: (m: MenuAt) => void; drag?: { idx: number; line: "top" | "bottom" | ""; moving: boolean; down: (e: React.PointerEvent) => void } }) {
  const cur = useUi((s) => s.page === num);
  const line = drag?.line === "top" ? "inset 0 2px 0 var(--ink)" : drag?.line === "bottom" ? "inset 0 -2px 0 var(--ink)" : undefined;
  return (
    <div
      aria-label={`${num} ${title}${cur ? " · aktiv" : ""}`}
      role="button"
      tabIndex={missing ? -1 : 0}
      aria-current={cur ? "page" : undefined}
      aria-disabled={missing || undefined}
      onKeyDown={(e) => {
        if (!missing && (e.key === "Enter" || e.key === " ")) {
          e.preventDefault();
          view.sheet?.scrollToPage(num);
        }
      }}
      data-page-idx={drag?.idx}
      className={`sg-row${cur ? " is-selected is-focus" : ""}`}
      style={{ ...(depth ? ({ "--depth": depth } as React.CSSProperties) : null), ...(missing || drag?.moving ? { opacity: 0.55 } : null), ...(line ? { boxShadow: line } : null) }}
      onPointerDown={drag?.down}
      onClick={() => !missing && !wasDragged() && view.sheet?.scrollToPage(num)}
      onContextMenu={(e) => {
        e.preventDefault();
        if (!missing) onMenu({ x: e.clientX, y: e.clientY, num });
      }}
      title={missing ? `${num} ${title}\nDas Blatt gibt es nicht mehr (Ordner pflegen › fehlende Einträge entfernen)` : `${num} ${title}`}
    >
      <span className="key">{num}</span>
      <span className="label">{title}</span>
    </div>
  );
}
