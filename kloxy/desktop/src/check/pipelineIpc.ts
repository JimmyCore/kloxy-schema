// Typed calls for the check pipeline editor. The types are the serde forms of `kxmodel::pipeline`, `kxcore::layers`,
// `kxcore::step_kinds` and `kxcore::profiles`; the Tauri side is `src-tauri/src/cmds_pipeline.rs`.

import type { Commands } from "../commands.generated";
import { invoke } from "@tauri-apps/api/core";

/** Where a pipeline or a step comes from: the shipped profile, the company folder, the project. */
export type Layer = "profile" | "company" | "project";
/** The layers a person can write. */
export type Scope = "company" | "project";
export type Severity = "error" | "warning" | "info";
export type Trigger = "manual" | "save" | "pdf" | "print" | "release" | "write_back";

/** What a step runs: one rule or all rules of a group (the ids are the snake case names of the catalogue). */
export type Target = { rule: string } | { group: string };

/** A step as the file holds it: what is not set is not there. */
export interface Step {
  id?: string;
  name?: string;
  run: Target;
  enabled?: boolean;
  severity?: Severity;
  sheets?: number[];
}

export interface Gate {
  red_from: Severity | null;
}

export interface ProfileInfo {
  id: string;
  label: string;
  steps: number;
}

export interface StepView {
  id: string;
  step: Step;
  origin: Layer;
  overridden: Layer[];
}

export interface PipelineView {
  scope: Layer;
  exists: boolean;
  name: string;
  triggers: Trigger[];
  gate: Gate;
  profile: string;
  profile_in_use: string;
  profiles: ProfileInfo[];
  steps: StepView[];
  editable: boolean;
  why_not: string;
  project_open: boolean;
}

/** What is sent to write a layer: the whole list of steps as the person sees it. */
export interface PipelineEdit {
  name: string;
  triggers: Trigger[];
  gate: Gate;
  steps: Step[];
}

// ---------------------------------------------------------------- step kinds and their parameters

export type Field = "name" | "enabled" | "severity" | "sheets";

export type ParamKind = { type: "switch" } | { type: "text" } | { type: "choice"; options: { value: string; label: string }[] } | { type: "numbers" };

export interface Param {
  field: Field;
  label: string;
  help: string;
  kind: ParamKind;
}

export interface StepKind {
  run: Target;
  label: string;
  group: string;
  group_label: string;
  what: string;
  clause: string;
  severity: Severity | null;
  params: Param[];
}

// ---------------------------------------------------------------- the report of a trial

export interface Counts {
  error: number;
  warning: number;
  info: number;
}

export interface NormFinding {
  rule: string;
  severity: Severity;
  page: number;
  objs: number[];
  at: [number, number] | null;
  text: string;
  fix: string | null;
}

export type StepStatus = "ran" | "off" | "not_run";

export interface StepReport {
  name: string;
  run: Target;
  status: StepStatus;
  note?: string;
  ms: number;
  found?: NormFinding[];
  counts: Counts;
}

export interface Report {
  pipeline: string;
  layer: Layer;
  trigger: Trigger;
  at: number;
  ms: number;
  gate: Gate;
  red: boolean;
  counts: Counts;
  steps: StepReport[];
  overridden?: string;
}

type PipelineCommands = Commands<{ Layer: Layer; PipelineView: PipelineView; PipelineEdit: PipelineEdit; StepKind: StepKind; Report: Report }>;
type PipelineName = Extract<keyof PipelineCommands, `pipeline_${string}`>;

function call<K extends PipelineName>(name: K, args: PipelineCommands[K][0]): Promise<PipelineCommands[K][1]> {
  return invoke<PipelineCommands[K][1]>(name, args);
}

export const pipelineIpc = {
  view: (scope: Scope) => call("pipeline_view", { scope }),
  kinds: () => call("pipeline_kinds", undefined),
  save: (scope: Scope, edit: PipelineEdit) => call("pipeline_save", { scope, edit }),
  profile: (scope: Scope, profile: string) => call("pipeline_profile", { scope, profile }),
  clear: (scope: Scope) => call("pipeline_clear", { scope }),
  trial: (scope: Scope) => call("pipeline_trial", { scope }),
};
