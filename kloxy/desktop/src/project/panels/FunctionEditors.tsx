import { Btn } from "../projectUi";
import { requirements, type Clause, kinds, type Block, type Chapter, type Library, type Description, type Feedback, type FunctionRow } from "./functions";

const grid = { display: "grid", gap: 8, alignContent: "start", minWidth: 0 } as const;
const pair = { ...grid, gridTemplateColumns: "repeat(2, minmax(0,1fr))" };
const card = { ...grid, padding: 12, border: "1px solid var(--line)", borderRadius: 5 };
function field(label: string, value: string, change: (s: string) => void, long = false) {
  return <label style={grid}>{label}
    {long ? <textarea className="sg-input" style={{ height: 90, resize: "vertical" }} value={value} onChange={e => change(e.target.value)} />
      : <input className="sg-input" style={{ minWidth: 0 }} value={value} onChange={e => change(e.target.value)} />}
  </label>;
}

export function Blocks({ library, set, chapter }: { chapter?: Chapter; library: Library; set: (l: Library) => void }) {
  const rows = library.blocks;
  const change = (blocks: Block[]) => set({ ...library, blocks });
  const add = (text: string, title: string) => change([...rows, { key: "block-" + Date.now(), title, text, role: "", plant_type: "", typical: "", version: 0 }]);
  const move = (i: number, j: number) => {
    const next = rows.slice();
    next.splice(j, 0, ...next.splice(i, 1));
    change(next);
  };
  return <div style={grid}>
    <details><summary>Listenvorlagen · eigene Auswahl</summary>
      {library.lists.map((list, i) => {
        const update = (next: typeof list) => set({ ...library, lists: library.lists.map((l, j) => j === i ? next : l) });
        return <section style={card} key={i}>
          <label>Darstellung <select className="sg-input" value={list.layout} onChange={e => update({ ...list, layout: e.target.value as typeof list.layout })}>
            <option value="matrix">Funktionsmatrix</option>
            <option value="points">Datenpunktliste</option>
            <option value="details">Funktionsdetails</option>
          </select></label>
          {field("Listenname", list.title, title => update({ ...list, title }))}
          {(Object.keys(kinds) as (keyof typeof kinds)[]).map(k => <label key={k}><input type="checkbox" checked={list.kinds.includes(k)} onChange={e => update({ ...list, kinds: e.target.checked ? [...list.kinds, k] : list.kinds.filter(v => v !== k) })} /> {kinds[k]}</label>)}
        </section>;
      })}
    </details>
    <strong>Firmenbausteine · Version {library.version}</strong>
    <span>Leere Filter gelten für alle Anlagen. Rolle, AKS-Code oder Typical erzeugen einen Absatz pro passendem Aggregat.</span>
    {rows.map((b, i) => {
      const patch = (fields: Partial<Block>) => change(rows.map((x, j) => i === j ? { ...x, ...fields } : x));
      return <div key={i} style={card}>
        <div style={pair}>
          {field("Schlüssel", b.key, key => patch({ key }))}
          {field("Titel", b.title, title => patch({ title }))}
          {field("Anlagentyp", b.plant_type, plant_type => patch({ plant_type }))}
          {field("Rolle oder AKS-Code", b.role, role => patch({ role }))}
        </div>
        {field("Typical-ID", b.typical, typical => patch({ typical }))}
        {field("Text · Version " + b.version, b.text, text => patch({ text }), true)}
        <div><Btn disabled={!i} onClick={() => move(i, i - 1)}>Nach oben</Btn>
          <Btn disabled={i === rows.length - 1} onClick={() => move(i, i + 1)}>Nach unten</Btn>
          <Btn onClick={() => change(rows.filter((_, j) => i !== j))}>Entfernen</Btn></div>
      </div>;
    })}
    <Btn onClick={() => add("{{plant.name}}", "Neuer Baustein")}>Baustein hinzufügen</Btn>
    {chapter?.description.chapter && <Btn onClick={() => add(chapter.description.chapter, chapter.name)}>Ergänzung aus {chapter.code} als Baustein übernehmen</Btn>}
  </div>;
}

