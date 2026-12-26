export interface AgentPlan { version:1; capability:"advice"; brief:string; request:AdviceRequest }
export interface AgentComparison { version:1; revision:string; briefDigest:string; decision:Advice; question:string|null; published:false; engineeringRelease:false }
export interface DrawingCheck { object:string; field:string; rule:string; status:string }
export interface DrawingReview {
  preset:string; status:"partial"|"blocked"; engineeringRelease:false; list:string
  groups:{plant:string;principle:number;electrical:number;points:string[]}[]
  observed:DrawingCheck[]; pending:DrawingCheck[]; faults:{check:DrawingCheck;expected:unknown;observed:unknown}[]
}
export interface NativeProject {
  revision: string;
  number: string;
  name: string;
  profile: string;
  drawings: {id:number; name:string; bindings:number}[];
  undo: number;
  redo: number;
  changed: boolean;
}

export interface PlanningSource {
  document: string;
  version: string;
  location: string;
  author: string;
}

export type Proposal =
  | { op:"add"; id:string; kind:"plant"|"pump"|"valve"|"fan"|"damper"|"sensor"|"room_device"|"room_type"|"room";
      name:string; parent?:string; quantity?:number; source:PlanningSource }
  | { op:"set"; id:string; key:"communication"|"power"|"actuation"|"medium"|"heating"|"cooling"|"ventilation"|"shading"|"sensor"|"actuator";
      status:"proposed"; evidence:{value:string|number|boolean; unit?:string; source:PlanningSource} };

export interface AssemblyDrawing {
  regeneration?: { drawingPreserved:boolean; templateVersion:number; changes:{key:string; point:string; port:string; base:string; current:string; requested:string; protected:boolean}[] }
  verified: false
  title: string
  groups: { plant:string; principle:number; field:number; points:string[];
    devices:{key:string; tag:string; placement:number; pins:{[name:string]:number}}[] }[]
}

export type Family = "heating"|"ventilation"|"cooling"|"rooms"|"combined"
export type EngineeringIntent =
  | {kind:"measurement";sensor:string;after:string}
  | {kind:"running";command:string;feedback:string}
  | {kind:"demand";output:string;source:string}
export interface PortLabel {key:string;port:string;point:string;text:string}

export type Purpose = "pump"|"valve"|"feeder"|"protection"|"switching"|"cable"
export interface SelectionRow {
  purpose:Purpose; article:string; source:PlanningSource; reviewed_by:string;
  limits:{[quantity:string]:{min:number;max:number;unit:string}};
  alternatives:string[]; unchecked:string[]
}
export interface SelectionInputs {
  item:string; reviewed_by:string;
  inputs:{[quantity:string]:{value:number;unit:string;source:PlanningSource}}
}
export interface PumpVariant {medium:string;row:SelectionRow}
export interface PumpInterface {
  link:"wired"|"bus"
  source:PlanningSource
  signals:Record<string,{direction:"input"|"output";range:string;pin:string}>
}
export type AdviceTarget = "brief"|"principle"|"hardware"|"electrical"|"workshop"
export interface AdviceRequest {
  targets:AdviceTarget[]
  key?:string
  required?:RequiredRole[]
  incomplete?:boolean
  deferred?:string[]
  delegated?:string
  pump?:{
    search:SelectionInputs & {medium:{value:string;source:PlanningSource}; variants:PumpVariant[]}
    required:PumpInterface
    interfaces:Record<string,PumpInterface>
  }
  design?:{
    family:Family; source:PlanningSource; protected?:Record<string,string>; gaps?:string[]
    proposed?:Record<string,string>; basis?:string
  }
}
export interface AdviceDecision {
  kind:"scope"|"inventory"|"equipment"|"field"|"assignment"|"paths"|"quantity"|"release"
  key:string; object:string; action:string; targets:AdviceTarget[]; affected:string[]; deferred:boolean; evidence:unknown
}
export interface Advice {
  revision:string; state:"incomplete"|"resolve"|"assess"|"deferred"; verified:false
  available:AdviceTarget[]; next:AdviceDecision|null; pending?:AdviceDecision[]
  delegated?:string|null; outputs?:Partial<Record<AdviceTarget,ProjectContext["intake"]>>
  screening?:{state:string;action?:string|null;binding:null;candidates?:{variant:PumpVariant;interface:PumpInterface}[]}|null
  preflight?:{basis:string;matches:boolean;expected:Record<string,string>;findings:unknown[];verified:false}|null
}
export interface NativeApi {
  context: { query(request:ContextQuery):ProjectContext }
  plant: {
    propose(actions:Proposal[]):NativeProject
    advice(request:AdviceRequest):Advice
    pumpCandidates(request:SelectionInputs & {medium:{value:string;source:PlanningSource}; variants:PumpVariant[]}):{
      candidates:PumpVariant[]; excluded:{article:string; fields:string[]; source:PlanningSource}[];
      issue:string|null; unchecked:string[]; preliminary:true; binding:null; safety_approved:false
    }
    compare(request:SelectionInputs & {purpose:Purpose; rows:SelectionRow[]}):{
      matches:SelectionRow[]; issue:string|null; unchecked:string; safety_approved:false
    }
    assess(family:Family, intent?:EngineeringIntent[]):{family:Family;eligible:boolean;reason:string|null;electricalBlockers:number;partial:string[];unsupported:string[];verified:false}
    draw(drawing:number, family:Family, title:string, labels?:PortLabel[], intent?:EngineeringIntent[]):AssemblyDrawing
  }
  project: {
    info():NativeProject
    history():string[]
    attach(name:string):NativeProject
    rename(drawing:number,name:string):NativeProject
    detach(drawing:number):NativeProject
    undo():NativeProject
    redo():NativeProject
  }
}
