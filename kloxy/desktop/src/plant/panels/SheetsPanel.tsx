import { useEffect, useState } from "react";
import { applyPages } from "../../commands/open";
import { core } from "../../ipc";
import { firstBad, firstSheet, sheetsArg } from "../ioLogic";
import { Modal, Row } from "../../project/PageDialogs";
import { closePanel } from "../../shell/panels/index";
import { msg, run } from "./ioCommands";

export function SheetsPanel() {
  const [forms, setForms] = useState<{ name: string; path: string }[]>([]);
  const [form, setForm] = useState("");
  const [first, setFirst] = useState("");
  const [next, setNext] = useState(0);
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.pageDefaults().then(([f, n]) => {
      setForms(f);
      setNext(n);
    }).catch((e) => setErr(msg(e)));
  }, []);
  const bad = firstBad(first);
  const go = async () => {
    const r = await run("io.sheets", sheetsArg(form, first));
    if (!r.ok) return setErr(r.message);
    applyPages(await core.workspace(), firstSheet(first, next));
    closePanel();
  };
  return (
    <Modal title="E/A-Blätter" hint="Listenblätter am Ende des Projekts; erneut ausführen ersetzt sie." action={() => void go()} actionLabel="Schreiben" disabled={bad} error={err} onClose={closePanel}>
      <Row label="Formular">
        <select className="sg-input" value={form} onChange={(e) => setForm(e.target.value)} aria-label="Formular">
          <option value="">Automatisch (erstes Formular)</option>
          {forms.map((f) => (
            <option key={f.path} value={f.path}>{f.name}</option>
          ))}
        </select>
      </Row>
      <Row label="Erstes Blatt"><input className="sg-input sg-mono" value={first} placeholder={next ? `${next} (nach dem letzten)` : "nach dem letzten"} onChange={(e) => setFirst(e.target.value)} aria-label="Erste Blattnummer" /></Row>
    </Modal>
  );
}
