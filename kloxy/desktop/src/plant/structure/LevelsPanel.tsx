// Window "Kennzeichnung: Anlage und Ort": names and parent levels (== and ++) of the plants and places.

import { useEffect, useMemo, useState } from "react";
import { Btn, Note, Section, useAction, Win } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { structure, type LevelsInfo } from "../ipc_structure";
import { levelsExample, withPlaceParent, withPlantFunction, withPlantName } from "../structureLogic";

export function LevelsPanel() {
  const [lv, setLv] = useState<LevelsInfo | null>(null);
  const [note, setNote] = useState("");
  const { err, busy, run } = useAction();
  const load = async () => setLv(await structure.levels());
  useEffect(() => {
    void run(load);
  }, []);
  const set = (f: (x: LevelsInfo) => LevelsInfo) => setLv((x) => (x ? f(x) : x));
  const go = () =>
    run(async () => {
      if (!lv) return;
      setNote(await structure.levelsSet(lv.plants, lv.places));
      await load();
    });
  const example = useMemo(() => levelsExample(lv), [lv]);
  return (
    <Win
      title="Kennzeichnung: Anlage und Ort"
      width={640}
      height={400}
      hint={note || "Im Schema: =Anlage und +Ort. Übergeordnete Ebenen (==Funktion, ++Ort) stehen im Projekt und in den Listen."}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !lv} onClick={() => void go()}>Speichern</Btn>
        </>
      }
    >
      {!lv ? (
        <Note>Wird geladen …</Note>
      ) : lv.plants.length === 0 && lv.places.length === 0 ? (
        <Note>Noch keine Anlage und kein Ort.</Note>
      ) : (
        <>
          <Section>Anlagen</Section>
          <table className="sg-table" style={{ tableLayout: "fixed" }}>
            <colgroup><col style={{ width: 110 }} /><col /><col style={{ width: 190 }} /></colgroup>
            <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Anlage (=)</th><th>Bezeichnung</th><th style={{ paddingRight: "var(--form-pad)" }}>Übergeordnete Funktion (==)</th></tr></thead>
            <tbody>
              {lv.plants.map((p, i) => (
                <tr key={p.anl}>
                  <td className="sg-mono" style={{ paddingLeft: "var(--form-pad)" }}>={p.anl}</td>
                  <td><input className="sg-input" value={p.name} aria-label={`Bezeichnung ${p.anl}`} onChange={(e) => set((x) => withPlantName(x, i, e.target.value))} /></td>
                  <td style={{ paddingRight: "var(--form-pad)" }}><input className="sg-input sg-mono" value={p.function} placeholder="z. B. 0100" aria-label={`Funktion ${p.anl}`} onChange={(e) => set((x) => withPlantFunction(x, i, e.target.value))} /></td>
                </tr>
              ))}
            </tbody>
          </table>
          {lv.places.length > 0 && (
            <>
              <Section>Orte</Section>
              <table className="sg-table" style={{ tableLayout: "fixed" }}>
                <colgroup><col style={{ width: 110 }} /><col /></colgroup>
                <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Ort (+)</th><th style={{ paddingRight: "var(--form-pad)" }}>Übergeordneter Ort (++)</th></tr></thead>
                <tbody>
                  {lv.places.map((o, i) => (
                    <tr key={o.ort}>
                      <td className="sg-mono" style={{ paddingLeft: "var(--form-pad)" }}>+{o.ort}</td>
                      <td style={{ paddingRight: "var(--form-pad)" }}><input className="sg-input sg-mono" value={o.parent} placeholder="z. B. B1.E2" aria-label={`Übergeordneter Ort ${o.ort}`} onChange={(e) => set((x) => withPlaceParent(x, i, e.target.value))} /></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}
          {example && (
            <>
              <Section>Beispiel</Section>
              <div className="sg-mono" style={{ padding: "0 var(--form-pad)", userSelect: "text" }}>{example}</div>
            </>
          )}
        </>
      )}
    </Win>
  );
}
