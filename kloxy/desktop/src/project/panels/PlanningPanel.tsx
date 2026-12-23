import { useEffect, useState } from "react";
import type { PlantTypeOut } from "../engineering";
import { proj } from "../ipc";
import { afterChange, Btn, Note, Win } from "../projectUi";
import { decisionOrder, fields, kinds, parsePlanning, parseRoomSchedule, planningLine, scheduleHeader, scheduleLimit, statuses, targets, type Action, type View } from "../planning";
import "./planning.css";

const example = "K;Raumtyp;Klassenzimmer;24\nK;Kühlung;Ja;Bestätigt\nK;Sensor;CO₂;Bestätigt\nH;Anlage;Heizgruppe\nP;Pumpe;Umwälzpumpe;H\nP;Leistung;1,5;Vorgeschlagen";
const label = (key: string) => fields[key as keyof typeof fields] || key;

/** Show only the changes whose bound equipment actually occurs on this sheet. */
function SheetChanges({ view }: { view: View }) {
  return Object.entries(view.sheets).map(([page, objects]) => {
    const rows = view.impact.changes.flatMap(({ id, before, after }) => {
      const binding = after.binding ?? before?.binding;
      if (!binding || !objects.includes(binding)) return [];
      const keys = new Set([...Object.keys(before?.fields ?? {}), ...Object.keys(after.fields)]);
      return [...keys].flatMap(key => {
        const old = before?.fields[key], next = after.fields[key];
        if (JSON.stringify(old) === JSON.stringify(next)) return [];
        const describe = (d: typeof next | undefined) =>
          d ? [d.selected.value ?? "–", d.selected.unit, statuses[d.status]].filter(v => v !== "").join(" ") : "–";
        return [<li key={JSON.stringify([id,key])}>{id} · {label(key)} · {describe(old)} → {describe(next)}</li>];
      });
    });
    return rows.length ? <section key={page} id={`planning-sheet-${page}`} aria-label={`Blatt ${page}`}>
      <strong>Blatt {page}</strong>
      <ul>{rows}</ul>
    </section> : null;
  });
}

function Catalogue({ insert }: { insert: (text:string)=>void }) {
  const [types, setTypes] = useState<PlantTypeOut[]>([]);
  const [current, choose] = useState("");
  const [error, fail] = useState("");
  const type = types.find(t=>t.id===current);
  return <details onToggle={e=>{
    if (e.currentTarget.open && !types.length) void proj.engineeringPlantTypes().then(setTypes).catch(e=>fail(String(e)));
  }}>
    <summary>Firmenkatalog · Optionen und Vorgaben vergleichen</summary>
    {error && <Note>{error}</Note>}
    <select aria-label="Anlagentyp" value={current} onChange={e=>choose(e.target.value)}>
      <option value="">Anlagentyp wählen</option>
      {types.map(t=><option key={t.id} value={t.id}>{t.name} · {t.id}</option>)}
    </select>
    {type && <section>
      <p>{type.aggregates.join(" · ")}</p>
      {type.options.map(o=><p key={o.key}><b>{o.label}</b> ({o.key}) · {o.choices.join(" / ")} · Vorgabe {o.default || "offen"}</p>)}
      <Btn onClick={()=>insert(["Kennung","Erstellen","Anlagencode",type.id,type.options.map(o=>o.key+"="+o.default).join(","),"Gerätekennung=Tag"].join(";"))}>Erstellung vorbereiten</Btn>
    </section>}
  </details>;
}