export function Model({ c, d, set }: { c: Chapter; d: Description; set: (d: Description) => void }) {
  const update = (functions: FunctionRow[]) => set({ ...d, functions });
  return <div style={grid}>
    <strong>Funktionsmodell · {c.code}</strong>
    {d.devices.map((item, i) => <div key={i} style={card}>
      <div style={pair}>
        {field("Geräterolle", item.role, role => set({ ...d, devices: d.devices.map((r, j) => j === i ? { ...r, role } : r) }))}
        {field("Kennzeichen", item.tag, tag => set({ ...d, devices: d.devices.map((r, j) => j === i ? { ...r, tag } : r) }))}
      </div>
      <Btn onClick={() => set({ ...d, devices: d.devices.filter((_, j) => j !== i) })}>Bindung entfernen</Btn>
    </div>)}
    <Btn onClick={() => set({ ...d, devices: [...d.devices, { role: "", tag: "" }] })}>Geräterolle binden</Btn>
    {d.functions.map((f, i) => {
      const patch = (fields: Partial<FunctionRow>) => update(d.functions.map((x, j) => i === j ? { ...x, ...fields } : x));
      return <div key={i} style={card}>
        <div style={pair}>
          {field("Schlüssel", f.key, key => patch({ key }))}
          <label style={grid}>Art<select className="sg-input" value={f.kind} onChange={e => patch({ kind: e.target.value as FunctionRow["kind"] })}>{Object.entries(kinds).map(([k, t]) => <option key={k} value={k}>{t}</option>)}</select></label>
        </div>
        <label style={grid}>Datenpunkt<select className="sg-input" value={f.point ?? ""} onChange={e => patch({ point: Number(e.target.value) || null })}>
          <option value="">Keine Bindung</option>
          {c.points.map(p => <option key={p.id} value={p.id}>{p.key} · {p.text}</option>)}
        </select></label>
        <ClauseEditor chapter={c} rows={f.clauses??[]} update={clauses=>patch({clauses})}/>
        <FeedbackEditor row={f} chapter={c} update={feedback => patch({ feedback })} />
        {field("Funktion", f.text, text => patch({ text }), true)}
        {f.kind === "alarm" && field("Priorität", f.priority, priority => patch({ priority }))}
        {field("Wert oder Zeitangabe", f.value, value => patch({ value }))}
        {f.kind === "setpoint" && <div style={pair}>{(["min", "max"] as const).map(k => <label style={grid} key={k}>{k === "min" ? "Minimum" : "Maximum"}<input className="sg-input" type="number" step="any" value={f[k] ?? ""} onChange={e => patch({ [k]: e.target.value === "" ? null : Number(e.target.value) })} /></label>)}</div>}
        <Btn onClick={() => update(d.functions.filter((_, j) => i !== j))}>Funktion entfernen</Btn>
      </div>;
    })}
    <Btn onClick={() => update([...d.functions, { key: "", kind: "mode", point: null, text: "", priority: "", value: "", min: null, max: null }])}>Funktion hinzufügen</Btn>
  </div>;
}

export function Texts({ c, d, set }: { c: Chapter; d: Description; set: (d: Description) => void }) {
  return <div style={grid}>
    <label><input type="checkbox" checked={d.excerpt} onChange={e => set({ ...d, excerpt: e.target.checked })} /> Textauszug auf verknüpften Blättern anzeigen</label>
    {field("Eigene Ergänzung mit Platzhaltern", d.chapter, chapter => set({ ...d, chapter }), true)}
    {c.paragraphs.filter(p => p.key !== "@chapter").map(p => {
      const own = d.edits[p.key];
      const reset = () => { const edits = { ...d.edits }; delete edits[p.key]; set({ ...d, edits }); };
      const edit = (text: string, original = p.generated, version = p.version) => set({ ...d, edits: { ...d.edits, [p.key]: { text, original, version } } });
      return <div key={p.key} style={card}>
        <strong>{p.title} · {p.tags.join(", ")}</strong>
        {own ? <>
          {field("Eigener Absatz", own.text, text => edit(text, own.original, own.version), true)}
          {p.stale && <><b style={{ color: "var(--danger)" }}>Veraltet</b><span>Bisher · {own.original}</span><span>Neu · {p.generated || "Quelle entfallen"}</span>
            {p.version > 0 && <Btn onClick={() => edit(own.text)}>Eigenen Text bestätigen</Btn>}</>}
          <Btn onClick={reset}>Eigenen Text entfernen</Btn>
        </> : <><span>{p.generated}</span><Btn onClick={() => edit(p.generated)}>Selbst schreiben</Btn></>}
      </div>;
    })}
  </div>;
}

