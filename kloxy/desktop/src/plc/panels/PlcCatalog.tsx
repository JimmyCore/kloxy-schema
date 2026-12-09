import { useEffect, useState } from "react";
import { plc, type IoClass, type ModuleSummary } from "../ipc";
import { catalogFamily, catalogHits, insertArg, isSlotted } from "../plcLogic";
import { startDrag } from "../drag";
import { run, usePlc } from "../store";
import { ModuleDetail } from "./ModuleDetail";
import { onDrop } from "./plcActions";
import { Note } from "./PlcNote";
import { useOverview } from "./useOverview";

const CLASSES: IoClass[] = ["DI", "DO", "AI", "AO"];

export function PlcCatalog() {
  const ov = useOverview();
  const sel = usePlc((s) => s.sel);
  const station = ov?.stations.find((s) => s.id === sel) ?? null;
  const [q, setQ] = useState("");
  const [cls, setCls] = useState<IoClass | "">("");
  const [fit, setFit] = useState(true);
  const [old, setOld] = useState(false);
  const [hits, setHits] = useState<ModuleSummary[]>([]);
  const [pick, setPick] = useState<string>("");
  const family = catalogFamily(fit, station);
  useEffect(() => {
    const t = setTimeout(() => void plc.catalog({ query: q, family, class: cls || undefined, withOld: old }).then((h) => setHits(catalogHits(h, family))), 80);
    return () => clearTimeout(t);
  }, [q, family, cls, old]);
  const insert = (typ: string) => station && void run("plc.module", insertArg(station.id, typ));
  return (
    <>
      <div className="plc-bar">
        <input className="sg-input plc-full" placeholder="Suchen: 8 ai pt1000, W340, Relais …" aria-label="Module suchen" value={q} onChange={(e) => setQ(e.target.value)} />
        <select className="plc-select" aria-label="Klasse" value={cls} onChange={(e) => setCls(e.target.value as IoClass | "")}>
          <option value="">alle</option>
          {CLASSES.map((c) => (
            <option key={c} value={c}>
              {c}
            </option>
          ))}
        </select>
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={fit} onChange={(e) => setFit(e.target.checked)} /> passend zu {station?.tag ?? "Station"}
        </label>
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={old} onChange={(e) => setOld(e.target.checked)} /> abgekündigte
        </label>
      </div>
      {hits.map((m) => (
        <div
          key={m.typ}
          className={`plc-item${pick === m.typ ? " is-selected" : ""}`}
          role="button"
          title={`${m.title}\n${m.lifecycle}\nQuelle: ${m.source}\nAuf einen freien Steckplatz ziehen, Doppelklick steckt in die gewählte Station`}
          onPointerDown={(e) => isSlotted(m.kind) && startDrag(e, { kind: "module", typ: m.typ, label: m.typ }, onDrop)}
          onClick={() => setPick(pick === m.typ ? "" : m.typ)}
          onDoubleClick={() => isSlotted(m.kind) && insert(m.typ)}
        >
          <span className="typ">{m.typ}</span>
          <span className="label">{m.summary || m.title}</span>
          {m.lifecycle !== "aktiv" && <span className="end">{m.lifecycle}</span>}
          {!m.checked && <span className="plc-draft">Entwurf</span>}
        </div>
      ))}
      {hits.length === 0 && <div className="sg-muted" style={{ padding: 12 }}>Kein Modul gefunden.</div>}
      {pick && <ModuleDetail typ={pick} onInsert={station && !station.rio ? () => insert(pick) : undefined} />}
      <Note />
    </>
  );
}
