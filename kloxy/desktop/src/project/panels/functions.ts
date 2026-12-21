import { desktopClient } from "../../desktopClient";

const invoke = desktopClient<{
  "FunctionLibrary": Library;
  "FunctionDraft": FunctionDraft;
  "FunctionBook": Book;
}>();
export const kinds = { mode: "Betriebsart", interlock: "Verriegelung", alarm: "Alarm", setpoint: "Sollwert", loop: "Regelkreis", schedule: "Zeitprogramm" };
export interface Feedback {
  version: 1; command: number; observed: number; indication: number;
  condition: "command_on" | "command_off"; source: string; unresolved: string[];
  delay: Record<string, number> | null;
}
export const requirements = {
  enable:"Freigabe", interlock:"Verriegelung", state:"Betriebszustand", setpoint:"Sollwert",
  alarm:"Alarm", dependency:"Abhängigkeit", unsupported:"Nicht unterstützt"
};
export interface Clause {
  kind:keyof typeof requirements; source:string; expected:string; signal:number|null; depends_on:number[]; delay:Feedback["delay"];
}
export interface FunctionRow {
  clauses?:Clause[];
  feedback?: Feedback;
  key: string; kind: keyof typeof kinds; text: string; point: number | null; priority: string; value: string; min: number | null; max: number | null;
}
export interface Block { key: string; title: string; plant_type: string; role: string; typical: string; text: string; version: number }
export interface Library { lists: { layout: "matrix" | "points" | "details"; title: string; kinds: (keyof typeof kinds)[] }[]; version: number; blocks: Block[] }
export interface Description {
  devices: { role: string; tag: string }[]; chapter: string; excerpt: boolean; functions: FunctionRow[];
  edits: Record<string, { text: string; original: string; version: number }>;
}
export interface Paragraph { key: string; title: string; text: string; generated: string; version: number; stale: boolean; tags: string[] }
export interface Chapter {
  id: string; name: string; code: string; fields: Record<string, string>; findings: string[]; description: Description; paragraphs: Paragraph[];
  points: { id: number; key: string; text: string; functions: string[]; alarm_class: string; bacnet_instance: number }[];
}
export interface Book { tables: { title: string; headers: string[]; rows: string[][] }[][]; library: Library; chapters: Chapter[]; revision: string; registered: boolean; changed: boolean }
export interface FunctionDraft { plant: string; previous: Description; next: Description }
export const readBook = (library: Library | null = null, draft: FunctionDraft | null = null) => invoke("function_book", { library, draft });
