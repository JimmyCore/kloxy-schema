import { ArrowsInLineVertical, Funnel, MagnifyingGlass, X } from "@phosphor-icons/react";
import type { RefObject } from "react";
import type { ExplorerView } from "../explorerRows";

const VIEWS = [
  ["classes", "Gerätearten", "Gleiche Geräteart über alle Bibliotheken hinweg"],
  ["trades", "Fachgruppen", "Symbole nach Fachgruppe"],
  ["sources", "Herkunft", "Bibliotheken und ihre Originalgruppen"],
] as const;

/** Search field and the line below it with the hit count, the workspace filter and "collapse all". */
export function SearchBar({ view, onView, input, q, info, fitOn, workspace, onQuery, onToggleFit, onCollapseAll }: {
  view: ExplorerView | null;
  onView: (v: ExplorerView) => void;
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
      {view && <div className="se-views" role="group" aria-label="Symbole gruppieren" onKeyDown={(e) => e.stopPropagation()}>
        {VIEWS.map(([key, label, description]) => (
          <button type="button" key={key} aria-pressed={key === view} title={description} onClick={() => onView(key)}>
            {label}
          </button>
        ))}
      </div>}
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
