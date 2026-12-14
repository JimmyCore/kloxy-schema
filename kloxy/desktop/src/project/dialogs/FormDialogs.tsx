// Dialogs of the form editor: the data field for the spot the field tool picked, a new form from a preset, the path
// grid (applied at once as a preview, one undo step when taken) and the list areas kept next to the form.

import { useEffect, useMemo, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Columns, FileArrowDown, FilePlus, FolderOpen, ListChecks, Swap, Table, Textbox } from "@phosphor-icons/react";
import { applyPages, guardUnsaved, showWorkspace } from "../../commands/open";
import { ICONS } from "../../shell/icons";
import { execKernel } from "../../commands/registry";
import { core, type FieldChoice, type FormPreset, type FormState } from "../../ipc";
import { store } from "../../state";
import { Seg } from "../../settings/controls";
import { areaRow, areasOf, defaultPreset, filterFields, pathCount, type AreaRow } from "../formEditorLogic";
import { close, Modal, Row } from "./common";

/** The data field for the spot the field tool picked: searched by name or key. */
export function FieldNew() {
  const [all, setAll] = useState<FieldChoice[]>([]);
  const [q, setQ] = useState("");
  const [pick, setPick] = useState("");
  const [size, setSize] = useState("12");
  const [err, setErr] = useState("");
  useEffect(() => void core.formFields().then(setAll), []);
  const shown = useMemo(() => filterFields(all, q), [all, q]);
  const code = pick || shown[0]?.code || "";
  const go = async () => {
    try {
      const r = await core.formAddField(code, Number(size) || 12);
      applyPages(r.info, 0, r.message);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title="Feld setzen" hint="Das Feld zeigt auf jedem Blatt den Wert des Blatts." action={() => void go()} actionLabel="Setzen" disabled={!code} error={err} onClose={close}>
      <Row label="Suchen"><input className="sg-input" autoFocus value={q} onChange={(e) => (setQ(e.target.value), setPick(""))} aria-label="Feld suchen" placeholder="Bauherr, DCC, Blatt …" /></Row>
      <div role="listbox" aria-label="Felder" style={{ height: 220, overflowY: "auto", margin: "0 var(--form-pad)", border: "1px solid var(--line)" }}>
        {shown.map((f) => (
          <div key={f.code} role="option" aria-selected={code === f.code} className={`sg-row${code === f.code ? " is-selected is-focus" : ""}`} onClick={() => setPick(f.code)} onDoubleClick={() => (setPick(f.code), void go())} title={f.code}>
            <span className="label">{f.label}</span>
            <span className="sg-muted" style={{ marginLeft: "auto" }}>{f.group}</span>
          </div>
        ))}
      </div>
      <Row label="Grösse (pt)"><input className="sg-input sg-mono" value={size} onChange={(e) => setSize(e.target.value)} aria-label="Grösse" /></Row>
    </Modal>
  );
}

/** A new form from a preset; it opens for editing. */
export function FormNew() {
  const [p, setP] = useState<FormPreset>(defaultPreset("a3_landscape"));
  const [count, setCount] = useState(String(p.count));
  const [err, setErr] = useState("");
  const n = pathCount(count);
  const go = async () => {
    if (!n) return;
    try {
      const path = await core.formNew({ ...p, count: n });
      const w = await core.openProject(path);
      applyPages(w, 0, `Formular ${path.split(/[\\/]/).pop()} angelegt.`);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  const paper = (v: FormPreset["paper"]) => {
    const d = defaultPreset(v);
    setP(d);
    setCount(String(d.count));
  };
  return (
    <Modal title="Neues Formular" hint="Liegt danach im Ordner der Formulare und öffnet sich zum Bearbeiten." action={() => void go()} actionLabel="Anlegen" disabled={!n} error={err} onClose={close}>
      <Row label="Papier"><Seg<FormPreset["paper"]> label="Papier" value={p.paper} onChange={paper} options={[{ value: "a3_landscape", label: "A3 quer" }, { value: "a4_portrait", label: "A4 hoch" }]} /></Row>
      <Row label="Schriftfeld"><Seg<FormPreset["title"]> label="Schriftfeld" value={p.title} onChange={(title) => setP({ ...p, title })} options={[{ value: "Band", label: "Band" }, { value: "Block", label: "Block" }, { value: "Leiste", label: "Leiste" }]} /></Row>
      <Row label="Pfade ab"><Seg<number> label="Pfade ab" value={p.first} onChange={(first) => setP({ ...p, first })} options={[{ value: 0, label: "0" }, { value: 1, label: "1" }]} /></Row>
      <Row label="Anzahl Pfade"><input className="sg-input sg-mono" value={count} onChange={(e) => setCount(e.target.value)} aria-label="Anzahl Pfade" /></Row>
    </Modal>
  );
}

/** The path grid of the open form: each change shows at once; taking it keeps one undo step, cancelling takes it back. */
export function FormPaths() {
  const [state, setState] = useState<FormState | null>(null);
  const [first, setFirst] = useState(1);
  const [count, setCount] = useState("");
  const [err, setErr] = useState("");
  const [msg, setMsg] = useState("");
  const shown = useRef(false);
  useEffect(() => {
    void core.formState().then((s) => {
      setState(s);
      setFirst(s.first);
      setCount(String(s.count));
    });
  }, []);
  const n = pathCount(count);
  const preview = async (f: number, c: number | null) => {
    if (!state?.open || !c || (f === state.first && c === state.count && !shown.current)) return;
    try {
      if (shown.current) await execKernel("edit.undo");
      shown.current = false;
      if (f === state.first && c === state.count) return applyPages(await core.workspace(), 0);
      const r = await core.formSetPaths(f, c);
      shown.current = true;
      applyPages(r.info, 0);
      setMsg(r.message);
      setErr("");
    } catch (e) {
      setErr(String(e));
    }
  };
  const cancel = async () => {
    if (shown.current) {
      await execKernel("edit.undo");
      applyPages(await core.workspace(), 0);
    }
    close();
  };
  const take = () => {
    store.set({ message: msg || "Pfade unverändert." });
    close();
  };
  if (state && !state.open) {
    return (
      <Modal title="Pfadeinteilung" action={close} actionLabel="Schliessen" error="Kein Formular offen: eine Formulardatei (.ewp) öffnen." onClose={close}>
        <div />
      </Modal>
    );
  }
  return (
    <Modal title="Pfadeinteilung" hint={msg || "Die Pfade teilen den Rahmen gleich auf; Pfadleiste und Nummern folgen."} action={take} actionLabel="Übernehmen" disabled={!n} error={err} onClose={() => void cancel()}>
      <Row label="Pfade ab"><Seg<number> label="Pfade ab" value={first} onChange={(f) => (setFirst(f), void preview(f, n))} options={[{ value: 0, label: "0" }, { value: 1, label: "1" }]} /></Row>
      <Row label="Anzahl"><input className="sg-input sg-mono" autoFocus value={count} onChange={(e) => (setCount(e.target.value), void preview(first, pathCount(e.target.value)))} aria-label="Anzahl Pfade" /></Row>
    </Modal>
  );
}

/** The list areas of the open form, each for every list or for one. */
export function FormAreas() {
  const [state, setState] = useState<FormState | null>(null);
  const [rows, setRows] = useState<AreaRow[]>([]);
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.formState().then((s) => {
      setState(s);
      setRows(s.list_areas.map(areaRow));
    });
  }, []);
  const set = (i: number, p: Partial<AreaRow>) => setRows(rows.map((r, k) => (k === i ? { ...r, ...p } : r)));
  const add = () => setRows([...rows, { x0: "80", y0: "260", x1: "1600", y1: "1060", row: "12.5", list: "" }]);
  const save = async () => {
    const areas = areasOf(rows);
    if (typeof areas === "string") return setErr(areas);
    try {
      store.set({ message: await core.formSetListAreas(areas) });
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  const cell = (i: number, k: keyof AreaRow, label: string) => <input className="sg-input sg-mono" style={{ width: 64 }} value={rows[i][k]} onChange={(e) => set(i, { [k]: e.target.value })} aria-label={`${label} ${i + 1}`} />;
  return (
    <Modal title="Listenflächen" hint="Masse in Blatteinheiten (4 je mm). Eine Liste nimmt die Fläche, die für sie gilt, sonst die für alle Listen." action={() => void save()} actionLabel="Speichern" disabled={!state?.open} error={state && !state.open ? "Kein Formular offen." : err} onClose={close} extra={{ label: "Fläche hinzufügen", onClick: add }}>
      <div role="table" aria-label="Listenflächen" style={{ height: 200, overflowY: "auto", margin: "0 var(--form-pad)" }}>
        {rows.length === 0 && <div className="sg-muted" style={{ lineHeight: "20px" }}>Keine eigenen Flächen: Listen nehmen die Fläche aus dem Rahmen.</div>}
        {rows.map((r, i) => (
          <div role="row" key={i} style={{ display: "flex", gap: 4, alignItems: "center", marginBottom: 4 }}>
            {cell(i, "x0", "Links")}
            {cell(i, "y0", "Unten")}
            {cell(i, "x1", "Rechts")}
            {cell(i, "y1", "Oben")}
            {cell(i, "row", "Zeilenhöhe")}
            <select className="sg-input" style={{ flex: 1, minWidth: 0 }} value={r.list} onChange={(e) => set(i, { list: e.target.value })} aria-label={`Liste ${i + 1}`}>
              <option value="">Alle Listen</option>
              {state?.lists.map(([id, title]) => (
                <option key={id} value={id}>{title}</option>
              ))}
            </select>
            <button type="button" className="sg-btn sg-btn--secondary" aria-label={`Fläche ${i + 1} entfernen`} onClick={() => setRows(rows.filter((_, k) => k !== i))}>×</button>
          </div>
        ))}
      </div>
    </Modal>
  );
}

/** Opens a form file (.ewp) for editing: its parts come free, saving writes them locked again. */
export async function openForm() {
  try {
    const picked = await open({ multiple: false, title: "Formular öffnen", filters: [{ name: "Formular", extensions: ["ewp"] }] });
    if (!picked || Array.isArray(picked)) return;
    guardUnsaved(async (discard) => showWorkspace(await core.openProject(picked, discard)));
  } catch (e) {
    store.set({ message: String(e) });
  }
}

/** Takes frame and title block lines from a DXF or SVG drawing into the open form. */
export async function importFrame() {
  try {
    const picked = await open({ multiple: false, title: "Rahmen einlesen", filters: [{ name: "Zeichnung", extensions: ["dxf", "svg"] }] });
    if (!picked || Array.isArray(picked)) return;
    const r = await core.formImportFrame(picked);
    applyPages(r.info, store.get().page, r.message);
  } catch (e) {
    store.set({ message: String(e) });
  }
}

/** Says which mandatory title block fields the open form lacks. */
export async function checkForm() {
  try {
    const s = await core.formState();
    if (!s.open) return store.set({ message: "Kein Formular offen" });
    store.set({ message: s.missing.length ? `Dem Schriftfeld fehlt: ${s.missing.join(", ")} (ISO 7200)` : "Schriftfeld vollständig (ISO 7200)" });
  } catch (e) {
    store.set({ message: String(e) });
  }
}

Object.assign(ICONS, {
  "sheet.form": Swap,
  "form.open": FolderOpen,
  "form.new": FilePlus,
  "form.check": ListChecks,
  "tool.field": Textbox,
  "form.paths": Columns,
  "form.frame": FileArrowDown,
  "form.areas": Table,
});
