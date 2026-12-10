// Window "Übersetzen": replace the fixed texts of the sheets with a translation table, or export what is missing.

import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { core } from "../../ipc";
import { useUi } from "../../state";
import { closePanel } from "../../shell/panels/index";
import { Row } from "../PageDialogs";
import { proj, type TransAction, type TransOut, type TransTable } from "../ipc";
import { fileLabel, missingCsvName, needsTarget, tableLabel, TRANS_ACTIONS, translatedPdfName } from "../projectLogic";
import { afterChange, Btn, Note, useAction, Win } from "../projectUi";

export function TranslatePanel() {
  const [tables, setTables] = useState<TransTable[] | null>(null);
  const [which, setWhich] = useState("");
  const [custom, setCustom] = useState("");
  const [action, setAction] = useState<TransAction>("ersetzen");
  const [res, setRes] = useState<TransOut | null>(null);
  const docOpen = useUi((s) => !!s.docName);
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const t = await proj.translationTables();
      setTables(t);
      setWhich(t[0]?.path ?? "");
    });
  }, []);
  const cur = tables?.find((t) => t.path === which);
  const pickFile = () =>
    run(async () => {
      const f = await open({ multiple: false, title: "Übersetzungstabelle wählen (Texte_xx.txt)", filters: [{ name: "Übersetzungstabelle", extensions: ["txt"] }] });
      if (!f || Array.isArray(f)) return;
      setCustom(f);
      setWhich(f);
    });
  const go = () =>
    run(async () => {
      let target: string | undefined;
      const tag = cur?.id ?? "xx";
      if (action === "fehlend") {
        const f = await save({ title: "Fehlende Texte als CSV speichern", defaultPath: missingCsvName(tag), filters: [{ name: "CSV", extensions: ["csv"] }] });
        if (!f) return;
        target = f;
      } else if (action === "pdf") {
        const base = await core.outputName(0, "pdf");
        const f = await save({ title: "PDF mit übersetzten Texten speichern", defaultPath: translatedPdfName(base, tag), filters: [{ name: "PDF", extensions: ["pdf"] }] });
        if (!f) return;
        target = f;
      }
      setRes(null);
      const r = await proj.translate(which, action, target);
      setRes(r);
      await afterChange(r);
    });
  const a = TRANS_ACTIONS.find((x) => x.id === action)!;
  return (
    <Win
      title="Übersetzen"
      width={560}
      height={400}
      hint={a.hint}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !which || !docOpen} onClick={() => void go()} title={docOpen ? undefined : "Kein Schema geöffnet"}>{needsTarget(action) ? "Speichern unter …" : "Ausführen"}</Btn>
        </>
      }
    >
      {tables === null ? (
        <Note>Tabellen werden gesucht …</Note>
      ) : (
        <>
          <Row label="Sprache">
            <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
              <select className="sg-input" value={which} aria-label="Sprache" onChange={(e) => setWhich(e.target.value)}>
                {tables.length === 0 && !custom && <option value="">Keine Tabelle gefunden</option>}
                {tables.map((t) => (
                  <option key={t.path} value={t.path}>{tableLabel(t)}</option>
                ))}
                {custom && !tables.some((t) => t.path === custom) && <option value={custom}>{fileLabel(custom)}</option>}
              </select>
              <Btn onClick={() => void pickFile()}>Datei …</Btn>
            </div>
          </Row>
          <Row label="Aktion">
            <select className="sg-input" value={action} aria-label="Aktion" onChange={(e) => setAction(e.target.value as TransAction)}>
              {TRANS_ACTIONS.map((x) => (
                <option key={x.id} value={x.id}>{x.label}</option>
              ))}
            </select>
          </Row>
          {tables.length === 0 && <Note>Tabellen heissen Texte_xx.txt und liegen im Firmenordner oder neben der Symbolbibliothek.</Note>}
          {res && (
            <div style={{ padding: "4px var(--form-pad)", display: "grid", gap: 4, userSelect: "text" }}>
              <b>{res.message}</b>
              {(res.replaced > 0 || res.unknown > 0) && action !== "fehlend" && <span className="sg-muted">Ersetzt: {res.replaced}, Unbekannt: {res.unknown}</span>}
              {res.unknown_sample.length > 0 && <span className="sg-muted">Unbekannt, z. B. {res.unknown_sample.join(", ")}</span>}
              {action === "fehlend" && res.missing.length > 0 && (
                <div className="sg-mono" style={{ maxHeight: 140, overflow: "auto", border: "1px solid var(--line)", padding: "4px 8px" }}>
                  {res.missing.slice(0, 200).map((m, i) => (
                    <div key={i}>{m}</div>
                  ))}
                  {res.missing.length > 200 && <div className="sg-muted">… und {res.missing.length - 200} weitere (in der CSV)</div>}
                </div>
              )}
            </div>
          )}
        </>
      )}
    </Win>
  );
}
