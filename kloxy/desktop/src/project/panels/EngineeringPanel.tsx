// Window "Anlagenmodell": the plants, aggregates, data points, bus segments, bus devices and stations of the project
// as tables. Cells are edited in place, many rows come in by pasting from Excel, a plant is copied with what hangs on
// it, and the tables go to Excel or CSV and back (the columns of a file are remembered). Every change is one undo step.

import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import type { CommandOut } from "../../ipc";
import { closePanel } from "../../shell/panels/index";
import { guessMapping, parsePaste, pasteInto, type ImportRead, type MissingOut, type ModelTable, type NewPlantIn, type PlantTypeOut, type SheetRead, type TableColumn, type TableKind } from "../engineering";
import { EquipmentTrace } from "./EquipmentTrace";
import { kindOf, onFocus, takeFocus } from "../focus";
import { PlanningPanel } from "./PlanningPanel";
import { proj } from "../ipc";
import { afterChange, Btn, Note, Section, useAction, Win } from "../projectUi";
import "../engineering.css";
import { Generation } from "./Generation";

/** A cell: the text is taken over when the field is left or Enter is pressed. */
function CellEdit({ column, value, onCommit, onPaste, label }: { column: TableColumn; value: string; onCommit: (text: string) => void; onPaste?: (text: string) => boolean; label: string }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  const take = (v: string) => {
    if (v !== value) onCommit(v);
  };
  const paste = (e: React.ClipboardEvent) => {
    const t = e.clipboardData.getData("text/plain");
    if (onPaste && (t.includes("\t") || /[\r\n]./.test(t.trim())) && onPaste(t)) e.preventDefault();
  };
  if (column.ty === "choice" || column.ty === "link" || column.ty === "bool") {
    const options = column.choices.includes(value) || !value ? column.choices : [value, ...column.choices];
    return (
      <select className="sg-eng-cell" aria-label={label} value={value} onChange={(e) => take(e.target.value)}>
        <option value="" />
        {options.map((o) => (
          <option key={o} value={o}>{o}</option>
        ))}
      </select>
    );
  }
  return (
    <input
      className={`sg-eng-cell${column.ty === "number" || column.ty === "integer" ? " sg-mono" : ""}`}
      aria-label={label}
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => take(text)}
      onKeyDown={(e) => {
        if (e.key === "Enter") take(text);
        if (e.key === "Escape") setText(value);
      }}
      onPaste={paste}
    />
  );
}

type Draft = Record<string, string>;

