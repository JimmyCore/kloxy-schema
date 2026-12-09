import type { CSSProperties } from "react";
import type { InfoRowData } from "./types";

export function InfoRow({ r, id, cls, style, onSelect }: { r: InfoRowData; id: string; cls: string; style: CSSProperties; onSelect: () => void }) {
  return (
    <div id={id} className={cls} style={style} role="treeitem" aria-level={r.depth + 1} onPointerDown={onSelect}>
      <span className="se-chev" />
      <span className="se-note">{r.text}</span>
    </div>
  );
}
