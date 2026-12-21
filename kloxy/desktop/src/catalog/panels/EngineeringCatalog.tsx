import { desktopClient } from "../../desktopClient";
import { useEffect, useState } from "react";
import { Btn, Win } from "../../project/projectUi";
import { WIN_H, WIN_W } from "./shared";

const invoke = desktopClient<{
  "catalog_edit :: engineering :: Entry": { kind: "profile" | "plant"; data: Plant | Profile };
}, {
  "engineering_entries": Catalog;
  "engineering_check": Check;
}>();

type Option = {key:string; label:string; default?:string; choices?:string[]};
type Unit = {interface?:unknown; draft?:string;code:string; name?:string; aggregate_type:string; count?:number; article?:string; bus_article?:string;
  connection_option?:string; when?:{param:string;equals:string[]}};
type Point = {key:string; function:string; text:string; address:string; data_type?:string; scale?:string};
type Base = {id:string; name:string; version:number; note?:string};
type Plant = Base & {options?:Option[]; aggregates?:Unit[]};
type Profile = Base & {bus:string; values?:Point[]; supply_ma?:number};
type Catalog = {plants:Plant[]; profiles:Profile[]; types:string[]};
type Check = {version:number|null; errors:boolean; issues:string[]};
const empty = ():Plant => ({id:"",name:"",version:0});
const csv = (s:string) => s.split(",").map(x=>x.trim());
const row = {display:"flex",flexWrap:"wrap",gap:8,alignItems:"end",marginBottom:10} as const;

