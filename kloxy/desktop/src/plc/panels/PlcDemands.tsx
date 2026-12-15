import { useMemo, useState } from "react";
import type { DemandView } from "../ipc";
import { autoArg, filterDemands, openDemands } from "../plcLogic";
import { startDrag } from "../drag";
import { run, usePlc } from "../store";
import { onDrop } from "./plcActions";
import { Note } from "./PlcNote";
import { useOverview } from "./useOverview";

export function PlcDemands() {
  const ov = useOverview();
  const sel = usePlc((s) => s.sel);
  const [q, setQ] = useState("");
  const [onlyOpen, setOnlyOpen] = useState(true);
  const [free, setFree] = useState("");
  const rows = useMemo(() => filterDemands(ov?.demands ?? [], q, onlyOpen), [ov, q, onlyOpen]);
  if (!ov) return <Note />;
  const station = ov.stations.find((s) => s.id === sel);
  const open = openDemands(ov.demands);
  return (
    <>
      <div className="plc-bar">
        <input className="sg-input" style={{ width: 220 }} placeholder="Filtern …" aria-label="Datenpunkte filtern" value={q} onChange={(e) => setQ(e.target.value)} />
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={onlyOpen} onChange={(e) => setOnlyOpen(e.target.checked)} /> nur ohne Kanal
        </label>
        <span className="grow sg-muted">
          {open} von {ov.demands.length} ohne Kanal
        </span>
        <label className="sg-muted" htmlFor="plc-free">
          Frei je Karte
        </label>
        <input id="plc-free" className="sg-input sg-mono" style={{ width: 48 }} inputMode="numeric" title="Kanäle, die auf jeder Karte frei bleiben; leer: wie in den Einstellungen (Automation)" value={free} onChange={(e) => setFree(e.target.value.replace(/\D/g, ""))} />
        <button type="button" className="sg-btn sg-btn--primary" disabled={!station || open === 0} onClick={() => station && void run("plc.auto", autoArg(station.id, free))}>
          Automatisch belegen{station ? ` (${station.tag})` : ""}
        </button>
      </div>
      {ov.demands.length === 0 ? (
        <div className="sg-muted" style={{ padding: 12, lineHeight: "18px" }}>
          Das Anlagenmodell hat keine Datenpunkte. Aggregate im Prinzipschema oder aus dem Katalog anlegen; ihre Datenpunkte erscheinen hier und lassen sich auf Kanäle ziehen.
        </div>
      ) : (
        <table className="sg-table plc-table">
          <thead>
            <tr>
              <th>Datenpunkt</th>
              <th>Gerät</th>
              <th style={{ width: 44 }}>Klasse</th>
              <th style={{ width: 80 }}>Signal</th>
              <th>Text</th>
              <th>Kanal</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((d: DemandView) => (
              <tr key={d.dp}>
                <td className="mono drag" title="Auf einen Kanal im Reiter „Steuerung“ ziehen" onPointerDown={(e) => startDrag(e, { kind: "dp", dp: d.dp, cls: d.class, label: `${d.dp} ${d.class}` }, onDrop)}>
                  {d.dp}
                </td>
                <td className="mono sg-muted">{d.device}</td>
                <td className="mono">{d.class}</td>
                <td className="sg-muted">{d.signal ?? "–"}</td>
                <td>{d.text}</td>
                <td className="mono sg-muted">{d.placed ?? "offen"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <Note />
    </>
  );
}
