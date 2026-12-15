// Logic of the pipeline editor without React or DOM: the list of steps and what a person can do with it (add, remove,
// move, switch off, change a parameter), the form fields of a step, the catalogue search and the texts of a trial run.
// The window draws what the core sends; which parameters exist comes from the step kinds, not from here.

import type { SettingDef } from "../settings/ipc";
import type { Counts, Field, Gate, Layer, Param, PipelineEdit, PipelineView, Report, Severity, Step, StepKind, StepReport, Target, Trigger } from "./pipelineIpc";

export const LAYER_LABEL: Record<Layer, string> = { profile: "Profil", company: "Firma", project: "Projekt" };

export const SCOPES: { id: "company" | "project"; label: string }[] = [
  { id: "company", label: "Firma" },
  { id: "project", label: "Projekt" },
];

export const TRIGGERS: { id: Trigger; label: string; title: string }[] = [
  { id: "save", label: "Speichern", title: "Läuft beim Speichern, hält nichts auf" },
  { id: "pdf", label: "PDF", title: "Tor vor dem PDF: ein rotes Ergebnis hält es auf" },
  { id: "print", label: "Drucken", title: "Tor vor dem Drucken" },
  { id: "release", label: "Freigabe", title: "Tor vor der Freigabe einer Revision" },
  { id: "write_back", label: "EWF", title: "Tor vor dem Zurückschreiben ins EWF-Schema" },
];

export const GATES: { value: Severity | ""; label: string }[] = [
  { value: "error", label: "Fehler" },
  { value: "warning", label: "Warnung" },
  { value: "info", label: "Hinweis" },
  { value: "", label: "Nie" },
];

// ---------------------------------------------------------------- targets and steps

/** The key of a target as the core spells it (`Target::key`): the default id of a step. */
export const targetKey = (t: Target): string => ("rule" in t ? `rule:${t.rule}` : `group:${t.group}`);

export const sameTarget = (a: Target, b: Target): boolean => targetKey(a) === targetKey(b);

/** A step with what the file leaves out filled in. */
export interface FullStep {
  id: string;
  name: string;
  run: Target;
  enabled: boolean;
  severity: Severity | null;
  sheets: number[];
}

export const full = (s: Step): FullStep => ({ id: s.id ?? targetKey(s.run), name: s.name ?? "", run: s.run, enabled: s.enabled ?? true, severity: s.severity ?? null, sheets: s.sheets ?? [] });

export const stepId = (s: Step): string => s.id?.trim() || targetKey(s.run);

/** The steps of a view as the editor works on them. */
export const stepsOf = (v: PipelineView): Step[] => v.steps.map((s) => ({ ...s.step, id: s.id }));

/** What is sent to write the layer after the steps changed. */
export const editOf = (v: PipelineView, steps: Step[]): PipelineEdit => ({ name: v.name, triggers: v.triggers, gate: v.gate, steps });

/** An id for a new step that is free in the list: the key of the target, then `#2`, `#3` … */
export function freeId(steps: readonly Step[], run: Target): string {
  const taken = new Set(steps.map(stepId));
  const base = targetKey(run);
  let id = base;
  for (let n = 2; taken.has(id); n++) id = `${base}#${n}`;
  return id;
}

export const addStep = (steps: readonly Step[], run: Target): Step[] => [...steps, { id: freeId(steps, run), run }];

export const removeStep = (steps: readonly Step[], id: string): Step[] => steps.filter((s) => stepId(s) !== id);

/** The step moved to a new place (`to` counts in the list without it); out of range stays put. */
export function moveStep(steps: readonly Step[], id: string, to: number): Step[] {
  const from = steps.findIndex((s) => stepId(s) === id);
  if (from < 0) return [...steps];
  const next = [...steps];
  const [s] = next.splice(from, 1);
  next.splice(Math.max(0, Math.min(to, next.length)), 0, s);
  return next;
}

