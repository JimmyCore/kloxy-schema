// Inspector of the selection (right column). The sections come from the core (`kxcore::inspector::inspect_full`); every
// change is a command with an argument and so one undo step. The header shows kind and name, then come the sections
// that fit the selection (align, device, connections, contact mirror, references, geometry, the core of a conductor,
// text, position, size, appearance). Without a selection one line shows the sheet with the way to its properties. The sections live in
// `./inspector/`.

import { Copy, Trash } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { runCommand } from "../commands/registry";
import { structure, type InspectDetail, type InspectFull } from "../plant/ipc_structure";
import { useUi } from "../state";
import { ArrangeSection } from "./inspector/ArrangeSection";
import { DeviceSections } from "./inspector/DeviceSections";
import { headSub, headTitle } from "./inspector/inspectorLogic";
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
  const message = useUi((s) => s.message);
  const open = useUi((s) => s.pages.length > 0);
  const [info, setInfo] = useState<InspectFull | null>(null);
  useEffect(() => {
    if (sel === 0) {
      setInfo(null);
      return;
    }
    let alive = true;
    void structure
      .inspect()
      .then((i) => alive && setInfo(i))
      .catch(() => alive && setInfo(null));
    return () => {
      alive = false;
    };
  }, [sel, selPage, message]);
  if (!open) return null;
  if (sel === 0) return <SheetBar />;
  const d = info?.detail ?? null;
  const dev = d?.device;
  return (
    <div className="sg-insp">
      <div className="sg-ins-head is-two is-sticky">
        <div className="t">
          <b className={dev ? "sg-mono" : ""} title={d?.title}>{headTitle(d?.title, units)}</b>
          <span className="what" title={d?.sub || undefined}>{headSub(d?.sub, selPage)}</span>
        </div>
        <span className="acts">
          <button type="button" className="sg-btn sg-btn--icon" title="Duplizieren (Strg+D)" aria-label="Duplizieren" onClick={() => runCommand("mod.copy")}>
            <Copy size={16} />
          </button>
          <button type="button" className="sg-btn sg-btn--icon" title="Löschen (Entf)" aria-label="Löschen" onClick={() => runCommand("mod.delete")}>
            <Trash size={16} />
          </button>
        </span>
      </div>
      {d && <Sections d={d} />}
    </div>
  );
}
