// Values and title block mappings share a single draft.

import { Files } from "@phosphor-icons/react";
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
  const [mapping, setMapping] = useState(false);
  const [apply, setApply] = useState(false);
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
  const dirty = d && JSON.stringify(d.attributes) !== JSON.stringify(rows.map((x) => x.a));
  const leave = () => {
    if (busy || (dirty && !window.confirm("Änderungen an den Projektinformationen verwerfen?"))) return;
    closePanel();
  };
  const go = () =>
    run(async () => {
      const r = await proj.dataSet(rows.map((x) => x.a), apply);
      if (!r.ok) return setErr(r.message);
      await afterChange(r);
      setNote(r.message);
      setApply(false);
      await load();
    });
  return (
    <Win
      title="Projektinformationen"
      icon={<Files size={16} />}
      width={840}
      height={440}
      room={180}
      bare
      hint={dirty ? "Ungespeicherte Änderungen" : dataHint(note, d)}
      error={err || bad || d?.warnings.join(" ")}
      onClose={leave}
      footer={
        <>
          <label className="pd-apply">
            <input type="checkbox" disabled={!d || busy} checked={apply} onChange={(ev) => setApply(ev.target.checked)} />
            Schriftfelder aktualisieren
          </label>
          <Btn disabled={busy} onClick={leave}>{dirty ? "Abbrechen" : "Schliessen"}</Btn>
          <Btn primary disabled={busy || !d || !!bad} onClick={() => void go()}>
            {apply ? "Speichern und aktualisieren" : "Speichern"}
          </Btn>
        </>
      }
    >
      {!d ? (
        <Note>Projektinformationen werden geladen …</Note>
      ) : (
        <div className="pd-editor">
          <div className="pd-nav" role="group" aria-label="Projektinformationen">
            <button type="button" aria-pressed={!mapping} onClick={() => setMapping(false)}>Stammdaten</button>
            <button type="button" aria-pressed={mapping} onClick={() => setMapping(true)}>Attribute und Schriftfelder</button>
          </div>
          <fieldset disabled={busy} key={mapping ? "mapping" : "data"}>
            {mapping ? (
              <>
                <AttrTable
                  rows={rows}
                  fields={d.fields}
                  headers={d.is_project ? d.header_names : []}
                  onChange={(i, a) => setRows(replaceAt(rows, i, { ...rows[i], a }))}
                  onRemove={(i) => setRows(removeAt(rows, i))}
                />
                <div className="pd-add">
                  <Btn onClick={() => setRows([...rows, { a: newAttribute(), text: "" }])}>Attribut hinzufügen</Btn>
                </div>
                {!d.is_project && <Note>Der Projektkopf ist für Einzelblätter nicht verfügbar.</Note>}
              </>
            ) : rows.length ? (
              <div className="pd-values">
                {rows.map(({ a, text }, i) => (
                  <label key={i}>
                    <span>{a.label || "Ohne Bezeichnung"}</span>
                    <input
                      className="sg-input"
                      value={a.value}
                      onChange={(ev) => setRows(replaceAt(rows, i, { a: { ...a, value: ev.target.value }, text }))}
                    />
                  </label>
                ))}
              </div>
            ) : (
              <div className="pd-add">
                <Btn onClick={() => setMapping(true)}>Erstes Attribut einrichten</Btn>
              </div>
            )}
          </fieldset>
        </div>
      )}
    </Win>
  );
}
