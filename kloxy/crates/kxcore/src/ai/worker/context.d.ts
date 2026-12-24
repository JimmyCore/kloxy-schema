export type RequiredRole = "pump" | "valve" | "fan" | "damper" | "sensor" | "room_device" | "room";
export type ContextQuery =
  | { op: "intake"; target: "brief" | "principle" | "hardware" | "electrical" | "workshop"; key?: string; required?: RequiredRole[]; offset?: number }
  | { op: "readiness"; target?: "brief" | "principle" | "hardware" | "electrical" | "workshop"; offset?: number }
  | { op: "overview" | "impact"; offset?: number }
  | { op: "assembly"; key: string; offset?: number }
  | { op: "resolve" | "trace" | "explain"; key: string }
  | { op: "evidence"; key: string; property: "communication" | "power" | "actuation" | "medium" | "heating" | "cooling" | "ventilation" | "shading" | "sensor" | "actuator"; offset?: number }
  | { op: "search"; text: string; offset?: number };
export interface ProjectContext {
  intake?: { scope: "noPlan" | "select" | "selected" | "incomplete"; missingRoles: RequiredRole[]; planningBlocked: boolean; generation: "notRequested" | "requiresPreview" | "unsupported" };
  coverage?: { target: string; visible: number; partial: boolean; blockers: number; deferred: number };
  staged: boolean;
  revision: string;
  next: number | null;
  affected: string[] | null;
  evidence?: {
    relation: "selected" | "alternative" | "corroboration" | "rejected";
    value: number | boolean | string | null;
    unit: string;
    source: { document: string; version: string; location: string; author: string };
  }[];
  items: {
    id: string;
    name: string;
    kind: string;
    parent: string | null;
    fields: {
      property: string;
      owner: string | null;
      status: "open" | "proposed" | "default" | "derived" | "confirmed" | "conflict" | "excluded";
      value: number | boolean | string | null;
      unit: string;
      source: { document: string; version: string; location: string; author: string } | null;
      alternatives: number;
    }[];
    points: { id: number; key: string; signal: string; function: string; channels: string[] }[];
    products?: {placement:number; article:string; version:number; variant:unknown; sources:number}[];
    functions?: string[];
    endpoints?: {page:number; placement:number; pin:number; name:string; process:boolean; connected:boolean; peers:number[]; media:string[]}[];
    gaps: string[];
    pages: number[];
    questions: string[];
    blockers?: { property: string | null; action: string; deferred: boolean; affected: number; source: { document: string; version: string; location: string; author: string } }[];
  }[];
}
