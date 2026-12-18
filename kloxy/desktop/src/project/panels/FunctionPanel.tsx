import { useEffect, useState } from "react";
import { desktopClient } from "../../desktopClient";
import { save } from "@tauri-apps/plugin-dialog";
import { closePanel, openPanel } from "../../shell/panels/open";
import { execKernel } from "../../commands/registry";
import type { CommandOut } from "../../ipc";
import { useUi } from "../../state";
import { afterChange, Btn, useAction, Win } from "../projectUi";
import { Blocks, Model, Texts } from "./FunctionEditors";
import { readBook, type Book, type FunctionDraft, type Description, type Library } from "./functions";

const invoke = desktopClient<{
  "FunctionLibrary": Library;
  "FunctionDraft": FunctionDraft;
  "ObjectId": string;
  "CommandOut": CommandOut;
  "kxcore :: functions :: Marker": Marker;
}>();

let target = "";
let paragraph = "";
type Marker = { plant: string; key: string; label: string; text: string };
const tabs = ["Absätze", "Firmenbausteine", "Funktionen", "Listen"] as const;

export function FunctionPanel() {
  const [focusKey, setFocusKey] = useState(paragraph);
  const [book, setBook] = useState<Book>();
  const [preview, setPreview] = useState<Book>();
  const [plant, setPlant] = useState(target);
  const [library, setLibrary] = useState<Library>();
  const [own, setOwn] = useState<Description>();
  const [revision, setRevision] = useState("");
  const [tab, setTab] = useState<typeof tabs[number]>("Absätze");
  const [note, setNote] = useState("");
  const { busy, err, run, setErr } = useAction();
  const load = async () => {
    const b = await readBook();
    setBook(b); setPreview(b); setOwn(undefined); setLibrary(undefined);
    setPlant(id => b.chapters.some(c => c.id === id) ? id : b.chapters[0]?.id ?? "");
  };
  useEffect(() => { target = ""; paragraph = ""; void run(load); }, []);
  const base = book?.chapters.find(c => c.id === plant);
  const draft = base && own ? { plant, previous: base.description, next: own } : null;
  const dirty = !!(library || own);
  useEffect(() => {
    if (!dirty) { setPreview(book); return; }
    let live = true;
    const timer = setTimeout(() => void readBook(library ?? book?.library ?? null, draft).then(b => { if (live) { setPreview(b); setErr(""); } }).catch(e => { if (live) setErr(String(e)); }), 200);
    return () => { live = false; clearTimeout(timer); };
  }, [book, plant, own, library]);
  const c = preview?.chapters.find(x => x.id === plant);
  const d = own ?? base?.description;
  const discard = () => !dirty || window.confirm("Ungespeicherte Änderungen verwerfen?");
  const commit = async (pending: Promise<CommandOut>) => {
    const r = await pending;
    if (!r.ok) throw Error(r.message);
    await afterChange(r);
    setNote(r.message);
    await load();
  };
  const store = () => run(async () => {
    if (library) { await invoke("function_library", { library }); window.dispatchEvent(new Event("kloxy-project")); setNote("Firmenbausteine gespeichert."); await load(); }
    else if (draft) await commit(invoke("function_save", { draft }));
  });
  const output = (ext: string) => run(async () => {
    const path = await save({ defaultPath: "Funktionsbeschreibung." + ext, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
    if (path) { await invoke("function_export", { path }); setNote("Gespeichert · " + path); }
  });
  const jump = (tag: string) => run(async () => {
    const [page, obj] = await invoke("function_target", { plant, tag });
    const r = await execKernel("edit.find", "seite=" + page + "\nobjekt=" + obj);
    if (!r.ok) throw Error(r.message);
    closePanel();
  });
  const locked = busy || dirty;
  return <Win title="Funktionsbeschreibung" width={1150} height={760} bare error={err} hint={note} onClose={() => { if (discard()) closePanel(); }} footer={<>
    <Btn disabled={locked || !c} onClick={() => void output("pdf")}>PDF</Btn>
    <Btn disabled={locked || !c} onClick={() => void output("docx")}>Word</Btn>
    <input aria-label="Neue Revision" className="sg-input" style={{ width: 98 }} placeholder="Revision" value={revision} onChange={e => setRevision(e.target.value)} />
    <Btn disabled={locked || !c || !revision.trim()} onClick={() => void run(() => commit(invoke("function_register", { revision })))}>In Planversand aufnehmen</Btn>
    <span style={{ flex: 1 }} />
    <Btn disabled={busy} onClick={() => { if (discard()) void run(load); }}>Neu laden</Btn>
    <Btn disabled={locked} onClick={() => { closePanel(); openPanel("proj.documents"); }}>Planversand</Btn>
    <Btn primary disabled={busy || !dirty} onClick={() => void store()}>{library ? "Firma speichern" : "Anlage speichern"}</Btn>
  </>}>
    <div style={{ display: "grid", gridTemplateRows: "auto minmax(0,1fr)", minHeight: 0 }}>
      <div style={{ display: "flex", alignItems: "center", gap: 6, padding: 10 }}>
        <select aria-label="Anlage" className="sg-input" style={{ maxWidth: 260 }} disabled={!!own || busy} value={plant} onChange={e => setPlant(e.target.value)}>
          {book?.chapters.map(x => <option key={x.id} value={x.id}>{x.code} · {x.name}</option>)}
        </select>
        {tabs.map(t => <Btn key={t} primary={tab === t} disabled={busy || (!!library && t !== "Firmenbausteine") || (!!own && t === "Firmenbausteine")} onClick={() => setTab(t)}>{t}</Btn>)}
        <span style={{ marginLeft: "auto" }}>{book?.registered ? "Rev. " + book.revision : "Entwurf"}{preview?.changed ? " · geändert" : ""}{dirty ? " *" : ""}</span>
      </div>
      <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) minmax(0,1fr)", minHeight: 0 }}>
        <fieldset disabled={busy} style={{ border: 0, overflow: "auto", minWidth: 0, padding: 14 }}>
          {tab === "Firmenbausteine" && book ? <Blocks chapter={c} library={library ?? book.library} set={setLibrary} /> : c && d ? <>
            {tab === "Funktionen" && <Model c={c} d={d} set={setOwn} />}
            {tab === "Absätze" && <Texts c={c} d={d} set={setOwn} />}
            {tab === "Listen" && <>
              <h3>Datenpunkte</h3>
              {c.points.map(p => <p key={p.id}><b>{p.key}</b> {p.text} · BACnet {p.bacnet_instance || "–"} · {p.functions.join(", ") || "–"}</p>)}
              {preview?.tables[preview.chapters.indexOf(c)]?.map((table, i) => <section key={i}>
                <h3>{table.title}</h3>
                <table><thead><tr>{table.headers.map((v, j) => <th key={j}>{v}</th>)}</tr></thead>
                  <tbody>{table.rows.map((row, r) => <tr key={r}>{row.map((v, j) => <td key={j} style={{ padding: 5 }}>{v}</td>)}</tr>)}</tbody>
                </table>
              </section>)}
            </>}
          </> : <p>Im Projekt zuerst eine Anlage anlegen.</p>}
        </fieldset>
        <article style={{ overflow: "auto", padding: "12px 22px", borderLeft: "1px solid var(--line)", lineHeight: 1.5, overflowWrap: "anywhere" }}>
          {c && <>
            <h2>{c.code} · {c.name}</h2>
            <div role="status" style={{ color: "var(--danger)" }}>{c.findings.map((f, i) => <p key={i}>{f}</p>)}</div>
            {c.paragraphs.map((p, i) => <section key={i} ref={node => { if (node && p.key === focusKey) { node.scrollIntoView({ block: "center" }); setFocusKey(""); } }}><h3>{p.title}{p.stale ? " · veraltet" : ""}</h3>
              <p style={{ whiteSpace: "pre-wrap" }}>{p.text}</p>
              {p.tags.map(t => <Btn key={t} disabled={locked} onClick={() => void jump(t)}>↗ {t}</Btn>)}
            </section>)}
            <details><summary>Verfügbare Platzhalter</summary>
              <p>Pro Aggregat zusätzlich {"{{aggregate.tag}}"} und {"{{aggregate.article}}"}. Filter pump, fan und light oder eigener AKS-Code.</p>
              {Object.entries(c.fields).filter(([, v]) => v).map(([k, v]) => <div key={k}><code>{"{{" + k + "}}"}</code> · {v}</div>)}
            </details>
          </>}
        </article>
      </div>
    </div>
  </Win>;
}

export function FunctionMarkers() {
  const page = useUi(s => s.page);
  const path = useUi(s => s.docPath);
  const [index, setIndex] = useState<Record<number, Marker[]>>({});
  const items = index[page] ?? [];
  useEffect(() => {
    let seq = 0;
    const read = () => {
      const id = ++seq;
      setIndex({});
      if (path) void invoke("function_markers").then(rows => { if (seq === id) setIndex(rows); }).catch(() => { });
    };
    read();
    window.addEventListener("kloxy-project", read);
    return () => { ++seq; window.removeEventListener("kloxy-project", read); };
  }, [path]);
  return items.length ? <aside style={{ position: "fixed", bottom: 65, right: 18, maxWidth: 320, maxHeight: 150, overflow: "auto", zIndex: 4 }}>
    {items.map(({plant: id, key, label, text}, i) => <div key={i}><Btn onClick={() => { target = id; paragraph = key; openPanel("proj.functions"); }}>{label}</Btn>{text && <div className="sg-pop" style={{ padding: 8 }}>{text}</div>}</div>)}
  </aside> : null;
}
