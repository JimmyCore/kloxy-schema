import { useState } from "react";
import { openForFinding, stationTag, visibleFindings } from "../plcLogic";
import { plcStore, run } from "../store";
import { Note } from "./PlcNote";
import { SevIcon } from "./SevIcon";
import { useOverview } from "./useOverview";

export function PlcFindings() {
  const ov = useOverview();
  const [hints, setHints] = useState(false);
  if (!ov) return <Note />;
  const list = visibleFindings(ov.findings, hints);
  const tag = (id: number | null) => stationTag(ov.stations, id);
  return (
    <>
      <div className="plc-bar">
        <span className="grow">
          {ov.errors} Fehler, {ov.warnings} Warnungen
        </span>
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={hints} onChange={(e) => setHints(e.target.checked)} /> Hinweise zeigen
        </label>
      </div>
      {list.length === 0 ? (
        <div className="sg-muted" style={{ padding: 12 }}>Keine Befunde.</div>
      ) : (
        <table className="sg-table">
          <thead>
            <tr>
              <th style={{ width: 28 }} />
              <th style={{ width: 60 }}>Code</th>
              <th style={{ width: 60 }}>Station</th>
              <th>Befund</th>
              <th style={{ width: 200 }}>Quelle</th>
              <th style={{ width: 150 }} />
            </tr>
          </thead>
          <tbody>
            {list.map((f, i) => (
              <tr
                key={i}
                style={{ cursor: f.station != null ? "pointer" : "default" }}
                onClick={() => {
                  if (f.station == null) return;
                  plcStore.set({ sel: f.station, open: openForFinding(plcStore.get().open, f) });
                }}
              >
                <td>
                  <SevIcon s={f.severity} />
                </td>
                <td className="mono sg-muted">{f.code}</td>
                <td className="mono">{tag(f.station)}</td>
                <td style={{ userSelect: "text", whiteSpace: "normal" }}>{f.message}</td>
                <td className="sg-muted">{f.source}</td>
                <td>
                  {f.fix && (
                    <button type="button" className="sg-btn sg-btn--secondary" onClick={(e) => (e.stopPropagation(), void run(f.fix!.command, f.fix!.arg))}>
                      {f.fix.label}
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <Note />
    </>
  );
}
