// The tree of the areas on the left of the settings window. The same entries in every scope and mode, so nothing moves:
// an area that shows nothing in the view is dimmed, not removed.

import { useRef } from "react";
import type { AreaEntry } from "./windowLogic";
import { stepIndex } from "./windowLogic";

export function AreaTree({ entries, total, area, onPick }: { entries: AreaEntry[]; total: number; area: string | null; onPick: (area: string | null) => void }) {
  const tree = useRef<HTMLDivElement>(null);
  const all: { id: string | null; label: string; count: number }[] = [{ id: null, label: "Alle", count: total }, ...entries];
  const at = Math.max(0, all.findIndex((e) => e.id === area));
  const key = (e: React.KeyboardEvent) => {
    const next = stepIndex(at, e.key, all.length);
    if (next === null) return;
    e.preventDefault();
    onPick(all[next].id);
    requestAnimationFrame(() => tree.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  };
  return (
    <div className="st-tree" role="tablist" aria-orientation="vertical" aria-label="Bereiche" ref={tree} onKeyDown={key}>
      {all.map((e, i) => (
        <div key={e.id ?? "all"} role="tab" tabIndex={i === at ? 0 : -1} aria-selected={i === at} className={e.count === 0 ? "is-empty" : undefined} onClick={() => onPick(e.id)}>
          <span className="st-tree-label">{e.label}</span>
          <span className="st-tree-count">{e.count || ""}</span>
        </div>
      ))}
    </div>
  );
}
