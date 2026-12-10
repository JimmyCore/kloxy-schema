// Use: search a card, click a hit = it is plugged in (a click into the sheet draws it). Select a channel box in the sheet,
// click a channel = assigned. No explaining text in the tab: the state shows on the rows (position, free, selected).

import { ArrowsClockwise, Square, Warning, WarningOctagon } from "@phosphor-icons/react";
import { useEffect } from "react";
import { useUi } from "../../state";
import { takeGoto } from "../../commands/edit";
import { refresh, run } from "../store";
import { CardSearch } from "./CardSearch";
import { Note } from "./PlcNote";
import { Station } from "./Station";
import { useOverview } from "./useOverview";

export function PlcStations() {
  const ov = useOverview();
  // selection in the sheet changed (the message changes with every click): read the selected PLC symbol again
  const selection = useUi((s) => s.selection);
  const selPage = useUi((s) => s.selectionPage);
  const message = useUi((s) => s.message);
  useEffect(() => void refresh(), [selection, selPage, message]);
  if (!ov) return <Note />;
  const box = ov.selected?.role === "kanal" ? ov.selected : null;
  const go = async (sym: number) => {
    if (await run("plc.select", `sym=${sym}`)) await takeGoto();
  };
  return (
    <>
      <CardSearch ov={ov} />
      {(ov.loose.length > 0 || ov.on_principle.length > 0) && (
        <div className="sps-chips">
          {ov.loose.map((b) => (
            <button key={b.sym} type="button" className="sps-chip" title="Box ohne Kanal (Rechtsklick: Kanal)" onClick={() => void go(b.sym)}>
              <Square size={12} /> /{b.lage}
            </button>
          ))}
          {ov.on_principle.map((p) => (
            <span key={p} className="sps-chip is-warn" title="Prinzipschema: SPS-Symbole hier sind keine Geräte">
              <Warning size={12} /> {p}
            </span>
          ))}
        </div>
      )}
      {ov.stations.map((st) => (
        <Station key={st.id} st={st} box={box} />
      ))}
      <div className="sps-foot">
        <span className="sps-ell">
          {ov.errors > 0 && (
            <span title={`${ov.errors} Fehler`}>
              <WarningOctagon size={14} className="plc-icon-err" /> {ov.errors}
            </span>
          )}
          {ov.warnings > 0 && (
            <span title={`${ov.warnings} Warnungen`}>
              {" "}
              <Warning size={14} className="plc-icon" /> {ov.warnings}
            </span>
          )}
        </span>
        <button type="button" className="sg-btn sg-btn--icon" aria-label="SPS-Symbole nachführen" title="Nachführen" onClick={() => void run("plc.refresh", "")}>
          <ArrowsClockwise size={14} />
        </button>
      </div>
      <Note />
    </>
  );
}
