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
  const [format, setFormat] = useState("");
  const [starter, setStarter] = useState("");
  const [layout, setLayout] = useState("ch");
  const [project, setProject] = useState(false);
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.pageDefaults().then(([f, , preferred]) => {
      setFormat(preferred);
      setForms(f);
      setForm(f[0]?.path ?? "");
    }).catch((e) => setErr(String(e)));
  }, []);
  const pickDir = async (set: (v: string) => void, t: string) => {
    const p = await open({ directory: true, multiple: false, title: t });
    if (p && !Array.isArray(p)) set(p);
  };
  const create = (discard?: boolean) =>
    core.newProject(name, folder, starter ? "" : template, format === "ewf" ? form : "", title, discard, format, project, starter ? starter + "-" + layout : undefined);
  const go = async () => {
    try {
      if (store.get().dirty) {
        // unsaved changes: ask first, the "new project" dialog closes
        close();
        guardUnsaved(async (discard) => {
          try {
            showWorkspace(await create(discard));
          } catch (e) {
            store.set({ message: String(e) });
          }
        });
        return;
      }
      showWorkspace(await create(undefined));
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title={project ? "Neues Projekt" : "Neues Schema"} hint={starter ? "Die Übungsanlage wird in einem neuen Unterordner mit dem Projektnamen erstellt. Offene Kanäle und Leistungsdaten sind noch zu prüfen." : format === "ewf" ? "EWF benötigt eine Vorlage und ein Formular." : "Ohne Vorlage beginnt das Schema mit einem leeren A3-Blatt."} action={() => void go()} actionLabel="Erstellen" disabled={newProjectDisabled(name, folder, template, form, format)} error={err} onClose={close}>
      <Row label="Projekt"><label><input type="checkbox" checked={project} onChange={(e) => { setProject(e.target.checked); setStarter(""); }} /> Neues Projekt (.kxp) mit diesem Schema erstellen</label></Row>
      <Row label="Name"><input className="sg-input" autoFocus value={name} placeholder="z. B. Heizung_Nord" onChange={(e) => setName(e.target.value)} aria-label="Name" /></Row>
      <Row label="Speicherort"><PathPick value={folder} onPick={() => void pickDir(setFolder, "Ordner für das neue Schema")} /></Row>
      {project && format === "kloxy" && <Row label="Start">
        <select className="sg-input" value={starter} onChange={(e) => setStarter(e.target.value)} aria-label="Projektstart">
          <option value="">Leer oder eigene Vorlage</option>
          <option value="h01">H01 · Heizgruppe</option>
          <option value="l01">L01 · Lüftung</option>
          <option value="k01">K01 · Kühlregister</option>
          <option value="r01">R01 · Klassenzimmer</option>
          <option value="combined">H02 + L02 · Heizregister</option>
        </select>
      </Row>}
      {starter && <Row label="Blattprofil">
        <select className="sg-input" value={layout} onChange={(e) => setLayout(e.target.value)} aria-label="Blattprofil">
          <option value="ch">Kloxy Schema CH</option>
          <option value="compact">Kloxy Schema CH kompakt</option>
        </select>
      </Row>}
      {!starter && <Row label="Schemavorlage"><PathPick value={template} onPick={() => void pickDir(setTemplate, "Bestehendes Schema als Schemavorlage")} /></Row>}
      {format === "ewf" && <Row label="Formular"><FormSelect forms={forms} value={form} onChange={setForm} /></Row>}
      <Row label="Format">
        <select className="sg-input" value={format} onChange={(e) => { setFormat(e.target.value); setTemplate(""); setStarter(""); }} aria-label="Format">
          <option value="ewf">EWF</option>
          <option value="kloxy">KXS</option>
        </select>
      </Row>
      {!starter && <Row label="Titel"><input className="sg-input" value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Titel" /></Row>}
    </Modal>
  );
}
