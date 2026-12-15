// The catalogue of step kinds: a search over every rule and group with the clause it comes from. A pick adds the step.

import { MagnifyingGlass, X } from "@phosphor-icons/react";
import { useMemo, useState } from "react";
import { stepIndex } from "../../settings/windowLogic";
import type { StepKind } from "../pipelineIpc";
import { searchKinds, targetKey } from "../pipelineLogic";

interface Props {
  kinds: StepKind[];
  onPick: (kind: StepKind) => void;
  onClose: () => void;
}

export function Catalogue({ kinds, onPick, onClose }: Props) {
  const [query, setQuery] = useState("");
  const [cur, setCur] = useState(0);
  const groups = useMemo(() => searchKinds(kinds, query), [kinds, query]);
  const flat = groups.flatMap((g) => g.kinds);
  const key = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      onClose();
    } else if (e.key === "Enter" && flat[cur]) {
      e.preventDefault();
      onPick(flat[cur]);
    } else {
      const next = stepIndex(cur, e.key, flat.length);
      if (next !== null && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
        e.preventDefault();
        setCur(next);
        requestAnimationFrame(() => document.querySelector(".pl-kind.is-cur")?.scrollIntoView({ block: "nearest" }));
      }
    }
  };
  return (
    <div className="pl-cat" role="dialog" aria-label="Schritt hinzufügen" onKeyDown={key}>
      <div className="pl-cat-head">
        <MagnifyingGlass size={14} aria-hidden />
        <input value={query} placeholder="Regel oder Gruppe suchen: Name, Norm, Stichwort" aria-label="Schritt suchen" autoFocus onChange={(e) => (setQuery(e.target.value), setCur(0))} />
        <button type="button" className="st-clear" aria-label="Schliessen" onClick={onClose}>
          <X size={12} />
        </button>
      </div>
      <div className="pl-cat-list" role="listbox" aria-label="Schrittarten">
        {groups.map((g) => (
          <section key={g.group}>
            <div className="st-sec">{g.label}</div>
            {g.kinds.map((k) => {
              const i = flat.indexOf(k);
              return (
                <div key={targetKey(k.run)} role="option" aria-selected={i === cur} className={`pl-kind${i === cur ? " is-cur" : ""}`} title={`${k.what}${k.clause ? `\n${k.clause}` : ""}`} onMouseMove={() => i !== cur && setCur(i)} onClick={() => onPick(k)}>
                  <span className="pl-kind-label">{"group" in k.run ? `${k.label}, alle Regeln` : k.label}</span>
                  <span className="pl-kind-clause">{k.clause || k.what}</span>
                </div>
              );
            })}
          </section>
        ))}
        {flat.length === 0 && <div className="pl-empty">Nichts gefunden</div>}
      </div>
    </div>
  );
}
