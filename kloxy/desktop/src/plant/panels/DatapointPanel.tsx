import { useCallback, useEffect, useState } from "react";
import { plant, type DpInfo } from "../ipc_plant";
import { msg, run } from "./ioCommands";
import { Status, Win } from "./IoWin";

export function DatapointPanel() {
  const [info, setInfo] = useState<DpInfo | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const load = useCallback(() => void plant.datapointInfo().then(setInfo).catch((e) => setError(msg(e))), []);
  useEffect(load, [load]);
  const act = async (a: "zeigen" | "ausblenden" | "umschalten") => {
    const r = await run("pr.datapoint", `aktion=${a}`);
    setError(r.ok ? "" : r.message);
    setMessage(r.ok ? r.message : "");
    load();
  };
  return (
    <Win
      title="Datenpunkte am Symbol"
      width={480}
      footer={
        <>
          <button type="button" className="sg-btn sg-btn--secondary" disabled={!info?.symbol || info.shown} onClick={() => void act("zeigen")}>Zeigen</button>
          <button type="button" className="sg-btn sg-btn--secondary" disabled={!info?.symbol || !info.shown} onClick={() => void act("ausblenden")}>Ausblenden</button>
          <button type="button" className="sg-btn sg-btn--primary" disabled={!info?.symbol} onClick={() => void act("umschalten")}>Umschalten</button>
        </>
      }
    >
      <div style={{ padding: "10px var(--form-pad)", lineHeight: "20px", minHeight: 120 }}>
        {!info?.symbol ? (
          <span className="sg-muted">Zuerst ein Symbol im Prinzipschema wählen, dann dieses Fenster öffnen. Die Soll-Datenpunkte kommen aus dem Katalogtyp des Aggregats.</span>
        ) : (
          <>
            <div>Symbol {info.symbol} auf Blatt {info.page}{info.aks ? <>, <span className="sg-mono">{info.aks}</span></> : <span className="sg-muted">, noch keine Beschriftung mit AKS</span>}</div>
            <div className="sg-muted">{info.shown ? "Die Datenpunkte stehen am Symbol." : "Am Symbol stehen keine Datenpunkte."}</div>
            {info.targets.length > 0 && (
              <table className="sg-table" style={{ marginTop: 8 }}>
                <tbody>
                  {info.targets.map(([k, t]) => (
                    <tr key={k}><td className="mono" style={{ width: 56 }}>{k}</td><td>{t}</td></tr>
                  ))}
                </tbody>
              </table>
            )}
          </>
        )}
      </div>
      <Status message={message} error={error} />
    </Win>
  );
}
