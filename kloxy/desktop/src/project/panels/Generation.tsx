import { PlanningCard } from "../../ai/chat/PlanningCard";
import { useUi } from "../../state";
import { useEffect, useState } from "react";
import { open, confirm } from "@tauri-apps/plugin-dialog";
import { desktopClient } from "../../desktopClient";
import { afterChange, Btn, Section, Win } from "../projectUi";

const invoke = desktopClient<{
  "ObjectId": string;
  "kxcore :: engineering_typicals :: SavedTypical": Preview;
  "kxcore :: engineering :: Takeover": {message:string;stations:number;channels:number;wired:number;bus_devices:number;bus_points:number;plants:number;open:string[]};
}, {
  "generation_overview": Overview;
  "generation_run": Run;
  "generation_preview": ChangePlan;
}>();

type Overview = {
  blockers:Record<string,string>;
  segments:[string,string][];
  plants: {code:string; name:string; state:string; parts:number; lacking:number}[];
  coverage:{aggregate:string; tag:string; typical:string|null; connection:string}[];
  plan:{sheets:{number:number; title:string; plant:string}[];unplaced:{tag:string; why:string}[]};
  bus:{text:string}[];
  addresses:{segment:string;position:number;device:string;address:string}[];
};
const decisions = {
  draw: "Neu zeichnen", redraw: "Aktualisieren", remove: "Entfernen",
  stays_deleted: "Gelöscht lassen", keep_hand_change: "Handänderung behalten",
  conflict: "Konflikt prüfen", keep_asked_away: "Geändertes Teil behalten"
};
type Version = { version: number; equipment: Record<string, string> } | null;
type ChangePlan = {
  token: string;
  notes: string[];
  changes: {
    plant: string;
    action: {aggregate:string;typical:string;part:string;what:keyof typeof decisions};
    before: Version;
    after: Version;
  }[];
};
function describe(version: Version) {
  if (!version) return "–";
  return ["Version " + version.version, ...Object.values(version.equipment)].join(" · ");
}
type Preview = {typical:string;objects:number;file:string;proposals:{key:string;template:string}[]};
type Issue = {kind:string; object:string; part:string; sheet:number|null; message:string; needs_review:boolean};
type Run = Parameters<typeof afterChange>[0] & {findings?:string[];bus?:Overview["bus"];overviews?:number[];plants:{code:string;left:string|null;review:Issue[];done?:{
  assigned:number; drawn:unknown[];sheets:number[]}}[]};
