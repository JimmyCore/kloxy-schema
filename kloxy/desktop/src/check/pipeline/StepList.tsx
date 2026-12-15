// The list of steps of the pipeline editor: one block per step with its switch, name, origin and the buttons to move and
// remove it. A step is dragged by its grip (pointer events, as the webview does not pass drag and drop on) or moved
// with the arrow buttons.

import { ArrowDown, ArrowUp, DotsSixVertical, X } from "@phosphor-icons/react";
import { useRef, useState } from "react";
import type { Layer, StepKind, StepView } from "../pipelineIpc";
import { LAYER_LABEL, originText, rowAt, stepTitle } from "../pipelineLogic";

interface Props {
  steps: StepView[];
  kinds: StepKind[];
  scope: Layer;
  selected: string | null;
  editable: boolean;
  /** what a trial found per step, `null` while there is no result for these steps */
  found: (index: number) => number | null;
  onSelect: (id: string) => void;
  onToggle: (id: string, on: boolean) => void;
  onNudge: (id: string, by: -1 | 1) => void;
  onMove: (id: string, over: string) => void;
  onRemove: (id: string) => void;
}

export function StepList({ steps, kinds, scope, selected, editable, found, onSelect, onToggle, onNudge, onMove, onRemove }: Props) {
  const rows = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<{ id: string; over: string } | null>(null);

  const rects = () => [...(rows.current?.querySelectorAll<HTMLElement>("[data-step]") ?? [])].map((el) => ({ id: el.dataset.step ?? "", top: el.getBoundingClientRect().top, bottom: el.getBoundingClientRect().bottom }));
  const startDrag = (e: React.PointerEvent, id: string) => {
    if (!editable || e.button !== 0) return;
    e.preventDefault();
    onSelect(id);
    setDrag({ id, over: id });
    const move = (ev: PointerEvent) => setDrag((d) => (d ? { ...d, over: rowAt(rects(), ev.clientY) ?? d.id } : d));
    const end = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      const over = rowAt(rects(), ev.clientY);
      setDrag(null);
      if (ev.type === "pointerup" && over && over !== id) onMove(id, over);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  };

  if (steps.length === 0) return <div className="pl-empty">Keine Schritte, unten einen hinzufügen</div>;
  return (
    <div className="pl-rows" ref={rows} role="list" aria-label="Schritte">
      {steps.map((s, i) => {
        const off = s.step.enabled === false;
        const own = s.origin === scope;
        const n = found(i);
        const title = stepTitle(kinds, { ...s.step, id: s.id });
        return (
          <div
            key={s.id}
            role="listitem"
            data-step={s.id}
            className={`pl-row${s.id === selected ? " is-sel" : ""}${drag?.id === s.id ? " is-drag" : ""}${drag && drag.over === s.id && drag.id !== s.id ? " is-over" : ""}${off ? " is-off" : ""}`}
            onClick={() => onSelect(s.id)}
          >
            <span className={`pl-grip${editable ? "" : " is-off"}`} title={editable ? "Ziehen, um den Schritt zu verschieben" : undefined} onPointerDown={(e) => startDrag(e, s.id)}>
              <DotsSixVertical size={14} />
            </span>
            <label className="sg-cb" title={off ? "Schritt einschalten" : "Schritt ausschalten"} onClick={(e) => e.stopPropagation()}>
              <input type="checkbox" checked={!off} disabled={!editable} aria-label={`${title}: aktiv`} onChange={(e) => onToggle(s.id, e.target.checked)} />
            </label>
            <span className="pl-title" title={title}>
              {title}
            </span>
            <span className={`pl-origin${own ? " is-own" : ""}`} title={originText(s.origin, s.overridden)}>
              {LAYER_LABEL[s.origin]}
              {s.overridden.length > 0 ? "*" : ""}
            </span>
            <span className="pl-found" title={n === null ? undefined : "Befunde im Probelauf"}>
              {n === null ? "" : n}
            </span>
            <span className="pl-acts">
              <button type="button" className="sg-btn sg-btn--icon" disabled={!editable || i === 0} aria-label={`${title}: nach oben`} title="Nach oben" onClick={(e) => (e.stopPropagation(), onNudge(s.id, -1))}>
                <ArrowUp size={14} />
              </button>
              <button type="button" className="sg-btn sg-btn--icon" disabled={!editable || i === steps.length - 1} aria-label={`${title}: nach unten`} title="Nach unten" onClick={(e) => (e.stopPropagation(), onNudge(s.id, 1))}>
                <ArrowDown size={14} />
              </button>
              <button type="button" className="sg-btn sg-btn--icon" disabled={!editable} aria-label={`${title}: entfernen`} title={own ? "Schritt entfernen" : `Schritt aus dem Ablauf nehmen, ${LAYER_LABEL[s.origin]} behält ihn`} onClick={(e) => (e.stopPropagation(), onRemove(s.id))}>
                <X size={14} />
              </button>
            </span>
          </div>
        );
      })}
    </div>
  );
}
