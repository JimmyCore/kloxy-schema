// Window "Projektdaten": attributes of the project and where they go in the title blocks.

import { useEffect, useState } from "react";
import { closePanel } from "../../shell/panels/index";
import { proj, type ProjectData } from "../ipc";
import { dataHint, dataRows, labelsOk, newAttribute, removeAt, replaceAt, type AttrRow } from "../projectLogic";
import { afterChange, Btn, Note, syncPage, useAction, Win } from "../projectUi";
import { AttrTable } from "./AttrTable";

export function ProjectDataPanel() {
  const [d, setD] = useState<ProjectData | null>(null);
  const [rows, setRows] = useState<AttrRow[]>([]);
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();
  const load = async () => {
    await syncPage();
    const x = await proj.data();
    setD(x);
    setRows(dataRows(x));
  };
  useEffect(() => {
    void run(load);
  }, []);
  const bad = labelsOk(rows);
  const go = (apply: boolean) =>
    run(async () => {
      const r = await proj.dataSet(rows.map((x) => x.a), apply);
      if (!r.ok) return setErr(r.message);
      await afterChange(r);
      setNote(r.message);
      await load();
    });
  return (
    <Win
      title="Projektdaten"
      width={760}
      height={380}
      hint={dataHint(note, d)}
      error={err || bad || d?.warnings.join(" ")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn disabled={busy || !d || !!bad} onClick={() => void go(false)} title="Nur im Projekt speichern, das Schema bleibt wie es ist">Speichern</Btn>
          <Btn primary disabled={busy || !d || !!bad} onClick={() => void go(true)} title="Speichern und in die Schriftfelder des Schemas schreiben">Anwenden</Btn>
        </>
      }
    >
      {!d ? (
        <Note>Projektdaten werden geladen …</Note>
      ) : (
        <>
          <AttrTable
            rows={rows}
            fields={d.fields}
            headers={d.is_project ? d.header_names : []}
            onChange={(i, a) => setRows(replaceAt(rows, i, { ...rows[i], a }))}
            onRemove={(i) => setRows(removeAt(rows, i))}
          />
          <div style={{ padding: "0 var(--form-pad)" }}>
            <Btn onClick={() => setRows([...rows, { a: newAttribute(), text: "" }])}>Attribut hinzufügen</Btn>
          </div>
          {!d.is_project && <Note>Einzelblatt: der Projektkopf steht nur in Projekten (.ewf) zur Wahl.</Note>}
        </>
      )}
    </Win>
  );
}
