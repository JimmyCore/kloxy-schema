// List of the suggestions under the composer.

import { useEffect, useRef } from "react";
import type { Suggestion } from "./suggestionsLogic";

export function SuggestList({ items, active, onPick }: { items: Suggestion[]; active: number; onPick: (s: Suggestion) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.querySelector(".is-checked")?.scrollIntoView({ block: "nearest" });
  }, [active]);
  return (
    <div ref={ref} className="sg-menu ch-menu ch-suggest" role="listbox" onMouseDown={(e) => e.preventDefault()}>
      {items.map((s, i) => (
        <div key={s.key} role="option" aria-selected={i === active} className={`sg-mi${i === active ? " is-checked" : ""}`} onClick={() => onPick(s)}>
          <span />
          <div>
            {s.label}
            <small>{s.hint}</small>
          </div>
          <span />
        </div>
      ))}
    </div>
  );
}
