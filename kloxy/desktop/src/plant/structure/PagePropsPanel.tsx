// Window with the properties of one sheet: title, plant, place, index and sheet kind.

import { useEffect, useState } from "react";
import { Row } from "../../project/PageDialogs";
import { Btn, Note, syncPage, useAction, Win } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { useUi } from "../../state";
import { structure, type PageProps, type SheetChoice, type StructOut } from "../ipc_structure";
import { kindNote, pageFormChanged, pageKindChanged, pagePropsHint } from "../structureLogic";
import { applyOut, selectField } from "./common";
import { savePageTemplate } from "./pageActions";

const KINDS: { value: SheetChoice; label: string }[] = [
  { value: "auto", label: "Automatisch" },
  { value: "elektro", label: "Stromlaufplan (Elektro)" },
  { value: "prinzip", label: "Prinzipschema" },
];

export function PagePropsPanel() {
  const dlg = useUi((s) => s.dialogPage);
  const cur = useUi((s) => s.page);
  const num = dlg || cur;
  const [p, setP] = useState<PageProps | null>(null);
  const [title, setTitle] = useState("");
  const [anl, setAnl] = useState("");
  const [ort, setOrt] = useState("");
  const [idx, setIdx] = useState("");
  const [kind, setKind] = useState<SheetChoice>("auto");
  const { err, setErr, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      await syncPage();
      const x = await structure.pageProps(num);
      if (!x) return setErr(`Blatt ${num} gibt es nicht.`);
      setP(x);
      setTitle(x.title);
      setAnl(x.anl);
      setOrt(x.ort);
      setIdx(x.idx);
      setKind(x.kind);
    });
  }, [num]);
  const changed = pageFormChanged(p, { title, anl, ort, idx });
  const kindChanged = pageKindChanged(p, kind);
  const go = () =>
    run(async () => {
      let o: StructOut | null = null;
      if (changed) o = await structure.pagePropsSet(num, { title, anl, ort, idx });
      if (kindChanged) o = await structure.sheetKindSet(num, kind);
      if (o) applyOut(o);
      closePanel();
    });
  return (
    <Win
      title={`Blatt ${num}: Eigenschaften`}
      width={520}
      hint={pagePropsHint(p)}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={() => void savePageTemplate(num)} title="Das Blatt als eigenständiges Dokument sichern, z. B. als Blattvorlage für neue Blätter">Als Blattvorlage sichern …</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !p || !(changed || kindChanged) || !title.trim()} onClick={() => void go()}>Übernehmen</Btn>
        </>
      }
    >
      {!p ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Row label="Titel"><input className="sg-input" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Titel" disabled={!p.is_project} /></Row>
          <Row label="=Anlage"><input className="sg-input sg-mono" value={anl} onChange={(e) => setAnl(e.target.value)} aria-label="Anlage" disabled={!p.is_project} /></Row>
          <Row label="+Ort"><input className="sg-input sg-mono" value={ort} onChange={(e) => setOrt(e.target.value)} aria-label="Ort" disabled={!p.is_project} /></Row>
          <Row label="Index"><input className="sg-input sg-mono" value={idx} onChange={(e) => setIdx(e.target.value)} aria-label="Index" disabled={!p.is_project} /></Row>
          <Row label="Blattart">{selectField(kind, (v) => setKind(v as SheetChoice), KINDS, "Blattart")}</Row>
          <Note under>{kindNote(kind, p.shown)}</Note>
          <ReadOnly label="Nummer" value={p.number} />
          <ReadOnly label="Format" value={p.format} />
        </>
      )}
    </Win>
  );
}

const ReadOnly = ({ label, value }: { label: string; value: string }) => (
  <div className="sg-field" style={{ height: 24 }}>
    <label>{label}</label>
    <span className="sg-mono sg-muted">{value || "–"}</span>
  </div>
);