/** One place up or down. */
export function nudgeStep(steps: readonly Step[], id: string, by: -1 | 1): Step[] {
  const from = steps.findIndex((s) => stepId(s) === id);
  return from < 0 ? [...steps] : moveStep(steps, id, from + by);
}

/** Where a drop on row `over` puts the dragged row: the place the row it is dropped on had; -1 for an unknown row. */
export function dropIndex(steps: readonly Step[], dragged: string, over: string): number {
  const from = steps.findIndex((s) => stepId(s) === dragged);
  const to = steps.findIndex((s) => stepId(s) === over);
  return from < 0 || to < 0 ? -1 : to;
}

/** The row under a pointer at height `y`: above the first row is the first, below the last is the last; `null` without rows. */
export function rowAt(rows: readonly { id: string; top: number; bottom: number }[], y: number): string | null {
  if (!rows.length) return null;
  const hit = rows.find((r) => y >= r.top && y < r.bottom);
  return hit ? hit.id : y < rows[0].top ? rows[0].id : rows[rows.length - 1].id;
}

export function patchStep(steps: readonly Step[], id: string, change: (s: Step) => Step): Step[] {
  return steps.map((s) => (stepId(s) === id ? change({ ...s, id }) : s));
}

// ---------------------------------------------------------------- form fields

/** The value of a field as its control holds it: a switch a boolean, severity the word or empty, sheets the text. */
export function fieldValue(s: Step, field: Field): unknown {
  const f = full(s);
  switch (field) {
    case "enabled":
      return f.enabled;
    case "name":
      return f.name;
    case "severity":
      return f.severity ?? "";
    case "sheets":
      return sheetsText(f.sheets);
  }
}

/** The step with one field set; what is the default is left out, as the file does. */
export function withField(s: Step, field: Field, value: unknown): Step {
  const next: Step = { ...s };
  switch (field) {
    case "enabled":
      if (value === false) next.enabled = false;
      else delete next.enabled;
      break;
    case "name": {
      const t = String(value ?? "").trim();
      if (t) next.name = t;
      else delete next.name;
      break;
    }
    case "severity":
      if (value === "error" || value === "warning" || value === "info") next.severity = value;
      else delete next.severity;
      break;
    case "sheets": {
      const list = Array.isArray(value) ? (value as number[]) : [];
      if (list.length) next.sheets = list;
      else delete next.sheets;
      break;
    }
  }
  return next;
}

export const sheetsText = (sheets: readonly number[]): string => sheets.join(", ");

/** Sheet numbers from text: numbers separated by comma, space or semicolon, no repeats, in the order typed. */
export function parseSheets(text: string): { ok: true; value: number[] } | { ok: false; why: string } {
  const parts = text.split(/[\s,;]+/).filter(Boolean);
  const out: number[] = [];
  for (const p of parts) {
    if (!/^\d{1,5}$/.test(p) || Number(p) <= 0) return { ok: false, why: `«${p}» ist keine Blattnummer` };
    if (!out.includes(Number(p))) out.push(Number(p));
  }
  return { ok: true, value: out };
}

/** A parameter as the control of a setting needs it, so the form reuses the controls of the settings window. */
export function paramAsSetting(p: Param, key: string): SettingDef {
  const kind: SettingDef["kind"] = p.kind.type === "switch" ? { type: "switch" } : p.kind.type === "choice" ? { type: "choice", options: p.kind.options } : { type: "text" };
  return {
    key,
    area: "pipeline",
    area_label: "Prüfablauf",
    area_rank: 0,
    section: "",
    effective: null,
    missing: false,
    level: "basis",
    label: p.label,
    help: p.help,
    synonyms: [],
    scopes: ["company", "project"],
    lockable: false,
    effect: "view",
    touches: null,
    preview: null,
    unit: "",
    kind,
    default: null,
    value: null,
    origin: "default",
    locked: false,
    company: null,
    followed: null,
    project: null,
  };
}

// ---------------------------------------------------------------- the catalogue of step kinds

export const kindOf = (kinds: readonly StepKind[], run: Target): StepKind | undefined => kinds.find((k) => sameTarget(k.run, run));

