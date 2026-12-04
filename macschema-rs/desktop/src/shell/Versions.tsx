// Reiter „Versionen“: der Revisionsbaum des Schemas wie bei Git (Kern: `mscore::versions`). Unten im Programm, wie der
// Git-Verlauf in JetBrains: links der Baum mit Spuren, daneben Text, Urheber, geänderte Blätter, Zeit, Kennung.
// Eine Version entsteht beim Festhalten, beim Übernehmen oder Verwerfen eines KI-Vorschlags und bei jeder Freigabe.
// Zurückholen setzt das Schema auf die gewählte Version; wer dann weiterarbeitet, beginnt einen Zweig.

import { useCallback, useEffect, useState } from "react";
import { proj, type VerInfo, type VerRow } from "../ipc_project";
import { useUi, view } from "../state";
import { afterChange } from "./panels/projectUi";
import "./versions.css";

const ROW = 26;
const LANE = 14;
const X0 = 10;
const lx = (l: number) => X0 + l * LANE;

/** Ein Ausschnitt des Baums für eine Zeile: durchlaufende Spuren, einmündende Zweige, der Punkt. */
function Graph({ r, lanes }: { r: VerRow; lanes: number }) {
  const w = X0 * 2 + Math.max(0, lanes - 1) * LANE;
  const cy = ROW / 2;
  const x = lx(r.lane);
  const gone = r.kind === "verworfen";
  return (
    <svg className="vt-graph" width={w} height={ROW} viewBox={`0 0 ${w} ${ROW}`} aria-hidden="true">
      {r.through.map((l) => <line key={`t${l}`} x1={lx(l)} y1={0} x2={lx(l)} y2={ROW} />)}
      {r.joins.map((l) => <path key={`j${l}`} d={`M${lx(l)} 0 C${lx(l)} ${cy * 0.9} ${x} ${cy * 0.4} ${x} ${cy}`} />)}
      {r.up && <line x1={x} y1={0} x2={x} y2={cy} />}
      {r.down && <line x1={x} y1={cy} x2={x} y2={ROW} className={gone ? "is-gone" : undefined} />}
      {r.head && <rect className="vt-head" x={x - 6.5} y={cy - 6.5} width={13} height={13} />}
      <rect className={`vt-node${r.ai ? " is-ai" : ""}${gone ? " is-gone" : ""}`} x={x - 3.5} y={cy - 3.5} width={7} height={7} />
    </svg>
  );
}

const pad = (n: number) => String(n).padStart(2, "0");
function when(sec: number) {
  const d = new Date(sec * 1000);
  const now = new Date();
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  return d.toDateString() === now.toDateString() ? time : `${pad(d.getDate())}.${pad(d.getMonth() + 1)}. ${time}`;
}

function sheets(r: VerRow) {
  if (!r.pages.length) return r.project ? "Projekt" : "–";
  const s = r.pages.slice(0, 4).join(", ");
  return r.pages.length > 4 ? `${s} …` : s;
}

export function VersionsTab() {
  const [info, setInfo] = useState<VerInfo | null>(null);
  const [sel, setSel] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  // neu lesen, wenn sich am Schema etwas tut (Speichern, Rückgängig, KI)
  const dirty = useUi((s) => s.dirty);
  const undo = useUi((s) => s.canUndo);
  const aiKey = useUi((s) => (s.ai ? s.ai.tasks.map((t) => `${t.id}:${t.status}`).join(",") + (s.ai.proposal ? "p" : "") : ""));

  const load = useCallback(() => {
    proj.versions().then(setInfo).catch((e) => setErr(String(e)));
  }, []);
  useEffect(load, [load, dirty, undo, aiKey]);

  const act = async (f: () => ReturnType<typeof proj.verSave>) => {
    setBusy(true);
    setErr("");
    try {
      const r = await f();
      setInfo(r.info);
      await afterChange(r);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  if (!info) return <div className="sg-muted" style={{ padding: 12 }}>{err || "…"}</div>;
  if (!info.available) return <div className="sg-muted" style={{ padding: 12 }}>{info.message}</div>;
  const chosen = info.rows.find((r) => r.id === sel) ?? null;
  const save = () => void act(() => proj.verSave(text)).then(() => setText(""));
  const back = () => chosen && void act(() => proj.verRestore(chosen.id));
  const jump = () => { if (chosen?.pages.length) view.sheet?.scrollToPage(chosen.pages[0]); };

  return (
    <div className="ls vt">
      <div className="ls-bar">
        <input className="sg-input vt-text" value={text} placeholder="Was hat sich geändert?" aria-label="Text der Version" onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") save(); }} />
        <button type="button" className="sg-btn" disabled={busy} onClick={save} title="Den Stand als Version festhalten (speichert das Schema)">Festhalten</button>
        <span className="ls-sep" />
        <button type="button" className="sg-btn" disabled={busy || !chosen || (chosen.head && !info.dirty)} onClick={back} title="Das Schema auf diese Version setzen. Ungesichertes wird vorher festgehalten.">Zurückholen</button>
        <button type="button" className="sg-btn" disabled={!chosen?.pages.length} onClick={jump} title="Das erste geänderte Blatt zeigen">Blatt zeigen</button>
        <span className="sg-muted ls-err" title={err}>{err}</span>
        {info.dirty && <span className="vt-dirty">nicht festgehalten</span>}
      </div>
      <div className="ls-body">
        {info.rows.length === 0 ? (
          <div className="sg-muted" style={{ padding: 12 }}>Noch keine Version.</div>
        ) : (
          <table className="sg-table ls-table vt-table" aria-label="Versionen">
            <thead>
              <tr>
                <th style={{ width: X0 * 2 + Math.max(0, info.lanes - 1) * LANE + 16 }} aria-label="Baum" />
                <th>Version</th>
                <th style={{ width: 150 }}>Von</th>
                <th style={{ width: 110 }}>Blätter</th>
                <th style={{ width: 96, textAlign: "right" }}>Zeit</th>
                <th style={{ width: 74 }}>Kennung</th>
              </tr>
            </thead>
            <tbody>
              {info.rows.map((r) => (
                <tr key={r.id} aria-selected={r.id === sel} className={`${r.id === sel ? "is-selected" : ""}${r.kind === "verworfen" ? " is-gone" : ""}`} onClick={() => setSel(r.id)} onDoubleClick={() => { setSel(r.id); }}>
                  <td className="vt-g"><Graph r={r} lanes={info.lanes} /></td>
                  <td className="vt-msg">
                    {r.head && <span className="vt-tag is-head">aktuell</span>}
                    {r.tag && <span className="vt-tag">Index {r.tag}</span>}
                    <span>{r.message}</span>
                    {r.kind === "verworfen" && <span className="sg-muted"> (verworfen)</span>}
                  </td>
                  <td>{r.ai ? <><span className="vt-ki">KI</span> {r.author}</> : r.author}</td>
                  <td className="mono">{sheets(r)}</td>
                  <td className="mono" style={{ textAlign: "right" }}>{when(r.time)}</td>
                  <td className="mono sg-muted">{r.id.slice(0, 7)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
