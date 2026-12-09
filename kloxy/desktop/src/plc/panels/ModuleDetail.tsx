import { useEffect, useState } from "react";
import { plc, type ModuleType } from "../ipc";
import { isSlotted, sourceLine } from "../plcLogic";

export function ModuleDetail({ typ, onInsert }: { typ: string; onInsert?: () => void }) {
  const [m, setM] = useState<ModuleType | null>(null);
  useEffect(() => {
    void plc.module(typ).then(setM);
  }, [typ]);
  if (!m) return null;
  const src = m.source;
  return (
    <div className="plc-detail">
      <h4>
        {m.typ}: {m.title}
      </h4>
      <div className="meta">
        {sourceLine(m)}
        {src.url && (
          <>
            <br />
            <span className="sg-mono" style={{ userSelect: "text", wordBreak: "break-all" }}>
              {src.url}
            </span>
          </>
        )}
      </div>
      {m.connector && <div className="meta">Stecker: {m.connector}</div>}
      {m.incomplete && <div className="meta">Unvollständig: {m.incomplete}</div>}
      {m.terminals.length > 0 && (
        <div className="plc-terms" aria-label="Klemmenbelegung">
          {m.terminals.map((t) => (
            <span key={t.id}>
              <b>{t.id}</b>
              {t.label}
            </span>
          ))}
        </div>
      )}
      {(m.bus_5v != null || m.bus_vplus != null) && (
        <div className="meta">
          Busstrom: {m.bus_5v ?? "?"} mA an +5 V, {m.bus_vplus ?? "?"} mA an V+
        </div>
      )}
      {m.notes.map((n, i) => (
        <div key={i} className="meta">
          {n}
        </div>
      ))}
      {onInsert && isSlotted(m.kind) && (
        <button type="button" className="sg-btn sg-btn--secondary" onClick={onInsert}>
          In gewählte Station stecken
        </button>
      )}
    </div>
  );
}