export function Generation({back,macros}:{back:()=>void;macros?:()=>void}){
  const planning = useUi(s => s.ai?.sessions.find(session => session.id === (s.ai?.proposal?.session ?? s.aiTask))?.planning);
  const [data,set]=useState<Overview>();
  const [name,rename]=useState("");
  const [aggregate,select]=useState("");
  const [preview,show]=useState<Preview>();
  const [error,fail]=useState("");
  const [plan, setPlan] = useState<{code: string|null; preview: ChangePlan}>();
  const [busy,wait]=useState(false);
  const [messages,report]=useState<string[]>([]);
  const load=async()=>set(await invoke("generation_overview"));
  useEffect(()=>{void load().catch(e=>fail(String(e)));},[]);
  async function run(action:()=>Promise<void>){
    wait(true);fail("");
    try{await action();await load();}catch(e){fail(String(e));}finally{wait(false);}
  }
  const update=(code:string|null,segment:string|null,renumber=false)=>run(async()=>{
    if(renumber && !await confirm("Alle bestehenden Geräteadressen dieses Segments neu vergeben?"))return;
    report([await invoke("generation_update",{code,segment,renumber})]);
    window.dispatchEvent(new Event("kloxy-project"));
  });
  const draw=(code:string|null)=>run(async()=>{
    setPlan(undefined);
    const next = await invoke("generation_preview",{code});
    setPlan({code,preview:next});
  });
  const apply=(code:string|null,token:string)=>run(async()=>{
    const directory=code?null:await open({directory:true,title:"Ziel für Projektlisten wählen oder abbrechen, um nur zu zeichnen"});

    const result=await invoke("generation_run",{code,directory,token});
    setPlan(undefined);
    await afterChange(result);
    const pending=result.plants.flatMap(p=>p.review).filter(i=>i.needs_review).length;
    report([
      result.plants.length+" Anlagen · "+pending+" offene Prüfpunkte an Anlagen",
      ...(result.bus?.length ? ["Offene Busbefunde im Projekt: "+result.bus.length] : []),
      ...(result.findings??[]), ...(result.overviews??[]).map(n=>"Übersicht "+n),
      ...result.plants.flatMap(({code,done,left,review})=>[
        code+" · "+(done ? done.drawn.length+" gezeichnete Teile, "+done.sheets.length+" neue Blätter, "+done.assigned+" neue Kanalzuordnungen" : left),
        ...review.filter(i=>i.kind!=="not_generated").map(i=>[code, i.needs_review?"Prüfen":"Hinweis",i.object,i.part,i.sheet==null?"":"Blatt "+i.sheet,i.message].filter(Boolean).join(" · ")),
      ]),
    ]);
  });
  const capture=(signature="")=>run(async()=>{
    const result=await invoke("generation_capture",{name,aggregate:aggregate||null,signature});
    if(!signature){show(result);return;}
    report(["Gespeichert · "+result.file]);show(undefined);
  });
  return <Win title="Generierung und Bausteine" width={1100} height={680} onClose={back} error={error}
    footer={<><Btn onClick={back}>Zurück</Btn>
    <Btn disabled={busy} onClick={()=>void run(async()=>{
      const r=await invoke("generation_takeover");
      report([r.message,r.plants+" Anlagen · "+r.stations+" Stationen · "+r.channels+" Kanäle · "+r.wired+" neue verdrahtete Datenpunkte · "+r.bus_devices+" abgeglichene Busgeräte · "+r.bus_points+" verknüpfte Buswerte",...r.open]);
      window.dispatchEvent(new Event("kloxy-project"));
    })}>Schema ins Modell übernehmen</Btn><Btn disabled={busy || !data?.plants.length} primary onClick={()=>void draw(null)}>Gesamtes Projekt erzeugen</Btn></>}>
    <div style={{overflow:"auto",padding:16}}>
      <PlanningCard decision={planning} />
      {plan && <section aria-label="Änderungsvorschau">
        <Section>{"Änderungsvorschau · " + (plan.code ?? "Gesamtes Projekt")}</Section>
        {plan.preview.notes.map((note,i)=><p key={i}>{note}</p>)}
        <p>{plan.preview.changes.length} Teile im Vergleich. Handänderungen und manuell gelöschte Teile bleiben geschützt.</p>
        <div style={{maxHeight:260,overflow:"auto"}}>
          {plan.preview.changes.map(({plant,action,before,after},i)=>
            <div key={i}>{plant} · {action.aggregate} · {action.typical} / {action.part}
              <strong> · {decisions[action.what]}</strong>
              <div>Zuletzt erzeugt {describe(before)} → Vorgabe {describe(after)}</div>
            </div>)}
        </div>
        <Btn primary disabled={busy} onClick={()=>void apply(plan.code,plan.preview.token)}>Vorschau übernehmen</Btn>
        <Btn disabled={busy} onClick={()=>setPlan(undefined)}>Abbrechen</Btn>
      </section>}
      {messages.map((m,i)=><div role="status" key={i}>{m}</div>)}
      <Section>Anlagen und Abdeckung</Section>
      {data?.plants.map(p=><details key={p.code} open>
        <summary>{p.code} · {p.name} · {p.state==="released"?"Freigegeben":p.state==="generated"?"Erzeugt":p.state==="complete"?"Vollständig":"Erfasst"} · {p.parts} erzeugte Teile · {p.lacking} fehlende Angaben</summary>
        <Btn disabled={busy||!!p.lacking||p.state==="released"} onClick={()=>void draw(p.code)}>{p.parts?"Neu erzeugen":"Erzeugen"}</Btn>
        {p.state!=="released"&&<>
          <Btn id={`release-${p.code}`} disabled={busy||p.state!=="generated"||!!data.blockers[p.code]} onClick={()=>void update(p.code,null)}>Freigeben</Btn>
          {(p.state!=="generated"||data.blockers[p.code])&&<div role="status" id={`release-blocker-${p.code}`}>Freigabe gesperrt · {data.blockers[p.code]||"Anlage noch nicht erzeugt"}</div>}
        </>}
        {data.coverage.filter(c=>c.tag.startsWith(p.code+".")).map(c=><div key={c.aggregate}>{c.tag} · {c.connection} · {c.typical??"Von Hand zu zeichnen"}</div>)}
      </details>)}
      <Section>Auswahl als Baustein speichern</Section>
      {macros&&<Btn onClick={macros}>Makros und Netze verwalten</Btn>}
      <label>Name<input className="sg-input" value={name} onChange={e=>{rename(e.target.value);show(undefined);}}/></label>
      <label>Vorlage für<select className="sg-input" value={aggregate} onChange={e=>{select(e.target.value);show(undefined);}}>
        <option value="">Ohne Platzhalter</option>
        {data?.coverage.map(c=><option key={c.aggregate} value={c.aggregate}>{c.tag}</option>)}</select></label>
      <Btn disabled={busy||!name.trim()} onClick={()=>void capture()}>Platzhalter prüfen</Btn>
      {preview && <div>{preview.objects} Objekte · {preview.proposals.length} Platzhalter
        {preview.proposals.map(p=><div key={p.key}>{p.key} → {p.template}</div>)}
        <Btn disabled={busy} primary onClick={()=>void capture(preview.typical)}>Als Baustein speichern</Btn></div>}
      <Section>Blattplan</Section>
      {data?.plan.unplaced.map((u,i)=><div key={i}>{u.tag} · {u.why}</div>)}
      {data?.plan.sheets.map(s=><div key={s.number}>{s.number} · {s.plant} {s.title}</div>)}
      <Section>Busprüfung und Adressen</Section>
      {data?.segments.map(([id,label])=><div key={id}>{label}
        <Btn disabled={busy} onClick={()=>void update(null,id)}>Adressen ergänzen</Btn>
        <Btn disabled={busy} onClick={()=>void update(null,id,true)}>Neu nummerieren</Btn></div>)}
      {data?.bus.map((b,i)=><div key={i}>{b.text}</div>)}
      {data?.addresses.map((a,i)=><div key={i}>{a.segment} · {a.position} · {a.device} · {a.address}</div>)}
    </div>
  </Win>;
}
