import { useCallback, useEffect, useState } from "react";
import { plant, type ReconFinding } from "../ipc_plant";
import { reconCounts } from "../ioLogic";
import { goPage, msg, run } from "./ioCommands";
import { Status, Win } from "./IoWin";

export function ReconcilePanel() {
  const [list, setList] = useState<ReconFinding[] | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const load = useCallback(async () => {
    try {
      setList(await plant.findings());
    } catch (e) {
      setError(msg(e));
    }
  }, []);
  useEffect(() => void load(), [load]);
  const act = async (arg: string) => {
    setBusy(true);
    try {
      const r = await run("pr.reconcile", arg);
      setError(r.ok ? "" : r.message);
      setMessage(r.ok ? r.message : "");
      await load();
    } finally {
      setBusy(false);
    }
  };
  const counts = list ? reconCounts(list) : null;
  return (
    <Win
      title="Abgleich Prinzip ↔ Stromlauf ↔ Katalog"
      width={780}
      footer={
        <>
          <span className="sg-muted" style={{ marginRight: "auto" }}>{counts ? `${counts.warn} Warnungen, ${counts.notes} Hinweise` : "Prüft …"}</span>
          <button type="button" className="sg-btn sg-btn--secondary" disabled={busy} onClick={() => void load()}>Neu prüfen</button>
          <button type="button" className="sg-btn sg-btn--secondary" disabled={busy} title="Alle Spaltentitel, die das Modell nicht kennt, ins Modell übernehmen" onClick={() => void act("aktion=alle_uebernehmen")}>Alle Titel übernehmen</button>
        </>
      }
    >
      <div style={{ minHeight: 240 }}>
        {list && list.length === 0 && <div className="sg-muted" style={{ padding: "12px var(--form-pad)" }}>Modell, Katalog und Schema stimmen überein.</div>}
        {list?.map((f, i) => (
          <div key={`${f.tag}${f.kind}${i}`} style={{ padding: "8px var(--form-pad)", borderBottom: "1px solid var(--line)" }}>
            <div style={{ display: "flex", gap: 8, alignItems: "baseline" }}>
              <b className="sg-mono">{f.tag}</b>
              <span style={{ fontWeight: f.severity === "warnung" ? 600 : 400 }}>{f.kind}</span>
              <span className="sg-muted">{f.severity === "warnung" ? "Warnung" : "Hinweis"}, Anlage {f.anl}</span>
              <span style={{ marginLeft: "auto", display: "flex", gap: 6 }}>
                {f.pages.map((p) => (
                  <button key={p} type="button" className="sg-btn sg-btn--secondary" title={`Zu Blatt ${p}`} onClick={() => goPage(p)}>Blatt {p}</button>
                ))}
              </span>
            </div>
            <div style={{ userSelect: "text", margin: "2px 0 6px" }}>{f.text}</div>
            {f.actions.length > 0 && (
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                {f.actions.map((a) => (
                  <button key={a.arg} type="button" className={`sg-btn ${a.primary ? "sg-btn--primary" : "sg-btn--secondary"}`} disabled={busy} onClick={() => void act(a.arg)}>{a.label}</button>
                ))}
              </div>
            )}
          </div>
        ))}
      </div>
      <Status message={message} error={error} />
    </Win>
  );
}
