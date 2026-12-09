import { ArrowsInLineVertical, Funnel, MagnifyingGlass, X } from "@phosphor-icons/react";
import type { RefObject } from "react";

/** Search field and the line below it with the hit count, the workspace filter and "collapse all". */
export function SearchBar({ input, q, info, fitOn, workspace, onQuery, onToggleFit, onCollapseAll }: {
  input: RefObject<HTMLInputElement | null>;
  q: string;
  info: string;
  fitOn: boolean;
  workspace: string;
  onQuery: (v: string) => void;
  onToggleFit: () => void;
  onCollapseAll: () => void;
}) {
  return (
    <>
      <div className="se-search">
        <div className="sg-input se-field">
          <MagnifyingGlass size={16} aria-hidden="true" />
          <input ref={input} value={q} onChange={(e) => onQuery(e.target.value)} placeholder="Symbol suchen" aria-label="Symbole suchen" aria-controls="se-tree" spellCheck={false} />
          {q && (
            <button type="button" className="se-clear" aria-label="Suche leeren (Esc)" title="Suche leeren (Esc)" onClick={() => onQuery("")}>
              <X size={14} />
            </button>
          )}
        </div>
      </div>
      <div className="se-info">
        <span>{info}</span>
        <button
          type="button"
          className={`sg-btn sg-btn--icon${fitOn ? " is-on" : ""}`}
          aria-pressed={fitOn}
          aria-label={fitOn ? `Nur Symbole für ${workspace === "prinzip" ? "Prinzip" : "Elektro"} (alle zeigen)` : "Alle Symbole (nur passende zeigen)"}
          title={fitOn ? `Nur Symbole für ${workspace === "prinzip" ? "Prinzip" : "Elektro"}` : "Alle Symbole"}
          onClick={onToggleFit}
        >
          <Funnel size={14} weight={fitOn ? "fill" : "regular"} />
        </button>
        <button type="button" className="sg-btn sg-btn--icon" aria-label="Gruppen zuklappen" title="Gruppen zuklappen" onClick={onCollapseAll}>
          <ArrowsInLineVertical size={14} />
        </button>
      </div>
    </>
  );
}
