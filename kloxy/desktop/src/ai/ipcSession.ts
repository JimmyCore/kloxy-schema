// AI session, task and provider calls into the core (Tauri) and their types. Spread into `core` (ipc.ts).

import { desktopClient } from "../desktopClient";
import type { Flags } from "../ipc";

const invoke = desktopClient<{
  "kxagents :: access :: ProviderKind": AiProviderKind;
  "kxagents :: access :: ProviderPatch": AiProviderPatch;
  "kxagents :: flow :: Answer": AiAnswer;
  "kxagents :: access :: ProviderInfo": AiProvider;
  "kxagents :: access :: ProviderTest": { ok: boolean; message: string };
  "kxcore :: ai :: snapshot :: AiSnapshot": AiSnapshot;
}>();

export interface AiProvider {
  id: string;
  name: string;
  kind: string;
  url: string;
  key: "schluesselbund" | "umgebung" | "fehlt" | "nicht noetig";
  env: string;
  needs_key: boolean;
  is_default: boolean;
  kind_id: AiProviderKind;
  /** entered address, empty = default of the kind (`url`) */
  base_url: string;
  enabled: boolean;
  /** can recognise and speak speech */
  voice: boolean;
  /** model of the "strong" class; empty = the provider takes no tasks */
  strong_model: string;
}

export type AiProviderKind = "Anthropic" | "OpenAi" | "OpenAiCompatible";

export interface AiProviderPatch {
  name?: string;
  base_url?: string;
  enabled?: boolean;
  strong_model?: string;
}

export interface AiAgent { id: number; name: string; desc: string; draw: boolean; dispatch: boolean; model: string; problem: string | null }
export interface AiItem { warn: boolean; text: string }
export interface AiMsg { who: "du" | "agent" | "system"; text: string; items: AiItem[] }
type Citation = { document: string; version: string; location: string; author: string };
type Reading = { value: unknown; unit: string; source: Citation };
export interface PlanningDecision {
  state: string;
  revision?: string;
  available?: string[];
  next?: {
    object: string; kind: string; targets: string[]; affected: string[]; action: string;
    evidence: {
      choices?: { value: string; consequence: string; reject_if: string }[];
      missing?: string[];
      source?: Citation;
      field?: { selected: Reading; reason: string; alternatives: Reading[] } | null;
      findings?: { object: string; expected?: string; actual?: string; action?: string; expectedRole?: string; expectedMedium?: string; expectedRooms?: number; listed?: number }[];
    };
  } | null;
  screening?: { candidates?: { variant: { row: { article: string; source?: Citation } } }[] } | null;
}
export interface AiSession {
  planning?: PlanningDecision | null;
  overridden?: boolean;
  id: number;
  agent: number;
  title: string;
  status: AiStatus;
  msgs: AiMsg[];
  live: string;
  tokens: [number, number];
  cost: number;
  cost_unknown: boolean;
  model: string;
  pinned: boolean;
  /** seconds since 1970 */
  created: number;
  updated: number;
  mode: AiMode;
  /** open card waiting for the user */
  card: AiCard | null;
  /** queued messages */
  queue: string[];
  /** cost limit in dollars, 0 = none */
  limit: number;
  plan: { text: string; done: boolean; page: number | null }[];
  /** sub-task of this task */
  parent: number | null;
  area: [number, number, number, number] | null;
}
export type AiMode = "fragen" | "planen" | "freigabe" | "automatisch";
export type AiCard =
  | { kind: "question"; id: string; question: string; options: string[]; multi: boolean }
  | { kind: "plan"; id: string }
  | { kind: "budget"; limit: number; day: boolean }
  | { kind: "children"; id: string; children: number[] }
  | { kind: "lock"; calls: unknown[]; owner: string };
export type AiAnswer =
  | { action: "reply"; text: string }
  | { action: "run" }
  | { action: "change"; text: string }
  | { action: "discard" }
  | { action: "continue" }
  | { action: "stop" };
