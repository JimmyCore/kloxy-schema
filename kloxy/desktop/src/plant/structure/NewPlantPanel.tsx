// Window "Neue Anlage": plant, place, first sheet and one title per sheet; the core makes the sheets.

import { useEffect, useState } from "react";
import { Row } from "../../project/PageDialogs";
import { Btn, Note, RowAuto, Section, useAction, Win } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { structure, type StructureInfo } from "../ipc_structure";
import { newPlantReady, parseCount, plantForTrade, sheetCountNote, titleRows } from "../structureLogic";
import { applyOut, Plants, selectField } from "./common";

export function NewPlantPanel() {
  const [info, setInfo] = useState<StructureInfo | null>(null);
  const [trade, setTrade] = useState(0);
  const [anl, setAnl] = useState("");
  const [name, setName] = useState("");
  const [ort, setOrt] = useState("");
  const [first, setFirst] = useState("");
  const [titles, setTitles] = useState("");
  const [form, setForm] = useState("");
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const x = await structure.info();
      setInfo(x);
      setAnl(x.suggest_anl);
      setFirst(String(x.suggest_first));
      setTitles(x.trades[0]?.sheets.join("\n") ?? "");
      setForm(x.default_form || x.forms[0]?.path || "");
    });
  }, []);
  const pickTrade = (i: number) => {
    if (!info) return;
    setTrade(i);
    const t = info.trades[i];
    setTitles(t.sheets.join("\n"));
    // the first letter follows the trade while the designation is short
    setAnl(plantForTrade(anl, t.letter));
  };
  const rows = titleRows(titles);
  const firstN = parseCount(first);
  const ok = newPlantReady({ anl, first: firstN, rows, form, isProject: !!info?.is_project });
  const go = () =>
    run(async () => {
      const o = await structure.plantNew({ anl, ort, name, first: firstN, titles: rows, form });
      applyOut(o, o.pages[0] ?? 0);
      closePanel();
    });
  return (
    <Win
      title="Neue Anlage"
      width={560}
      hint="Geräte auf diesen Blättern erhalten =Anlage +Ort."
      error={err || (info && !info.is_project ? "Anlagen gibt es nur in Projekten (.ewf), nicht im Einzelblatt." : "")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !ok} onClick={() => void go()}>Anlegen</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Section>Anlage</Section>
          <Row label="Gewerk">{selectField(String(trade), (v) => pickTrade(parseInt(v, 10)), info.trades.map((t, i) => ({ value: String(i), label: `${t.letter} – ${t.name}` })), "Gewerk")}</Row>
          <Row label="Anlage (=)"><input className="sg-input sg-mono" autoFocus value={anl} placeholder="z. B. H12" onChange={(e) => setAnl(e.target.value)} aria-label="Anlage" /></Row>
          <Row label="Bezeichnung"><input className="sg-input" value={name} placeholder="z. B. Heizgruppe Nord" onChange={(e) => setName(e.target.value)} aria-label="Bezeichnung" /></Row>
          <Row label="Ort (+)"><input className="sg-input sg-mono" value={ort} placeholder="z. B. SGK01" onChange={(e) => setOrt(e.target.value)} aria-label="Ort" /></Row>
          <Section>Blätter</Section>
          <Row label="Erstes Blatt"><input className="sg-input sg-mono" value={first} onChange={(e) => setFirst(e.target.value)} aria-label="Erstes Blatt" /></Row>
          <RowAuto label="Titel">
            <textarea className="sg-input" style={{ height: 112, padding: "4px 6px", resize: "none", display: "block", font: "inherit" }} value={titles} onChange={(e) => setTitles(e.target.value)} aria-label="Titel der Blätter" spellCheck={false} />
          </RowAuto>
          <Note under>{sheetCountNote(rows.length)}</Note>
          <Row label="Formular">{selectField(form, setForm, info.forms.map((f) => ({ value: f.path, label: f.name })), "Formular")}</Row>
          <Plants info={info} />
        </>
      )}
    </Win>
  );
}
