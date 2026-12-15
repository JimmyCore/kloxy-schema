// Window "Anlage / Ort ändern": new plant or place for a range of sheets.

import { useEffect, useState } from "react";
import { Row } from "../../project/PageDialogs";
import { Btn, Note, RowAuto, Section, useAction, Win } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { useUi } from "../../state";
import { structure, type StructureInfo } from "../ipc_structure";
import { changePlantReady, groupLabel, groupRange, parseCount } from "../structureLogic";
import { applyOut, Plants, selectField } from "./common";

export function ChangePlantPanel() {
  const cur = useUi((s) => s.page);
  const [info, setInfo] = useState<StructureInfo | null>(null);
  const [from, setFrom] = useState(String(cur || ""));
  const [to, setTo] = useState(String(cur || ""));
  const [doAnl, setDoAnl] = useState(true);
  const [doOrt, setDoOrt] = useState(false);
  const [anl, setAnl] = useState("");
  const [ort, setOrt] = useState("");
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const x = await structure.info();
      setInfo(x);
      if (!cur) {
        setFrom(String(x.first_page));
        setTo(String(x.last_page));
      }
    });
  }, []);
  const f = parseCount(from);
  const t = parseCount(to);
  const ok = changePlantReady(f, t, doAnl, doOrt, !!info?.is_project);
  const go = () =>
    run(async () => {
      const o = await structure.plantChange(f, t, doAnl ? anl : undefined, doOrt ? ort : undefined);
      applyOut(o);
      closePanel();
    });
  return (
    <Win
      title="Anlage / Ort ändern"
      width={520}
      hint="Gerätekennzeichen folgen; leer entfernt den Wert."
      error={err || (info && !info.is_project ? "Anlagen und Orte gibt es nur in einem Schema, nicht im Einzelblatt." : "")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !ok} onClick={() => void go()}>Ändern</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Section>Blätter</Section>
          <Row label="Von Blatt"><input className="sg-input sg-mono" autoFocus value={from} onChange={(e) => setFrom(e.target.value)} aria-label="Von Blatt" /></Row>
          <Row label="Bis Blatt"><input className="sg-input sg-mono" value={to} onChange={(e) => setTo(e.target.value)} aria-label="Bis Blatt" /></Row>
          {info.groups.length > 0 && (
            <RowAuto label="Aus Anlage">
              {selectField(
                "",
                (v) => {
                  const g = info.groups[parseInt(v, 10)];
                  if (!g) return;
                  const range = groupRange(g);
                  setFrom(String(range.from));
                  setTo(String(range.to));
                },
                [{ value: "", label: "Blattbereich übernehmen …" }, ...info.groups.map((g, i) => ({ value: String(i), label: groupLabel(g) }))],
                "Blattbereich aus einer Anlage",
              )}
            </RowAuto>
          )}
          <Section>Neue Werte</Section>
          <label className="sg-check">
            <input type="checkbox" checked={doAnl} onChange={(e) => setDoAnl(e.target.checked)} /> =Anlage ändern
          </label>
          {doAnl && <Row label="=Anlage"><input className="sg-input sg-mono" value={anl} onChange={(e) => setAnl(e.target.value)} aria-label="Neue Anlage" placeholder="z. B. H13" /></Row>}
          <label className="sg-check">
            <input type="checkbox" checked={doOrt} onChange={(e) => setDoOrt(e.target.checked)} /> +Ort ändern
          </label>
          {doOrt && <Row label="+Ort"><input className="sg-input sg-mono" value={ort} onChange={(e) => setOrt(e.target.value)} aria-label="Neuer Ort" placeholder="z. B. SGK02" /></Row>}
          <Plants info={info} />
        </>
      )}
    </Win>
  );
}