/** What the list shows for a step: its name, else the name of the rule or group. */
export const stepTitle = (kinds: readonly StepKind[], s: Step): string => s.name?.trim() || kindOf(kinds, s.run)?.label || stepId(s);

const fold = (t: string): string => t.toLocaleLowerCase("de").normalize("NFKD").replace(/[̀-ͯ]/g, "");

export interface KindGroup {
  group: string;
  label: string;
  kinds: StepKind[];
}

/** The kinds that match every word of the query, grouped as the catalogue is; a group step comes first in its group. */
export function searchKinds(kinds: readonly StepKind[], query: string): KindGroup[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  const out: KindGroup[] = [];
  for (const k of kinds) {
    const hay = fold(`${k.label} ${k.group_label} ${k.what} ${k.clause} ${targetKey(k.run)}`);
    if (!words.every((w) => hay.includes(w))) continue;
    let g = out.find((x) => x.group === k.group);
    if (!g) out.push((g = { group: k.group, label: k.group_label, kinds: [] }));
    g.kinds.push(k);
  }
  return out;
}

// ---------------------------------------------------------------- what the list says about a step

/** `Profil`, or `Firma, im Projekt geändert`. */
export function originText(origin: Layer, overridden: readonly Layer[]): string {
  const changed = overridden.map((l) => (l === "project" ? "im Projekt" : l === "company" ? "in der Firma" : "im Profil"));
  return changed.length ? `${LAYER_LABEL[origin]}, ${changed.join(" und ")} geändert` : LAYER_LABEL[origin];
}

/** The origin a person may still change: the step of a lower layer is changed by writing this layer. */
export const ownedBy = (origin: Layer, scope: Layer): boolean => origin === scope;

// ---------------------------------------------------------------- the trial run

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** `3 Fehler, 1 Warnung`; empty for none. */
export function countsText(c: Counts): string {
  return [c.error ? plural(c.error, "Fehler", "Fehler") : "", c.warning ? plural(c.warning, "Warnung", "Warnungen") : "", c.info ? plural(c.info, "Hinweis", "Hinweise") : ""].filter(Boolean).join(", ");
}

export const totalOf = (c: Counts): number => c.error + c.warning + c.info;

/** The name of a step in the report as the lists show it: the name the planner gave, else the name of the rule or group. */
export function reportName(r: StepReport, kinds: readonly StepKind[]): string {
  const kind = kindOf(kinds, r.run);
  if (!kind) return r.name;
  // the report calls an unnamed step by the id of its group or the label of its rule
  const plain = "group" in r.run ? r.run.group : kind.label;
  return r.name === plain ? kind.label : r.name;
}

/** One line for a step of the report. */
export function resultText(r: StepReport): string {
  if (r.status === "off") return "Aus";
  if (r.status === "not_run") return `Lief nicht${r.note ? `: ${r.note}` : ""}`;
  return countsText(r.counts) || (r.note ? r.note : "Keine Befunde");
}

/** The result line of the whole run. */
export function runText(r: Report): string {
  const c = countsText(r.counts);
  return `${r.red ? "Rot" : "Grün"}${c ? `, ${c}` : ", keine Befunde"}, ${r.ms} ms`;
}

/** The report entry of the step at `index`, when the report still belongs to these steps. */
export function resultAt(report: Report | null, steps: readonly Step[], index: number): StepReport | null {
  if (!report || report.steps.length !== steps.length) return null;
  const r = report.steps[index];
  return r && sameTarget(r.run, steps[index].run) ? r : null;
}

export const gateWord = (g: Gate): string => GATES.find((x) => x.value === (g.red_from ?? ""))?.label ?? "";

/** Triggers with the one set or cleared; a run by hand is always possible and never listed. */
export function toggleTrigger(list: readonly Trigger[], t: Trigger): Trigger[] {
  const rest = list.filter((x) => x !== t && x !== "manual");
  return ["manual", ...(list.includes(t) ? rest : [...rest, t])];
}