export type AiStatus = "bereit" | "arbeitet" | "wartet" | "fertig" | "unterbrochen";
/** One row of the task list (`kxcore::ai::tasks::TaskSummary`). */
export interface AiTask { id: number; agent: number; title: string; status: AiStatus; pinned: boolean; created: number; updated: number; cost: number; last: string; need: string; parent: number | null; mode: AiMode; steps: [number, number]; pages: string }
export interface ProposalFinding {
  reference: string;
  objects: string[];
  status: "verified" | "failed" | "unverified";
  reasons: string[];
  action: string;
  expected: unknown;
  observed: unknown;
}

export interface AiProposal { revision: string; findings?: ProposalFinding[]; session: number; agent: string; page: number; settings: { key: string; previous: unknown; value: unknown }[]; new_objects: number; removed: number; modified: number; new: number[] }
/** A place where an agent worked with a tool (sheet coordinates, y up). */
export interface AiPointerStep { seq: number; page: number; rect: [number, number, number, number]; point: [number, number]; path: [number, number][]; tool: string }
/** Pointer of an agent that is working or just finished. */
export interface AiPointer { session: number; agent: number; name: string; color: number; active: boolean; thinking: boolean; steps: AiPointerStep[] }
export interface AiSnapshot { rev: number; agents: AiAgent[]; sessions: AiSession[]; tasks: AiTask[]; day: { cost: number; limit: number }; notify: boolean; proposal: AiProposal | null; changed: number[]; pointers: AiPointer[]; gen: number; flags: Flags; voice_notes: string[]; goto: number | null; pages: boolean }

export const coreAi = {
  aiProviders: () => invoke("ai_providers"),
  aiSetKey: (provider: string, key: string) => invoke("ai_set_key", { provider, key }),
  aiRemoveKey: (provider: string) => invoke("ai_remove_key", { provider }),
  aiProviderAdd: (kind: AiProviderKind) => invoke("ai_provider_add", { kind }),
  aiProviderRemove: (id: string) => invoke("ai_provider_remove", { id }),
  aiProviderDefault: (id: string) => invoke("ai_provider_default", { id }),
  aiProviderUpdate: (id: string, patch: AiProviderPatch) => invoke("ai_provider_update", { id, patch }),
  /** Test the connection; `ok` and a finished sentence */
  aiProviderTest: (id: string) => invoke("ai_provider_test", { id }),
  aiSnapshot: () => invoke("ai_snapshot"),
  aiSession: (agent: number) => invoke("ai_session", { agent }),
  aiNewTask: (agent: number) => invoke("ai_new_task", { agent }),
  aiOpenTask: (id: number) => invoke("ai_open_task", { id }),
  aiTaskRename: (id: number, title: string) => invoke("ai_task_rename", { id, title }),
  aiTaskPin: (id: number, pinned: boolean) => invoke("ai_task_pin", { id, pinned }),
  aiTaskDelete: (id: number) => invoke("ai_task_delete", { id }),
  aiSetMode: (session: number, mode: AiMode) => invoke("ai_set_mode", { session, mode }),
  aiSetLimit: (session: number, limit: number) => invoke("ai_set_limit", { session, limit }),
  aiQueueRemove: (session: number, index: number) => invoke("ai_queue_remove", { session, index }),
  aiAnswer: (session: number, answer: AiAnswer, page: number) => invoke("ai_answer", { session, answer, page }),
  aiPointExamples: (session: number, request: string) => invoke("ai_point_examples", { session, request }),
  aiDraftReview: (session: number, brief: string, approval?: string) => invoke("ai_draft_review", { session, brief, approval }),
  aiSend: (session: number, text: string, page: number) => invoke("ai_send", { session, text, page }),
  aiSetClock: (tzMin: number) => invoke("ai_set_clock", { tzMin }),
  aiNotify: (title: string, body: string) => invoke("ai_notify", { title, body }),
  aiStop: (session: number) => invoke("ai_stop", { session }),
  aiReset: (session: number) => invoke("ai_reset", { session }),
  aiRepairProposal: (revision: string, reference: string) => invoke("ai_repair_proposal", { revision, reference }),
  aiDecide: (revision: string, accept: boolean, force?: boolean) => invoke("ai_decide", { revision, accept, force: force ?? null }),
};
