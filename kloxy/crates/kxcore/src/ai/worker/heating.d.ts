export type ContextQuery =
  | { op: "overview" | "readiness" | "impact"; offset?: number }
  | { op: "assembly"; key: string; offset?: number }
  | { op: "resolve" | "trace" | "explain"; key: string }
  | { op: "search"; text: string; offset?: number };
export interface ProjectContext {
  staged: boolean;
  revision: string;
  next: number | null;
  affected: string[] | null;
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
    gaps: string[];
    pages: number[];
    questions: string[];
  }[];
}
export interface HeatingApi {
  context: { query(request: ContextQuery): ProjectContext }
  inputs: { require(input: string, options: { version: string }): EnsurePlantInput["source"] }
  plant: {
    ensure(request: EnsurePlantInput): {
      ref: EnsurePlantResult
      assembly(request: Omit<EnsurePumpInput, "group">): { ref: EnsurePumpResult; plan: ProjectContext }
      pump(request: Omit<EnsurePumpInput, "group">): { ref: EnsurePumpResult }
    }
  }
}
