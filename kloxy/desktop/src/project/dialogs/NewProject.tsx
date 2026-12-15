// Dialog "Neues Schema": name, location, template, form and title of the first sheet.

import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { guardUnsaved, showWorkspace } from "../../commands/open";
import { core, type FormInfo } from "../../ipc";
import { store } from "../../state";
import { newProjectDisabled } from "../pageDialogsLogic";
import { close, Modal, PathPick, Row } from "./common";

function FormSelect({ forms, value, onChange }: { forms: FormInfo[]; value: string; onChange: (v: string) => void }) {
  return (
    <select className="sg-input" value={value} onChange={(e) => onChange(e.target.value)} aria-label="Formular">
      {forms.length === 0 && <option value="">Keine Formulare gefunden</option>}
      {forms.map((f) => (
        <option key={f.path} value={f.path}>{f.name}</option>
      ))}
    </select>
  );
}

export function NewProject() {
  const [forms, setForms] = useState<FormInfo[]>([]);
  const [name, setName] = useState("");
  const [folder, setFolder] = useState("");
  const [template, setTemplate] = useState("");
  const [form, setForm] = useState("");
  const [title, setTitle] = useState("Deckblatt");
  const [format, setFormat] = useState("ewf");
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.pageDefaults().then(([f]) => {
      setForms(f);
      setForm(f[0]?.path ?? "");
    });
    // the open schematic is the obvious template
    void core.workspace().then((w) => w.path && setTemplate(w.path));
  }, []);
  const pickDir = async (set: (v: string) => void, t: string) => {
    const p = await open({ directory: true, multiple: false, title: t });
    if (p && !Array.isArray(p)) set(p);
  };
  const go = async () => {
    try {
      if (store.get().dirty) {
        // unsaved changes: ask first, the "new project" dialog closes
        close();
        guardUnsaved(async (discard) => {
          try {
            showWorkspace(await core.newProject(name, folder, template, form, title, discard, format));
          } catch (e) {
            store.set({ message: String(e) });
          }
        });
        return;
      }
      showWorkspace(await core.newProject(name, folder, template, form, title, undefined, format));
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title="Neues Schema" hint="Übernimmt Kopfdaten, Logo und Einstellungen aus der Schemavorlage." action={() => void go()} actionLabel="Erstellen" disabled={newProjectDisabled(name, folder, template, form)} error={err} onClose={close}>
      <Row label="Name"><input className="sg-input" autoFocus value={name} placeholder="z. B. Heizung_Nord" onChange={(e) => setName(e.target.value)} aria-label="Name" /></Row>
      <Row label="Speicherort"><PathPick value={folder} onPick={() => void pickDir(setFolder, "Ordner für das neue Schema")} /></Row>
      <Row label="Schemavorlage"><PathPick value={template} onPick={() => void pickDir(setTemplate, "Bestehendes Schema als Schemavorlage")} /></Row>
      <Row label="Formular"><FormSelect forms={forms} value={form} onChange={setForm} /></Row>
      <Row label="Format">
        <select className="sg-input" value={format} onChange={(e) => setFormat(e.target.value)} aria-label="Format">
          <option value="ewf">EWF</option>
          <option value="kloxy">kloxy</option>
        </select>
      </Row>
      <Row label="Titel"><input className="sg-input" value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Titel" /></Row>
    </Modal>
  );
}