const sourceTemplate = {document:"",version:"",location:"",author:""};
const serviceProfile = {source:sourceTemplate,reviewed_by:"",equipment:{},points:null,minutes:null,cost_cents:null};
const budget = {limit:null,reserve:null};
const samples = {
  rooms: {room_type:"",service:"cooling",individual:serviceProfile,shared:serviceProfile},
  selection: {item:"",purpose:"protection",reviewed_by:"",inputs:{voltage:{value:null,unit:"V",source:sourceTemplate}},
    rows:[{purpose:"protection",source:sourceTemplate,reviewed_by:"",limits:{power:{unit:"kW",min:null,max:null},voltage:{unit:"V",min:null,max:null}},article:"",alternatives:[],unchecked:[]}]},
  capacity: {source:"",station:null,spare_channels:null,modules:budget,cabinet_mm:budget,terminals:budget,supply_ma:budget,bus:budget,
    installed_mm:null,installed_ma:null,installed_terminals:null,per_channel_terminals:null,per_channel_ma:null,cards:{},nodes:{}}
};
function Study(){
  const [input,change]=useState("");
  const [output,show]=useState("");
  const [busy,wait]=useState(false);
  async function compare(){
    wait(true);
    try {
      const reply=await proj.planning({study:JSON.parse(input)});
      if ("study" in reply) show(JSON.stringify(reply.study,null,2));
    } catch(e){show(String(e));} finally{wait(false);}
  }
  return <details><summary>Varianten prüfen · ohne Änderungen</summary>
    <p>Geprüfte Profile als JSON eingeben. Vergleich für Räume (rooms), Auswahl (selection) oder Station (capacity). Vorläufig, keine Freigabe.</p>
    <label>Vorlage laden <select disabled={busy} value="" onChange={e=>{
      const kind=e.target.value as keyof typeof samples;
      if(kind){change(JSON.stringify({kind,data:samples[kind]},null,2));show("");}
    }}><option value="">Auswählen</option><option value="rooms">Raumversorgung</option><option value="selection">Geräteauswahl</option><option value="capacity">Stationskapazität</option></select></label>
    <textarea rows={14} style={{width:"100%"}} aria-label="Vergleich" disabled={busy} value={input} onChange={e=>{change(e.target.value);show("");}} placeholder='{"kind":"rooms","data":{}}'/>
    <Btn disabled={busy||!input} onClick={()=>void compare()}>Vergleichen</Btn>
    <pre>{output}</pre>
  </details>;
}