export function EngineeringCatalog({back}:{back:()=>void}) {
  const [all, setAll]=useState<Catalog>({plants:[],profiles:[],types:[]});
  const [data,set]=useState<Plant|Profile>(empty);
  const [info,report]=useState("");
  const [busy,wait]=useState(false);
  const load=async()=>setAll(await invoke("engineering_entries"));
  useEffect(()=>{void load().catch(e=>report(String(e)));},[]);
  const profile="bus" in data;
  const change=(part:Partial<Plant & Profile>)=>{set({...data,...part}); report("");};
  const submit=async(save:boolean)=>{
    wait(true);
    try {
      const payload=profile?data:{...data,aggregates:data.aggregates?.map(({draft,...unit})=>draft===undefined?unit:{...unit,interface:draft.trim()?JSON.parse(draft):undefined})};
      const result=await invoke("engineering_check",{entry:{kind:profile?"profile":"plant",data:payload},save});
      report([result.version ? "Gespeichert · Version "+result.version : result.errors?"Bitte korrigieren":"Prüfung bestanden",...result.issues].join(" · "));
      if(result.version){set({...data,version:result.version});await load();}
    } catch(e){report(String(e));} finally{wait(false);}
  };
  const field=(label:string,value:string|number|undefined,edit:(s:string)=>void,list?:string)=>
    <label>{label}<input className="sg-input" style={{width:150,display:"block"}} value={value??""} list={list} onChange={e=>edit(e.target.value)}/></label>;
  function rows<T>(items:T[],update:(r:T[])=>void,blank:T,label:string,fields:(item:T,edit:(v:Partial<T>)=>void)=>React.ReactNode){
    return <section>{items.map((item,i)=><div key={i} style={row}>
      {fields(item,v=>update(items.map((o,j)=>i===j?{...o,...v}:o)))}
      <Btn onClick={()=>update(items.filter((_,j)=>j!==i))}>Entfernen</Btn>
    </div>)}<Btn onClick={()=>update([...items,blank])}>+ {label}</Btn></section>;
  }
  return <Win title="Anlagentypen und Geräteprofile" width={WIN_W} height={WIN_H} onClose={back}
    footer={<><Btn onClick={back}>Zurück</Btn><Btn disabled={busy} onClick={()=>void submit(false)}>Prüfen</Btn>
      <Btn primary disabled={busy} onClick={()=>void submit(true)}>Speichern</Btn></>}>
    <fieldset disabled={busy} style={{overflow:"auto",border:0,padding:16}}>
      <div style={row}>
        <select className="sg-input" value="" aria-label="Eintrag laden" onChange={e=>{
          const entry=[...all.plants,...all.profiles][Number(e.target.value)]; if(entry){set(entry);report("");}
        }}><option value="" disabled>Eintrag laden …</option>
          {[...all.plants,...all.profiles].map((o,i)=><option key={i} value={i}>{"bus" in o?"Profil":"Anlage"} · {o.name} ({o.id})</option>)}
        </select>
        <Btn onClick={()=>{set(empty()); report("");}}>Neuer Anlagentyp</Btn>
        <Btn onClick={()=>{set({...empty(),bus:"modbus-rtu"}); report("");}}>Neues Geräteprofil</Btn>
      </div>
      <div role="status">{info}</div>
      <div style={row}>{data.version ? <strong>{data.id}</strong>:field("Kennung",data.id,id=>change({id}))}
        {field("Bezeichnung",data.name,name=>change({name}))}{field("Notiz",data.note,note=>change({note}))}</div>
      <datalist id="eng-types">{all.types.map(id=><option key={id} value={id}/>)}</datalist>
      {profile ? <>
        <div style={row}>{field("Bus",data.bus,bus=>change({bus}))}{field("Strom (mA)",data.supply_ma,v=>change({supply_ma:Number(v)}))}</div>
        <h3>Register und Werte</h3>
        {rows<Point>(data.values??[],values=>change({values}),{key:"",function:"X",text:"",address:""},"Wert",(o,edit)=><>
          {field("Schlüssel",o.key,key=>edit({key}))}{field("Text",o.text,text=>edit({text}))}
          <label>Funktion<select className="sg-input" value={o.function} onChange={e=>edit({function:e.target.value})}>
            {["A","B","R","S","X","Y"].map(f=><option key={f}>{f}</option>)}</select></label>
          {field("Adresse",o.address,address=>edit({address}))}{field("Datentyp",o.data_type,data_type=>edit({data_type}))}
          {field("Skalierung",o.scale,scale=>edit({scale}))}</>)}
      </>:<>
        <h3>Optionen</h3>
        {rows<Option>(data.options??[],options=>change({options}),{key:"",label:""},"Option",(o,edit)=><>
          {field("Schlüssel",o.key,key=>edit({key}))}{field("Bezeichnung",o.label,label=>edit({label}))}
          {field("Werte mit Komma",o.choices?.join(","),v=>edit({choices:v?csv(v):[]}))}
          {field("Vorgabe",o.default,v=>edit({default:v||undefined}))}</>)}
        <h3>Aggregate</h3>
        {rows<Unit>(data.aggregates??[],aggregates=>change({aggregates}),{code:"",aggregate_type:"",count:1},"Aggregat",(o,edit)=><>
          {field("Code",o.code,code=>edit({code}))}{field("Typ",o.aggregate_type,aggregate_type=>edit({aggregate_type}),"eng-types")}
          {field("Name",o.name,name=>edit({name}))}{field("Anzahl",o.count,v=>edit({count:Number(v)}))}
          {field("Artikel",o.article,article=>edit({article}))}{field("Busartikel",o.bus_article,bus_article=>edit({bus_article}))}
          <label>Geprüfte Schnittstelle (JSON)<textarea className="sg-input" value={o.draft??JSON.stringify(o.interface??null)?.replace(/^null$/,"")} onChange={e=>edit({draft:e.target.value})} placeholder='{"role":"fan","type_version":1,"typical":"","typical_version":1,"variant":"","article_version":1,"pins":{},"ranges":{},"ports":[],"example":"","reviewed_by":""}'/></label>
          {field("Anschlussoption",o.connection_option,v=>edit({connection_option:v||undefined}))}
          {field("Nur bei Option",o.when?.param,param=>edit({when:param?{param,equals:o.when?.equals??[]}:undefined}))}
          {o.when && field("Werte mit Komma",o.when.equals.join(","),v=>edit({when:{param:o.when!.param,equals:csv(v)}}))}</>)}
      </>}
    </fieldset>
  </Win>;
}