function FeedbackEditor({ row, chapter, update }: { row: FunctionRow; chapter: Chapter; update: (feedback?: Feedback) => void }) {
  const value = row.feedback;
  if (!value) return <Btn onClick={() => update({ version: 1, command: 0, observed: 0, indication: 0, condition: "command_on", source: "", delay: null, unresolved: [] })}>Rückmeldeüberwachung hinzufügen</Btn>;
  const patch = (change: Partial<Feedback>) => update({ ...value, ...change });
  const unit = value.delay ? Object.keys(value.delay)[0] : "seconds";
  const duration = value.delay ? Object.values(value.delay)[0] : 0;
  const roles = { command: "Befehl", observed: "Rückmeldung", indication: "Störmeldung" };
  return <fieldset style={grid}><legend>Rückmeldeüberwachung</legend>
    {(Object.keys(roles) as (keyof typeof roles)[]).map(role =>
      <label key={role} style={grid}>{roles[role]}<select className="sg-input" value={value[role]} onChange={e => patch({ [role]: Number(e.target.value) })}>
        <option value={0}>Datenpunkt wählen</option>
        {chapter.points.map(p => <option key={p.id} value={p.id}>{p.key} · {p.text}</option>)}
      </select></label>)}
    <label style={grid}>Bedingung<select className="sg-input" value={value.condition} onChange={e => patch({ condition: e.target.value as Feedback["condition"] })}>
      <option value="command_on">Einschaltbefehl</option><option value="command_off">Ausschaltbefehl</option>
    </select></label>
    <div style={pair}>
      <label style={grid}>Wartezeit<input className="sg-input" type="number" min="1" value={duration || ""} onChange={e => patch({ delay: e.target.value ? { [unit]: Number(e.target.value) } : null })} /></label>
      <label style={grid}>Einheit<select className="sg-input" disabled={!value.delay} value={unit} onChange={e => patch({ delay: { [e.target.value]: duration } })}>
        <option value="milliseconds">Millisekunden</option><option value="seconds">Sekunden</option><option value="minutes">Minuten</option>
      </select></label>
    </div>
    {field("Quelle", value.source, source => patch({ source }))}
    {field("Offene Fragen (eine pro Zeile)", value.unresolved.join("\n"), text => patch({ unresolved: text ? text.split("\n") : [] }), true)}
    <Btn onClick={() => update()}>Überwachung entfernen</Btn>
  </fieldset>;
}

function ClauseEditor({chapter,rows,update}:{chapter:Chapter;rows:Clause[];update:(rows:Clause[])=>void}) {
  const options=chapter.points.map(p=><option key={p.id} value={p.id}>{p.key} · {p.text}</option>);
  return <details>
    <summary>Funktionsbedingungen ({rows.length}) · Steuerungsverhalten ungeprüft</summary>
    {rows.map((row,i)=>{
      const change=(part:Partial<Clause>)=>update(rows.map((v,j)=>i===j?{...v,...part}:v));
      const unit=Object.keys(row.delay??{})[0]??"seconds";
      return <fieldset key={i} style={grid}>
        <label>Art <select value={row.kind} onChange={e=>change({kind:e.target.value as Clause["kind"]})}>
          {Object.entries(requirements).map(([key,name])=><option key={key} value={key}>{name}</option>)}
        </select></label>
        <label>Quelle <input className="sg-input" value={row.source} onChange={e=>change({source:e.target.value})}/></label>
        <label>Erwartung <input className="sg-input" value={row.expected} onChange={e=>change({expected:e.target.value})}/></label>
        <label>Signal <select value={row.signal??""} onChange={e=>change({signal:Number(e.target.value)||null})}><option value="">Offen</option>{options}</select></label>
        <label style={grid}>Abhängige Signale<select multiple value={row.depends_on.map(String)} onChange={e=>change({depends_on:Array.from(e.target.selectedOptions,o=>Number(o.value))})}>{options}</select></label>
        <label>Verzögerung ({unit}) <input type="number" min={1} step={1} value={row.delay?.[unit]??""} onChange={e=>change({delay:e.target.value?{[unit]:Number(e.target.value)}:null})}/></label>
        <Btn onClick={()=>update(rows.filter((_,j)=>i!==j))}>Bedingung entfernen</Btn>
      </fieldset>;
    })}
    <Btn onClick={()=>update([...rows,{kind:"enable",source:"",expected:"",signal:null,depends_on:[],delay:null}])}>Bedingung hinzufügen</Btn>
  </details>;
}