export function PlanningPanel({ back, selected, choose }: { back: () => void; selected?: string; choose?:(id:string)=>void }) {
  const [view, show] = useState<View>();
  const [pending, preview] = useState<Action[]>([]);
  const [text, write] = useState("");
  const [source, setSource] = useState({document:"Gespräch",version:"1",author:"",location:"Zeile"});
  const [target, select] = useState("brief");
  const [query, search] = useState("");
  const [status, filter] = useState("");
  const [blocking, blockers] = useState(false);
  const [busy, wait] = useState(false);
  const [error, fail] = useState("");
  const [limit, expand] = useState(50);
  const [revision, base] = useState("");
  const snapshot = view?.snapshot;
  const questions = decisionOrder(snapshot?.readiness.questions ?? [],selected,snapshot?.items);
  const frozen = pending.length > 0;
  const match = (s: unknown) => JSON.stringify(s).toLowerCase().includes(query.toLowerCase());

  async function run(actions: Action[], apply = false, goal = target) {
    wait(true);
    fail("");
    try {
      const reply = await proj.planning({revision,actions,target:goal},apply ? view?.token : undefined);
      if ("study" in reply) throw Error("Unerwarteter Vergleich");
      if ("result" in reply) {
        await afterChange(reply.result);
        write("");
        preview([]);
        show(undefined);
        await run([]);
      } else {
        if (!actions.length) base(reply.snapshot.revision);
        show(reply);
        preview(actions);
        select(goal);
        expand(50);
      }
    } catch(e) { fail(String(e)); } finally { wait(false); }
  }
  useEffect(() => { void run([]); }, []);
  async function loadRooms(file: File) {
    wait(true);
    fail("");
    try {
      if (file.size > scheduleLimit) throw Error("Raumliste zu gross (maximal 256 KiB).");
      const contents = new TextDecoder("utf-8", { fatal: true }).decode(await file.arrayBuffer());
      const origin = { ...source, document: file.name, location: "Zeile" };
      const actions = parseRoomSchedule(contents, origin);
      setSource(origin);
      await run(actions);
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  }

  function editLine(...args: Parameters<typeof planningLine>) {
    try { write(planningLine(...args)); } catch (e) { fail(String(e)); }
  }

  function parse() {
    try { void run(parsePlanning(text,source)); } catch(e) { fail(String(e)); }
  }
  const review = (id:string,key:string,choice:unknown) => void run([{op:"review",id,key,choice}]);
  const open = questions.filter(q => (!blocking || q.blocker) && match(q) && (!status || (q.key && (snapshot?.items[q.id]?.fields[q.key]?.status ?? "open")===status)));
  const rows = Object.entries(snapshot?.items ?? {}).flatMap(([id,item]) => {
    const inherited = item.kind === "room" && item.parent ? snapshot?.items[item.parent]?.fields : undefined;
    const all = {...inherited,...item.fields};
    const keys = Object.keys(all);
    return (keys.length ? keys : [""]).flatMap(key => {
      const d = all[key];
      if (status && (d?.status ?? "open") !== status) return [];
      if (blocking && !questions.some(q=>q.blocker && (q.id===id || q.affected.includes(id)) && (!q.key || q.key===key))) return [];
      if (!match([id,item.name,item.origin,d,snapshot?.names[id]])) return [];
      return [{id,item,key,d,own:Object.hasOwn(item.fields,key)}];
    });
  });
  return <Win title={"Anlagenplanung" + (frozen ? " · Vorschau" : "")} width={1120} height={760} error={error} onClose={back} footer={<>
    <Btn disabled={busy} onClick={back}>Zurück</Btn>
    <Btn disabled={busy} onClick={()=>void run([])}>{frozen?"Verwerfen":"Aktualisieren"}</Btn>
    {frozen ? <Btn id="planning-apply" primary disabled={busy} onClick={()=>void run(pending,true)}>Änderungen übernehmen</Btn>
      : <Btn id="planning-preview" primary disabled={busy||!text.trim()||!snapshot} onClick={parse}>Vorschau</Btn>}
  </>}>
    <div className="sg-planning">
      <div id="planning-decisions" role="group" aria-label="Planungsentscheidungen" aria-busy={busy} className="sg-plan-tools">
        <select aria-label="Ergebnis" value={target} disabled={busy||frozen} onChange={e=>void run([],false,e.target.value)}>{Object.entries(targets).map(([v,l])=><option key={v} value={v}>{l}</option>)}</select>
        <input id="planning-search" aria-label="Kennung oder Quelle" placeholder="Kennung oder Quelle" value={query} onChange={e=>search(e.target.value)}/>
        <select aria-label="Status" value={status} onChange={e=>filter(e.target.value)}><option value="">Alle Status</option>{Object.entries(statuses).map(([v,l])=><option key={v} value={v}>{l}</option>)}</select>
        <label><input type="checkbox" checked={blocking} onChange={e=>blockers(e.target.checked)}/> Nur Blocker</label>
        <strong role="status">{questions.filter(q=>q.blocker).length} Blocker · {questions.length} Prüfungen</strong>
      </div>
      {frozen && view ? <section>
        {pending.some(a => a.op === "match") && <p>Raumzuordnungen zur Prüfung · {pending.filter(a => a.op === "match").length}</p>}
        <strong>{view.impact.changes.length} Änderungen · Betroffen {view.impact.affected.join(", ") || "–"}</strong>
        <p>Abweichungen erhalten {view.impact.preserved.join(", ") || "–"}</p>
        {view.lists.length > 0 && <p>Listen · {view.lists.join(", ")}</p>}
        {Object.entries(view.traces).map(([id, trace]) => <p key={id}>
          {trace.tag} ({id}) · Blätter {trace.pages.join(", ") || "–"} · {trace.gaps.length} offene Nachweise
        </p>)}
        <SheetChanges view={view} />
        <p>{view.impact.checks.join(" · ")}</p>
        <details><summary>Vorher und nachher · Geräte, Datenpunkte, I/O und Blätter</summary>
          <pre>{JSON.stringify({...view.impact,io:view.io,sheets:view.sheets,traces:view.traces},null,2)}</pre>
        </details>
      </section> : <>
        <div className="sg-plan-tools">{Object.entries({document:"Quelle",version:"Version",location:"Fundstelle",author:"Autor"}).map(([k,l])=>
          <label key={k}>{l} <input disabled={busy} value={source[k as keyof typeof source]} onChange={e=>setSource({...source,[k]:e.target.value})}/></label>)}</div>
        <details>
          <summary>Raumliste einlesen</summary>
          <p>UTF-8 mit Strichpunkt oder Tabulator. Version und Autor oben eintragen. Der Dateiname wird als Quelle verwendet.</p>
          <code>{scheduleHeader}</code>
          <p>Bestehenden Raumtyp und stabile Kennungen verwenden. Leere Felder behalten den bisherigen Stand. Einträge werden zuerst als Vorschau angezeigt.</p>
          <label>Raumliste auswählen <input type="file" accept=".csv,.tsv,.txt"
            disabled={busy || !snapshot || !!text.trim() || !source.author.trim() || !source.version.trim()}
            onChange={e => {
              const file = e.currentTarget.files?.[0];
              e.currentTarget.value = "";
              if (file) void loadRooms(file);
            }}/></label>
        </details>
        <Catalogue insert={write}/>
        <Study key={revision}/>
        <textarea disabled={busy} rows={5} aria-label="Planungszeilen" value={text} placeholder={example} onChange={e=>write(e.target.value)} onKeyDown={e=>{if(e.ctrlKey && e.key==="Enter" && !busy)parse();}}/>
        <details><summary>Excel einfügen oder mit Strichpunkt trennen · Strg + Enter für Vorschau</summary>
          <p>Kennung · Art · Name · übergeordnete Kennung oder Anzahl beim Raumtyp. Arten {Object.values(kinds).join(", ")}.</p>
          <p>Kennung · Feld · Wert · Status · Begründung · Fundstelle. Felder {Object.values(fields).join(", ")}. Leistung in W oder kW, ohne Einheit in kW. «Erben» entfernt eine Raumabweichung.</p>
          <pre>{example + "\nR;Raum;Zimmer 1;K\nR;IFC;GlobalId\nR;Kühlung;;Nicht zutreffend;Ungekühlt\nK;Anzahl;25\nK;Versorgung;H;space:5,space:6\nH;Zuordnung;plant:1\nH;Erstellen;H01;Typ;Option=Wert;P=PU001"}</pre>
        </details>
      </>}
      {!!view?.functions.length && <details><summary>Funktionsnachweise · Steuerungsverhalten ungeprüft</summary><pre>{JSON.stringify(view.functions,null,2)}</pre></details>}
      {Object.entries(snapshot?.counts ?? {}).map(([id,c])=><p key={id}><b>{id}</b> · {c.assigned} von {c.planned} zugeordnet · {c.remaining} verbleibend · {c.excess} über Soll</p>)}
      <details open={blocking || !!selected}><summary id="planning-questions">Offene Entscheidungen ({open.length})</summary>
        {open.slice(0,limit).map((q,i)=><section key={[q.id,q.key,i].join("-")} tabIndex={0}
          aria-label={q.id+" "+q.action}
          onKeyDown={event=>{
            if(event.currentTarget!==event.target)return;
            const next=event.key==="ArrowDown"?event.currentTarget.nextElementSibling:event.key==="ArrowUp"?event.currentTarget.previousElementSibling:null;
            if(next instanceof HTMLElement && next.tagName==="SECTION"){
              event.preventDefault();
              next.focus();
            }
          }}>
          <strong>{q.blocker?"Blockiert · ":""}{q.id} {q.key && label(q.key)} · {q.action}</strong> {q.deferred && " · Zurückgestellt"} · {q.source.document} {q.source.version} · {q.affected.length} betroffen
          <div>{[...new Set([q.id,...q.affected])].map(id=>{
            const bound=snapshot?.items[id]?.binding ?? id;
            return choose && /^(aggregate|data_point):/.test(bound)
              ? <Btn key={id} disabled={busy||frozen||!!text.trim()} onClick={()=>choose(bound)}>{id} · {bound}</Btn>
              : <span key={id}> {id} </span>;
          })}</div>
          {q.choices.map(c=><div key={c.value}>{c.value} · {c.consequence} · Ausschlussgrund · {c.reject_if}
            {q.key && !frozen && <Btn disabled={busy} onClick={()=>q.key && editLine(q.id,label(q.key),c.value,"","Vorgeschlagen")}>Vergleichen</Btn>}</div>)}
          {q.key && !frozen && <Btn id={`decision-${encodeURIComponent(q.id)}-${q.key}-${q.deferred ? "resume" : "review"}`} disabled={busy} onClick={()=>q.key && (snapshot?.items[q.id]?.fields[q.key] ? review(q.id,q.key,q.deferred?"reopen":"defer") : editLine(q.id,label(q.key),null,"","Offen"))}> {q.deferred?"Wieder öffnen":snapshot?.items[q.id]?.fields[q.key]?"Zurückstellen":"Erfassen"}</Btn>}
        </section>)}
        {open.length>limit && <Btn onClick={()=>expand(limit+50)}>Weitere Entscheidungen</Btn>}
      </details>
      {!rows.length && <Note>Keine passenden Einträge.</Note>}
      <table><thead><tr>{["Kennung","Feld","Wert","Status","Quelle","Entscheid"].map(h=><th key={h}>{h}</th>)}</tr></thead>
        <tbody>{rows.slice(0,limit).map(({id,item,key,d,own})=>{
          const s = d?.selected.source ?? item.origin;
          return <tr key={JSON.stringify([id,key])}>
            <td><b>{id}</b> · {snapshot?.names[id] || item.name}<br/>{kinds[item.kind]} {item.binding}</td>
            <td>{!frozen && key ? <Btn disabled={busy} onClick={()=>editLine(id,label(key),d?.selected.value ?? null,d?.selected.unit ?? "",d?.selected.value == null ? "Offen" : "Bestätigt")}>{label(key)}</Btn> : label(key)}{!own && key && " · von "+item.parent}</td>
            <td>{String(d?.selected.value ?? "–")} {d?.selected.unit}</td>
            <td>{statuses[d?.status ?? "open"]} {d?.reason} {d?.reviewed_by}</td>
            <td>{s.document} · {s.version} · {s.location} · {s.author}
              {!!d?.corroborations?.length && <details>
                <summary>Weitere Belege ({d.corroborations.length})</summary>
                {d.corroborations.map((c,i)=><div key={i}>{String(c.value)} {c.unit} · {c.source.document} · {c.source.version} · {c.source.location} · {c.source.author}</div>)}
              </details>}
            </td>
            <td>{d && own && !frozen && <>
              {["default","proposed","conflict"].includes(d.status) && <Btn disabled={busy} onClick={()=>review(id,key,{accept:0})}>Behalten</Btn>}
              {d.status==="proposed" && <Btn disabled={busy} onClick={()=>review(id,key,{reject:0})}>Ablehnen</Btn>}
              {d.alternatives.map((a,i)=><div key={i}>{String(a.value)} {a.unit} · {a.source.document} {a.source.version} {a.source.location}
                <Btn disabled={busy} onClick={()=>review(id,key,{accept:i+1})}>Annehmen</Btn>
                <Btn disabled={busy} onClick={()=>review(id,key,{reject:i+1})}>Ablehnen</Btn></div>)}
              {!!d.rejected.length && <Btn disabled={busy} onClick={()=>review(id,key,"reopen")}>Erneut prüfen</Btn>}
            </>}</td>
          </tr>;
        })}</tbody>
      </table>
      {Math.max(rows.length,open.length)>limit && <Btn onClick={()=>expand(limit+50)}>Weitere 50</Btn>}
    </div>
  </Win>;
}
