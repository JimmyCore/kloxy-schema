import type { CommandOut } from "../ipc";

export const statuses = { open: "Offen", proposed: "Vorgeschlagen", default: "Vorgabe", derived: "Abgeleitet", confirmed: "Bestätigt", conflict: "Widerspruch", excluded: "Nicht zutreffend" };
export const kinds = { plant: "Anlage", pump: "Pumpe", fan:"Ventilator", damper:"Klappe", sensor:"Fühler", room_device:"Raumgerät", valve: "Ventil", room_type: "Raumtyp", room: "Raum" };
export const fields = { communication: "Anbindung", power: "Leistung", actuation: "Stellsignal", medium: "Medium", heating: "Heizung", cooling: "Kühlung", ventilation: "Lüftung", shading: "Beschattung", sensor: "Sensor", actuator: "Aktor" };
export const targets = { brief: "Briefing und Mengen", principle: "Prinzip", hardware: "Datenpunkte und Hardware", electrical: "Elektroschema", workshop: "Werkstatt" };

type Source = { document: string; version: string; location: string; author: string };
type Evidence = { value: string | boolean | number | null; unit: string; source: Source };
type Decision = { status: keyof typeof statuses; selected: Evidence; alternatives: Evidence[]; corroborations?: Evidence[]; reviewed_by: string; deferred: boolean; rejected: Evidence[]; reason: string };
export function describeDecision(d?: Pick<Decision, "selected" | "status" | "alternatives" | "deferred">) {
  if (!d) return "–";
  const value = (e: Evidence) => [e.value ?? "–", e.unit].filter(v => v !== "").join(" ");
  const parts = [value(d.selected) + " " + statuses[d.status]];
  if (d.deferred) parts.push("Zurückgestellt");
  for (const alternative of d.alternatives) parts.push("Alternative " + value(alternative));
  return parts.join(" · ");
}

type Item = { kind: keyof typeof kinds; parent: string | null; name: string; origin: Source; binding: string | null; fields: Record<string, Decision>; served_by: string[]; zones: string[] };
type Question = { id: string; key: keyof typeof fields | null; affected: string[]; action: string; blocker: boolean; deferred: boolean; source: Source; choices: { value: string; consequence: string; reject_if: string }[] };
type Count = { planned: number; assigned: number; remaining: number; excess: number };
type Snapshot = { revision: string; items: Record<string, Item>; names: Record<string,string>; counts: Record<string, Count>; readiness: { questions: Question[] } };
type Impact = { changes: { id: string; before: Item | null; after: Item }[]; affected: string[]; preserved: string[]; objects: string[]; points: Record<string,string>; checks: string[] };
export type View = { functions:unknown[]; snapshot: Snapshot; impact: Impact; sheets: Record<string,string[]>; io: Record<string,{key: string | null; channels: string[]; bus?: string | null; address?: string; gap?: string}>; lists: string[]; traces: Record<string,{plant: string; tag: string; pages: number[]; gaps: string[]; candidates: string[]}>; token: string };
export type Reply = View | {study:unknown} | { result: CommandOut };
export type Action = Record<string,unknown>;

function keyOf(labels: Record<string,string>, text: string) {
  const found = Object.keys(labels).find(k => k === text || labels[k].toLowerCase() === text.toLowerCase());
  if (!found) throw Error("Unbekannter Eintrag «" + text + "»");
  return found;
}
function valueOf(key: string, raw: string) {
  if (!raw) return null;
  if (key === "power") {
    const numeric = raw.replace(/(kW|W)$/, "").trim();
    const n = numeric ? Number(numeric.replace(",", ".")) : NaN;
    if (!Number.isFinite(n) || n < 0) throw Error("Leistung in kW prüfen");
    return n;
  }
  if (["communication", "actuation", "medium"].includes(key)) return raw;
  if (/^(true|ja|1)$/i.test(raw)) return true;
  if (/^(false|nein|0)$/i.test(raw)) return false;
  if (key === "sensor" || key === "actuator") return raw;
  throw Error("Ja oder Nein erwartet");
}
function list(text: string) { return text.split(",").map(s => s.trim()).filter(Boolean); }
function pairs(text: string) {
  return Object.fromEntries(list(text).map(pair => {
    const [key,value,extra] = pair.split("=");
    if (!key || !value || extra !== undefined) throw Error("Schlüssel=Wert erwartet");
    return [key,value];
  }));
}
export function parsePlanning(text: string, source: Source): Action[] {
  return text.split(/\r?\n/).flatMap((line,index): Action[] => {
    if (!line.trim()) return [];
    const [id, field, raw = "", status = "", note = "", ref = "", ...rest] = line.split(line.includes("\t") ? "\t" : ";").map(s => s.trim());
    try {
      if (!id || !field || rest.length) throw Error("Kennung und Feld prüfen, maximal sechs Spalten");
      const origin = { ...source, location: ref || source.location + " · " + (index+1) };
      if (field === "Anzahl") return [{op:"count",id,quantity:quantity(raw),source:origin}];
      if (field === "IFC") return [{op:"match",id,guid:raw}];
      if (field === "Zuordnung") return [{op:"bind",id,object:raw}];
      if (field === "Versorgung") return [{op:"serve",id,plants:list(raw),zones:list(status)}];
      if (field === "Erstellen") return [{op:"promote",id,code:raw,plant_type:status,options:pairs(note),tags:pairs(ref)}];
      if (Object.values(kinds).includes(field)) {
        const kind = keyOf(kinds,field);
        return [{op:"add",id,kind,name:raw,parent:kind==="room_type"?null:status||null,quantity:kind==="room_type"?quantity(status):null,source:origin}];
      }
      const key = keyOf(fields,field);
      if (status === "Erben") return [{op:"inherit",id,key}];
      const value = valueOf(key,raw);
      return [{op:"set",id,key,status:keyOf(statuses,status || (value===null?"Offen":"Vorgeschlagen")),reason:note,evidence:{value,unit:key==="power"&&value!==null?(raw.match(/(kW|W)$/)?.[0]??"kW"):"",source:origin}}];
    } catch (e) { throw Error("Zeile " + (index+1) + " · " + field + " · " + String(e)); }
  });
}
function quantity(raw: string) {
  if (!/^\d+$/.test(raw)) throw Error("Anzahl fehlt oder ungültig");
  return Number(raw);
}

