// Inspector of the selection (right column). The sections come from the core (`kxcore::inspector::inspect_full`); every
// change is a command with an argument and so one undo step. The header shows kind and name, then come the sections
// that fit the selection (align, device, connections, contact mirror, references, geometry, the core of a conductor,
// text, position, size, appearance). Without a selection one line shows the sheet with the way to its properties. The sections live in
// `./inspector/`.

import { Copy, Trash } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { runCommand } from "../commands/registry";
import { structure, type InspectDetail, type InspectFull } from "../plant/ipc_structure";
import { selectionMatches } from "../selection";
import { useUi } from "../state";
import { ArrangeSection } from "./inspector/ArrangeSection";
import { DeviceSections } from "./inspector/DeviceSections";
import { headSub, headTitle, selectionSummary } from "./inspector/inspectorLogic";
import { LineSection } from "./inspector/LineSection";
import { PositionSection } from "./inspector/PositionSection";
import { SheetBar } from "./inspector/SheetBar";
import { StrokeSection } from "./inspector/StrokeSection";
import { TextSection } from "./inspector/TextSection";
import { WireSection } from "./inspector/WireSection";

function Sections({ d }: { d: InspectDetail }) {
  const wireOnly = d.kind === "wire";
  const bb = d.bbox;
  return (
    <>
      {d.units >= 2 && !wireOnly && <ArrangeSection units={d.units} />}
      {d.device && <DeviceSections d={d.device} page={d.page} />}
      {d.line && <LineSection line={d.line} />}
      {d.wire?.core != null && <WireSection d={d} core={d.wire.core} />}
      {d.text && <TextSection d={d} text={d.text} />}
      {!d.line && !wireOnly && bb && <PositionSection d={d} bb={bb} />}
      {d.stroke && <StrokeSection d={d} sd={d.stroke} />}
    </>
  );
}

export function Inspector() {
  const sel = useUi((s) => s.selection);
  const units = useUi((s) => s.selectionUnits) || sel;
  const selPage = useUi((s) => s.selectionPage);
  const selectionKey = useUi((s) => s.selectionKey);
  const generation = useUi((s) => s.selectionGeneration);
  const message = useUi((s) => s.message);
  const open = useUi((s) => s.pages.length > 0);
  const [response, setResponse] = useState<{ key: string; page: number; generation: number; info: InspectFull | null } | null>(null);
  useEffect(() => {
    if (sel === 0) {
      setResponse(null);
      return;
    }
    let alive = true;
    const receive = (info: InspectFull | null) => {
      if (alive) setResponse({ key: selectionKey, page: selPage, generation, info });
    };
    void structure
      .inspect()
      .then(receive)
      .catch(() => receive(null));
    return () => {
      alive = false;
    };
  }, [sel, selPage, selectionKey, generation, message]);
  if (!open) return null;
  if (sel === 0) return <SheetBar />;
  const current = response?.key === selectionKey && response.page === selPage && response.generation === generation;
  // Keep focused fields mounted during a refresh of the same selection.
  const detail = response?.key === selectionKey && response.page === selPage ? response.info?.detail ?? null : null;
  const d = selectionMatches(detail, selPage, selectionKey) ? detail : null;
  const dev = d?.device;
  return (
    <div id="selection-inspector" data-workspace-zone="" tabIndex={0} className="sg-insp" role="region" aria-label="Eigenschaften der Auswahl" data-testid="selection-inspector" aria-busy={!current}>
      <div className="sg-ins-head is-two is-sticky">
        <div className="t" role="status" aria-atomic="true">
          <b className={dev ? "sg-mono" : ""} title={d?.title}>{headTitle(d?.title, units)}</b>
          <span className="what" title={d?.sub || undefined}>{headSub(d?.sub, selPage)}</span>
        </div>
        {current && d && <span key={JSON.stringify([selPage, selectionKey, generation])} className="acts">
          <button type="button" className="sg-btn sg-btn--icon" id="selection-duplicate" aria-keyshortcuts="Control+D" title="Duplizieren (Strg+D)" aria-label="Duplizieren" onClick={() => runCommand("mod.copy")}>
            <Copy size={16} />
          </button>
          <button type="button" className="sg-btn sg-btn--icon" id="selection-delete" aria-keyshortcuts="Delete" title="Löschen (Entf)" aria-label="Löschen" onClick={() => runCommand("mod.delete")}>
            <Trash size={16} />
          </button>
        </span>}
      </div>
      {current && !d && <div role="alert">Auswahl geändert oder nicht verfügbar. Bitte erneut auswählen.</div>}
      {current && d && <details id="selection-summary">
        <summary>Objekte und Anschlüsse · Blatt {selPage} · Stand {generation}</summary>
        <ul>{selectionSummary(d, dev?.views?.conns ?? []).map((line, i) => <li key={i}>{line}</li>)}</ul>
      </details>}
      {d && <Sections key={selPage + "/" + selectionKey} d={d} />}
    </div>
  );
}
