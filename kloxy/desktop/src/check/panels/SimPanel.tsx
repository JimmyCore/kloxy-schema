import { useEffect, useState } from "react";
import { areaCheck, setArea, simOperate, simReset, simTimerElapsed, toggleSim } from "../../commands/check";
import { check, type SimDevice, type SimTimer } from "../ipc";
import { useCheckUi } from "../../sheet";
import { simDeviceTitle, simHint, simKindLabel } from "../checkLogic";
import { useUi } from "../../state";
import { closePanel } from "../../shell/panels/index";
import { Btn } from "../../project/projectUi";

export function SimPanel() {
  const on = useCheckUi((s) => s.simOn);
  const sim = useCheckUi((s) => s.sim);
  const area = useCheckUi((s) => s.area);
  const log = useCheckUi((s) => s.log);
  const page = useUi((s) => s.page);
  const [devs, setDevs] = useState<SimDevice[]>([]);
  const [timers, setTimers] = useState<SimTimer[]>([]);
  const showPage = area?.page ?? page;
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (e.key === "Escape") closePanel();
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, []);
  useEffect(() => {
    if (!on || !showPage) {
      setDevs([]);
      setTimers([]);
      return;
    }
    let alive = true;
    void Promise.all([check.simDevices(showPage, area?.rect), check.simTimers()])
      .then(([d, t]) => {
        if (!alive) return;
        setDevs(d);
        setTimers(t);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [on, sim, showPage, area]);
  const f = sim?.focus;
  return (
    <div className="sg-pop" role="dialog" aria-label="Schema einschalten" style={{ position: "fixed", top: "calc(var(--h-title) + var(--h-rtabs) + 8px)", right: 16, width: 400, padding: 0, zIndex: 50, display: "flex", flexDirection: "column" }}>
      <div className="sg-ins-head" style={{ justifyContent: "space-between" }}>
        <b>{area ? "Bereich prüfen" : "Schema einschalten"}</b>
        <button type="button" className="sg-btn sg-btn--icon" title="Schliessen (Esc): das Schema bleibt eingeschaltet" aria-label="Schliessen" onClick={closePanel}>×</button>
      </div>
      <div style={{ display: "flex", gap: 8, padding: "8px var(--form-pad)", flexWrap: "wrap" }}>
        <Btn primary={!on} onClick={() => void toggleSim()}>{on ? "Ausschalten" : "Einschalten"}</Btn>
        <Btn disabled={!on} onClick={() => void simReset()} title="Alle Taster los, Sicherungen ein, keine erzwungenen Kontakte">Ausgangszustand</Btn>
        <Btn onClick={() => void areaCheck()} title="Den im Blatt markierten Bereich (z. B. eine Spulenschaltung) betrachten">Auswahl als Bereich</Btn>
        {area && <Btn onClick={() => setArea(null)}>Ganzes Blatt</Btn>}
      </div>
      <div className="sg-muted" style={{ padding: "0 var(--form-pad) 8px", lineHeight: "16px", minHeight: 34 }}>
        {simHint(on, f)}
        {on && sim && !sim.stable && <div style={{ color: "var(--danger)" }}>Die Schaltung schwingt: kein stabiler Zustand.</div>}
      </div>
      {on && (
        <>
          <div className="sg-group"><span>{`Geräte, Blatt ${showPage}${area ? ", Bereich" : ""}`}</span><span>{devs.length}</span></div>
          <div style={{ maxHeight: 220, overflow: "auto" }}>
            {devs.length === 0 && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>Keine Spulen, Lasten oder bedienbaren Geräte{area ? " im Bereich" : " auf diesem Blatt"}.</div>}
            {devs.map((d) => (
              <button
                key={`${d.sym}-${d.state}`}
                type="button"
                className="sg-dev"
                title={simDeviceTitle(d.kind)}
                onClick={(e) => void simOperate(d.sym, d.page, e.altKey)}
              >
                <span className="sg-mono">{d.tag}</span>
                <span className={d.active ? "is-on" : undefined}>{d.state}</span>
                <span className="sg-muted">{simKindLabel(d.kind)}</span>
              </button>
            ))}
          </div>
          {timers.length > 0 && (
            <>
              <div className="sg-group"><span>Zeitrelais</span><span>{timers.length}</span></div>
              {timers.map((t) => (
                <div key={t.sym} className="sg-row">
                  <span className="sg-mono">{t.tag}</span>
                  <span className="sg-muted">{t.kind === "an" ? "anzugsverzögert" : "abfallverzögert"}</span>
                  <span className="end">
                    <span>{t.phase}</span>
                    {t.waiting && <Btn onClick={() => void simTimerElapsed(t.sym)}>Zeit abgelaufen</Btn>}
                  </span>
                </div>
              ))}
            </>
          )}
          <div className="sg-group"><span>Ablauf</span><span>{log.length}</span></div>
          <div style={{ height: 84, overflow: "auto", padding: "0 var(--form-pad) 8px", userSelect: "text" }}>
            {log.length === 0 && <span className="sg-muted">Noch nichts geschaltet.</span>}
            {log.map((l, i) => (
              <div key={i}>{`${i + 1}. ${l}`}</div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
