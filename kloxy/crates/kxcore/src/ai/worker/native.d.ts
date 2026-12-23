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
  verified: false
  title: string
  groups: { plant:string; principle:number; field:number; points:string[];
    devices:{key:string; tag:string; placement:number; pins:{[name:string]:number}}[] }[]
}

export interface NativeApi {
  context: { query(request:ContextQuery):ProjectContext }
  plant: {
    propose(actions:Proposal[]):NativeProject
    draw(drawing:number, family:"ventilation"|"cooling"|"rooms"|"combined", title:string):AssemblyDrawing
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