export function EngineeringPanel() {
  const [planning, setPlanning] = useState(false);
  const [generation,showGeneration]=useState(false);
  const [kinds, setKinds] = useState<TableKind[]>([]);
  const [kind, setKind] = useState("plant");
  const [t, setT] = useState<ModelTable | null>(null);
  const [inspected,inspect]=useState<string>();
  const [marked, setMarked] = useState<Set<string>>(new Set());
  const [draft, setDraft] = useState<Draft | null>(null);
  const [copy, setCopy] = useState<{ code: string; name: string } | null>(null);
  const [maker, setMaker] = useState<{ types: PlantTypeOut[]; input: NewPlantIn } | null>(null);
  const [missing, setMissing] = useState<{ plant: string; list: MissingOut[] } | null>(null);
  const [imp, setImp] = useState<{ file: string; read: ImportRead; use: boolean[]; kinds: string[]; mapping: string[][]; cols: Record<string, TableColumn[]> } | null>(null);
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();

  const counter = useRef(0);
  const load = async (k = kind) => {
    const ticket=++counter.current;
    const result=await proj.engineeringTable(k);
    if(ticket===counter.current)setT(result);
  };
  useEffect(() => {
    void run(async () => {
      const [tables]=await Promise.all([proj.engineeringTables(),load()]);
      setKinds(tables);
    });
    const again = () => void load().catch(() => undefined);
    window.addEventListener("kloxy-project", again);
    return () => window.removeEventListener("kloxy-project", again);
  }, [kind]);

  const pick = (k: string) => {
    if(k!==kind){++counter.current;setT(null);}
    inspect(undefined);
    setKind(k);
    setMarked(new Set());
    setDraft(null);
    setCopy(null);
    setMaker(null);
    setMissing(null);
    setNote("");
    setErr("");
  };

  function choose(id:string) {
    const next=kindOf(id);
    if(!["data_point","aggregate"].includes(next))return;
    setPlanning(false);
    showGeneration(false);
    pick(next);
    inspect(id);
  }
  useEffect(()=>{
    if(draft||copy||maker||imp||planning||generation||busy)return;
    const keys=["aggregate","data_point"];
    const id=takeFocus(keys);
    if(id)choose(id);
    return onFocus(keys,choose);
  },[draft,copy,maker,imp,planning,generation,busy,kind]);
  const selected=inspected ?? (marked.size===1 && ["aggregate","data_point"].includes(kind) ? [...marked][0] : undefined);
  useEffect(()=>{
    if(selected)document.getElementById("equipment-"+selected)?.scrollIntoView({block:"nearest"});
  },[t,selected]);

  /** Runs a change of the project, shows its message and reads the table again. */
  const change = (f: () => Promise<CommandOut>) =>
    run(async () => {
      const r = await f();
      await afterChange(r);
      setNote(r.ok ? r.message : "");
      if (!r.ok) setErr(r.message);
      await load();
      // the list of gaps follows the change
      if (missing) setMissing({ plant: missing.plant, list: await proj.engineeringMissing(missing.plant).catch(() => []) });
    });

  const startMaker = () =>
    run(async () => {
      const types = await proj.engineeringPlantTypes();
      if (!types.length) {
        setErr("Im Katalog gibt es noch keine Anlagentypen.");
        return;
      }
      setMaker({ types, input: { plant_type: types[0].id, code: "", name: "", options: {} } });
    });
  const makerType = maker?.types.find((x) => x.id === maker.input.plant_type);
  const showMissing = (plant: string) =>
    run(async () => {
      setMissing({ plant, list: await proj.engineeringMissing(plant) });
    });

  const setCell = (id: string, key: string, text: string) => change(() => proj.engineeringCells([{ object: id, key, text }]));

  const pasteAt = (row: number, col: number, text: string) => {
    if (!t) return false;
    const { cells, rows } = pasteInto(t, row, col, parsePaste(text));
    if (!cells.length && !rows.length) return false;
    void change(async () => {
      const done = cells.length ? await proj.engineeringCells(cells) : null;
      if (done && !done.ok) return done;
      return rows.length ? await proj.engineeringRows(kind, rows) : done!;
    });
    return true;
  };

  const writable = t?.columns.filter((c) => c.writable) ?? [];
  const startDraft = () => setDraft(Object.fromEntries(writable.map((c) => [c.key, ""])));
  const addDraft = () => {
    if (!draft) return;
    const row = Object.entries(draft).filter(([, v]) => v.trim()) as Array<[string, string]>;
    void change(async () => {
      const r = await proj.engineeringRows(kind, [row]);
      if (r.ok) setDraft(null);
      return r;
    });
  };
  const pasteRows = (col: number, text: string) => {
    if (!t) return false;
    const grid = parsePaste(text);
    const rows = grid.map((line) => line.flatMap((v, j): Array<[string, string]> => (t.columns[col + j]?.writable && v.trim() ? [[t.columns[col + j].key, v]] : [])));
    void change(async () => {
      const r = await proj.engineeringRows(kind, rows.filter((r) => r.length));
      if (r.ok) setDraft(null);
      return r;
    });
    return true;
  };

  const exportTo = async (csv: boolean) => {
    const name = csv ? (t?.title ?? "Tabelle") : "Anlagenmodell";
    const path = await save({ title: `${name} speichern`, defaultPath: `${name}.${csv ? "csv" : "xlsx"}`, filters: [csv ? { name: "CSV (Excel)", extensions: ["csv"] } : { name: "Excel", extensions: ["xlsx"] }] });
    if (!path) return;
    await run(async () => {
      setNote(await proj.engineeringExport(path, csv ? kind : undefined));
    });
  };

  const importFrom = async () => {
    const file = await open({ multiple: false, title: "Tabellen einlesen", filters: [{ name: "Excel und CSV", extensions: ["xlsx", "csv"] }] });
    if (!file || Array.isArray(file)) return;
    await run(async () => {
      const read = await proj.engineeringImportRead(file);
      const all = await proj.engineeringTables();
      const cols: Record<string, TableColumn[]> = {};
      for (const k of all) cols[k.kind] = (await proj.engineeringTable(k.kind)).columns;
      setKinds(all);
      setImp({ file, read, use: read.sheets.map((s) => !!s.kind), kinds: read.sheets.map((s) => s.kind), mapping: read.sheets.map((s) => s.mapping), cols });
    });
  };
  const importApply = () => {
    if (!imp) return;
    const specs = imp.read.sheets.flatMap((s, i) => (imp.use[i] && imp.kinds[i] ? [{ sheet: s.sheet, kind: imp.kinds[i], header_row: s.header_row, mapping: imp.mapping[i] }] : []));
    void change(async () => {
      const r = await proj.engineeringImport(imp.file, specs);
      if (r.ok) setImp(null);
      return r;
    });
  };

  const marks = [...marked];
  const startCopy = () => {
    const row = t?.rows.find((r) => r.id === marks[0]);
    const code = row?.cells[t!.columns.findIndex((c) => c.key === "code")] ?? "";
    setCopy({ code: "", name: code ? `Kopie von ${code}` : "" });
  };

  if (imp) {
    return (
      <Win
        title="Tabellen einlesen"
        width={1000}
        height={620}
        error={err}
        onClose={() => setImp(null)}
        footer={
          <>
            <Btn onClick={() => setImp(null)}>Abbrechen</Btn>
            <Btn primary disabled={busy || !imp.use.some(Boolean)} onClick={importApply}>Einlesen</Btn>
          </>
        }
      >
        <Note>{imp.file.split(/[\\/]/).pop()}: eine Zeile mit Id oder Schlüssel (Anlage: Code, Aggregat: Anlage und Kennzeichen …) ändert das Objekt, jede andere Zeile legt eines an. Nichts wird gelöscht.</Note>
        <div className="sg-eng-imp">
          {imp.read.sheets.map((s: SheetRead, i) => {
            const cols = imp.cols[imp.kinds[i]] ?? [];
            const set = (f: (m: string[]) => string[]) => setImp({ ...imp, mapping: imp.mapping.map((m, j) => (j === i ? f(m) : m)) });
            return (
              <div className="sg-eng-sheet" key={s.sheet}>
                <div className="sg-eng-sheet-head">
                  <input type="checkbox" aria-label={`${s.name} einlesen`} checked={imp.use[i]} onChange={(e) => setImp({ ...imp, use: imp.use.map((u, j) => (j === i ? e.target.checked : u)) })} />
                  <b>{s.name}</b>
                  <span className="sg-muted">{s.rows} Zeilen als</span>
                  <select
                    className="sg-input"
                    aria-label="Tabelle"
                    value={imp.kinds[i]}
                    onChange={(e) => setImp({ ...imp, kinds: imp.kinds.map((k, j) => (j === i ? e.target.value : k)), mapping: imp.mapping.map((m, j) => (j === i ? guessMapping(imp.cols[e.target.value] ?? [], s.headers) : m)), use: imp.use.map((u, j) => (j === i ? !!e.target.value : u)) })}
                  >
                    <option value="" />
                    {kinds.map((k) => (
                      <option key={k.kind} value={k.kind}>{k.title}</option>
                    ))}
                  </select>
                </div>
                {imp.kinds[i] && (
                  <div className="sg-eng-sheet-grid">
                    <table>
                      <thead>
                        <tr>
                          {s.headers.map((h, j) => (
                            <th key={j}>
                              <div className="sg-muted">{h || "(leer)"}</div>
                              <select className="sg-input" aria-label={`Spalte ${h}`} value={imp.mapping[i][j] ?? ""} onChange={(e) => set((m) => m.map((v, k) => (k === j ? e.target.value : v)))}>
                                <option value="">auslassen</option>
                                <option value="id">Id</option>
                                {cols.filter((c) => c.writable).map((c) => (
                                  <option key={c.key} value={c.key}>{c.label}</option>
                                ))}
                              </select>
                            </th>
                          ))}
                        </tr>
                      </thead>
                      <tbody>
                        {s.sample.map((r, j) => (
                          <tr key={j}>
                            {s.headers.map((_, k) => (
                              <td key={k}>{r[k] ?? ""}</td>
                            ))}
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </Win>
    );
  }

  const cols = t?.columns ?? [];
  const toggle = (id: string) => {
    inspect(undefined);
    const m = new Set(marked);
    if (!m.delete(id)) m.add(id);
    setMarked(m);
  };

  if (generation) return <Generation back={()=>showGeneration(false)} />;
  if (planning) return <PlanningPanel back={() => setPlanning(false)} selected={selected} choose={choose} />;
  return (
    <Win
      title="Anlagenmodell"
      width={1180}
      height={660}
      bare
      hint={note || undefined}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn disabled={busy} onClick={() => setPlanning(true)}>Anlagenplanung</Btn>
          <Btn onClick={()=>showGeneration(true)}>Generierung und Bausteine</Btn>
          <Btn disabled={busy} title="Alle Tabellen in eine Excel-Mappe schreiben" onClick={() => void exportTo(false)}>Excel …</Btn>
          <Btn disabled={busy} title="Nur diese Tabelle als CSV schreiben" onClick={() => void exportTo(true)}>CSV …</Btn>
          <Btn disabled={busy} title="Excel oder CSV einlesen: bestehende Zeilen ändern sich, neue kommen dazu" onClick={() => void importFrom()}>Einlesen …</Btn>
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      <div className="sg-eng">
        {!busy && !draft && !copy && !maker && !imp && selected && t?.rows.some(r=>r.id===selected) && <EquipmentTrace key={selected} id={selected} choose={choose} />}
        <div className="sg-eng-tabs" role="tablist">
          {kinds.map((k) => (
            <button key={k.kind} type="button" role="tab" aria-selected={k.kind === kind} className={`sg-btn ${k.kind === kind ? "sg-btn--primary" : "sg-btn--secondary"}`} onClick={() => pick(k.kind)}>
              {k.title}
            </button>
          ))}
        </div>
        <div className="sg-eng-bar">
          <Btn disabled={busy || !t || !!draft} onClick={startDraft}>Zeile hinzufügen</Btn>
          <Btn danger disabled={busy || !marks.length} onClick={() => void change(async () => {
            const r = await proj.engineeringRemove(marks);
            if (r.ok) setMarked(new Set());
            return r;
          })}>
            Löschen ({marks.length})
          </Btn>
          {kind === "plant" && (
            <>
              <Btn disabled={busy || !!maker} title="Anlage aus einem Anlagentyp des Katalogs mit seinen Optionen anlegen" onClick={() => void startMaker()}>Neu aus Typ …</Btn>
              <Btn disabled={busy || marks.length !== 1} title="Datenpunkte, Busgeräte und Verbraucher ableiten, die der Anlage fehlen" onClick={() => void change(() => proj.engineeringPlantDerive(marks[0]))}>Ableiten</Btn>
              <Btn disabled={busy || marks.length !== 1} title="Was der Anlage noch fehlt" onClick={() => void showMissing(marks[0])}>Was fehlt</Btn>
              <Btn disabled={busy || marks.length !== 1} title="Anlage mit Aggregaten, Busgeräten und Datenpunkten kopieren" onClick={startCopy}>Kopieren …</Btn>
              {copy && (
                <>
                  <input className="sg-input sg-mono" aria-label="Code der Kopie" placeholder="Code" value={copy.code} onChange={(e) => setCopy({ ...copy, code: e.target.value })} />
                  <input className="sg-input" aria-label="Name der Kopie" placeholder="Name" value={copy.name} onChange={(e) => setCopy({ ...copy, name: e.target.value })} />
                  <Btn primary disabled={busy || !copy.code.trim()} onClick={() => void change(async () => {
                    const r = await proj.engineeringCopy(marks[0], copy.code, copy.name);
                    if (r.ok) {
                      setCopy(null);
                      setMarked(new Set());
                    }
                    return r;
                  })}>
                    Anlegen
                  </Btn>
                  <Btn onClick={() => setCopy(null)}>Abbrechen</Btn>
                </>
              )}
            </>
          )}
          <span className="sg-muted" style={{ marginLeft: "auto" }}>Mehrere Zeilen aus Excel in eine Zelle einfügen</span>
        </div>
        {maker && makerType && (
          <div className="sg-eng-bar">
            <select className="sg-input" aria-label="Anlagentyp" value={maker.input.plant_type} onChange={(e) => setMaker({ ...maker, input: { ...maker.input, plant_type: e.target.value, options: {} } })}>
              {maker.types.map((x) => (
                <option key={x.id} value={x.id}>{x.name}</option>
              ))}
            </select>
            <input className="sg-input sg-mono" aria-label="Code der Anlage" placeholder="Code (H12)" value={maker.input.code} onChange={(e) => setMaker({ ...maker, input: { ...maker.input, code: e.target.value } })} />
            <input className="sg-input" aria-label="Name der Anlage" placeholder={makerType.name} value={maker.input.name} onChange={(e) => setMaker({ ...maker, input: { ...maker.input, name: e.target.value } })} />
            {makerType.options.map((o) => (
              <label key={o.key} className="sg-muted">
                {o.label}{" "}
                {o.choices.length ? (
                  <select className="sg-input" aria-label={o.label} value={maker.input.options[o.key] ?? o.default} onChange={(e) => setMaker({ ...maker, input: { ...maker.input, options: { ...maker.input.options, [o.key]: e.target.value } } })}>
                    {o.choices.map((c) => (
                      <option key={c} value={c}>{c}</option>
                    ))}
                  </select>
                ) : (
                  <input className="sg-input" aria-label={o.label} value={maker.input.options[o.key] ?? o.default} onChange={(e) => setMaker({ ...maker, input: { ...maker.input, options: { ...maker.input.options, [o.key]: e.target.value } } })} />
                )}
              </label>
            ))}
            <span className="sg-muted">{makerType.aggregates.join(", ")}</span>
            <Btn primary disabled={busy || !maker.input.code.trim()} onClick={() => void change(async () => {
              const r = await proj.engineeringPlantMake(maker.input);
              if (r.ok) setMaker(null);
              return r;
            })}>
              Anlegen
            </Btn>
            <Btn onClick={() => setMaker(null)}>Abbrechen</Btn>
          </div>
        )}
        <div className="sg-eng-grid">
          {t && (
            <table>
              <thead>
                <tr>
                  <th className="is-mark" />
                  {cols.map((c) => (
                    <th key={c.key}>{c.label}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {t.rows.map((r, i) => (
                  <tr id={"equipment-"+r.id} key={r.id} aria-current={inspected===r.id || undefined} className={marked.has(r.id)||inspected===r.id ? "is-on" : undefined}>
                    <td className="is-mark">
                      <input type="checkbox" aria-label="Zeile wählen" checked={marked.has(r.id)} onChange={() => toggle(r.id)} />
                    </td>
                    {cols.map((c, j) =>
                      c.writable ? (
                        <td key={c.key}>
                          <CellEdit column={c} value={r.cells[j]} label={`${c.label}, Zeile ${i + 1}`} onCommit={(text) => void setCell(r.id, c.key, text)} onPaste={(text) => pasteAt(i, j, text)} />
                        </td>
                      ) : (
                        <td key={c.key} className="is-ro">{r.cells[j]}</td>
                      ),
                    )}
                  </tr>
                ))}
                {draft && (
                  <tr className="is-new">
                    <td className="is-mark">
                      <button type="button" className="sg-btn sg-btn--icon" aria-label="Zeile anlegen" title="Anlegen (Enter in einem Feld)" disabled={busy} onClick={addDraft}>+</button>
                    </td>
                    {cols.map((c, j) =>
                      c.writable ? (
                        <td key={c.key}>
                          <DraftCell column={c} value={draft[c.key] ?? ""} onChange={(v) => setDraft({ ...draft, [c.key]: v })} onEnter={addDraft} onPaste={(text) => pasteRows(j, text)} label={`${c.label}, neue Zeile`} />
                        </td>
                      ) : (
                        <td key={c.key} className="is-ro" />
                      ),
                    )}
                  </tr>
                )}
              </tbody>
            </table>
          )}
          {t && !t.rows.length && !draft && <div className="sg-eng-empty">Noch keine Zeilen. «Zeile hinzufügen» oder Zeilen aus Excel einfügen.</div>}
        </div>
        {missing && (
          <div className="sg-eng-missing">
            <Section>{missing.list.length ? `Was fehlt (${missing.list.length})` : "Nichts fehlt"}</Section>
            {missing.list.map((m, i) => (
              <div key={i} className="sg-eng-missing-row">{m.text}</div>
            ))}
          </div>
        )}
        <Section>{t ? `${t.rows.length} Zeilen` : ""}</Section>
      </div>
    </Win>
  );
}

/** A cell of the new row: held until the row is made. */
function DraftCell({ column, value, onChange, onEnter, onPaste, label }: { column: TableColumn; value: string; onChange: (v: string) => void; onEnter: () => void; onPaste: (text: string) => boolean; label: string }) {
  if (column.ty === "choice" || column.ty === "link" || column.ty === "bool") {
    return (
      <select className="sg-eng-cell" aria-label={label} value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="" />
        {column.choices.map((o) => (
          <option key={o} value={o}>{o}</option>
        ))}
      </select>
    );
  }
  return (
    <input
      className="sg-eng-cell"
      aria-label={label}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      onKeyDown={(e) => e.key === "Enter" && onEnter()}
      onPaste={(e) => {
        const t = e.clipboardData.getData("text/plain");
        if ((t.includes("\t") || /[\r\n]./.test(t.trim())) && onPaste(t)) e.preventDefault();
      }}
    />
  );
}
