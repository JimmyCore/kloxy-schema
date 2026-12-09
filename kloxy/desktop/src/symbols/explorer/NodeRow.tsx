import { CaretDown, CaretRight } from "@phosphor-icons/react";
import type { CSSProperties, MouseEvent } from "react";
import type { NodeRowData } from "./types";

export function NodeRow({ r, id, cls, style, selected, onToggle, onMenu }: {
  r: NodeRowData;
  id: string;
  cls: string;
  style: CSSProperties;
  selected: boolean;
  onToggle: () => void;
  onMenu: (e: MouseEvent) => void;
}) {
  return (
    <div
      id={id}
      className={cls}
      style={style}
      role="treeitem"
      aria-level={r.depth + 1}
      aria-expanded={r.open}
      aria-selected={selected}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        onToggle();
      }}
      onContextMenu={onMenu}
      title={r.hint}
    >
      {r.open ? <CaretDown size={12} className="se-chev" /> : <CaretRight size={12} className="se-chev" />}
      <span className="se-label">{r.label}</span>
      <span className="se-count">{r.count}</span>
    </div>
  );
}