/** Keep deferred decisions available while putting active blockers and the selected equipment first. */
export function decisionOrder<T extends Pick<Question,"id"|"blocker"|"deferred"|"affected">>(
  rows: readonly T[], selected?: string, items: Record<string,{binding:string|null}> = {}
): T[] {
  const priority=(q:T)=>{
    const related=selected && [q.id,...q.affected].some(id=>id===selected || items[id]?.binding===selected);
    return (q.deferred?4:0)+(q.blocker?0:2)+(related?0:1);
  };
  return [...rows].sort((a,b)=>priority(a)-priority(b)||a.id.localeCompare(b.id,"de-CH"));
}

export const scheduleHeader = "Kennung;Raumtyp;Raumnummer;IFC;Heizung;Kühlung;Lüftung;Sensor";
export const scheduleLimit = 256 * 1024;

/** A schedule is data. No cell can choose a command or confirm a decision. */
export function parseRoomSchedule(text: string, source: Source): Action[] {
  if (text.length > scheduleLimit) throw Error("Raumliste zu gross (maximal 256 KiB).");
  const lines = text.replace(/^\uFEFF/, "").split(/\r?\n/);
  const separator = lines[0].includes("\t") ? "\t" : ";";
  const cells = (line: string) => line.split(separator).map(cell => cell.trim());
  if (cells(lines[0]).join(";") !== scheduleHeader || cells(lines[0]).length !== 8) {
    throw Error("Spalten der Raumliste prüfen. Erwartet wird " + scheduleHeader);
  }
  const seen = new Set<string>();
  const matched = new Set<string>();
  const actions: Action[] = [];
  for (let i = 1; i < lines.length; i++) {
    if (!lines[i].trim()) continue;
    const row = cells(lines[i]);
    const [id, parent, name, guid] = row;
    const location = source.location + " · " + (i + 1);
    const origin = { ...source, location };
    try {
      if (row.length !== 8 || !id || !parent || !name || id === parent || row.some(v => v.includes('"') || v.length > 512)) {
        throw Error("Acht Spalten, Kennung, Raumtyp und Raumnummer prüfen.");
      }
      if (seen.has(id) || (guid && matched.has(guid))) throw Error("Kennung oder IFC GlobalId doppelt.");
      seen.add(id);
      if (guid) matched.add(guid);
      actions.push({ op: "add", id, kind: "room", name, parent, quantity: null, source: origin });
      if (guid) actions.push({ op: "match", id, guid });
      for (const [index, key] of ["heating", "cooling", "ventilation", "sensor"].entries()) {
        const raw = row[index + 4];
        if (!raw) continue;
        const evidence = { value: valueOf(key, raw), unit: "", source: origin };
        actions.push({ op: "set", id, key, status: "proposed", evidence });
      }
      if (actions.length > 2000) throw Error("Mehr als 2000 Änderungen. Raumliste aufteilen.");
    } catch (e) {
      throw Error(location + " · " + String(e));
    }
  }
  if (!actions.length) throw Error("Die Raumliste enthält keine Räume.");
  return actions;
}

export function planningLine(id: string, field: string, value: Evidence["value"], unit: string, status: string): string {
  const raw = value === null ? "" : [String(value), unit].filter(Boolean).join(" ");
  if ([id, field, raw, status].some(s => /[;\t\r\n]/.test(s))) {
    throw Error("Wert enthält Trennzeichen. Bitte die Planungszeile manuell erfassen.");
  }
  return [id, field, raw, status].join(";");
}
