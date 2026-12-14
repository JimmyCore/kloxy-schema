// Dialog "Formular wechseln": sheets by number or range and the form; shows what changes before, then one undo step.

import { useEffect, useState } from "react";
import { applyPages } from "../../commands/open";
import { core, type FormInfo, type FormPreview } from "../../ipc";
import { useUi } from "../../state";
import { parsePages, splitPages, swapLines, swapSummary } from "../pageDialogsLogic";
import { close, Modal, Row } from "./common";

export function SetForm() {
  const n = useUi((s) => s.dialogPage);
  const pages = useUi((s) => s.pages);
  const [spec, setSpec] = useState(String(n));
  const [forms, setForms] = useState<FormInfo[]>([]);
  const [form, setForm] = useState("");
  const [preview, setPreview] = useState<FormPreview | null>(null);
  const [err, setErr] = useState("");
  const { known } = splitPages(parsePages(spec), pages);
  const key = known.join(",");
  useEffect(() => {
    void core.pageDefaults().then(([f]) => {
      setForms(f);
      setForm(f[0]?.path ?? "");
    });
  }, []);
  useEffect(() => {
    setPreview(null);
    if (!form || !known.length) return;
    let live = true;
    core
      .pageFormPreview(known, form)
      .then((p) => live && (setPreview(p), setErr("")))
      .catch((e) => live && setErr(String(e)));
    return () => {
      live = false;
    };
    // the sheets are compared by their numbers
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, form]);
  const go = async () => {
    try {
      const r = await core.pageSetForm(known, form);
      applyPages(r.info, known[0], r.message);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  const lines = preview ? swapLines(preview.sheets) : [];
  return (
    <Modal title="Formular wechseln" hint="Rahmen, Schriftfeld und Pfade kommen vom Formular; die Zeichnung bleibt, wo sie ist. Strg+Z nimmt alles zurück." action={() => void go()} actionLabel="Formular setzen" disabled={!known.length || !form} error={err} onClose={close}>
      <Row label="Blätter"><input className="sg-input sg-mono" autoFocus value={spec} onChange={(e) => setSpec(e.target.value)} aria-label="Blätter, z. B. 3, 140-142" placeholder="3, 140-142" /></Row>
      <Row label="Formular">
        <select className="sg-input" value={form} onChange={(e) => setForm(e.target.value)} aria-label="Formular">
          {forms.length === 0 && <option value="">Keine Formulare gefunden</option>}
          {forms.map((f) => (
            <option key={f.path} value={f.path}>{f.name}</option>
          ))}
        </select>
      </Row>
      <div className="sg-muted" style={{ padding: "0 var(--form-pad)", minHeight: 18 }}>{preview ? swapSummary(preview.sheets) : ""}</div>
      <div role="list" aria-label="Betroffene Blätter" style={{ height: 120, overflowY: "auto", margin: "0 var(--form-pad)" }}>
        {lines.map((l) => (
          <div role="listitem" key={l} className="sg-mono" style={{ lineHeight: "20px" }}>{l}</div>
        ))}
      </div>
    </Modal>
  );
}
