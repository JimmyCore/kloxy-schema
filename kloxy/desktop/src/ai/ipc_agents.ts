// Befehle des Fensters „Agenten“. Typen entsprechen den Strukturen in `crates/kxcore/src/ai/agents.rs`;
// die Tauri-Seite steht in `src-tauri/src/cmds_agents.rs`. Schlüssel kommen hier nie vor (Schlüsselbund, `core.aiSetKey`).

import { desktopClient } from "../desktopClient";

const invoke = desktopClient<{
  "Agent": Agent;
  "AgentsOverview": AgentsOverview;
}>();

export type Scope = "Global" | { Project: string };
export type Memory = "Reset" | "Manual" | "Project";
export type Tier = "Fast" | "Balanced" | "Strong";

export interface Perms {
  read: boolean;
  draw: boolean;
  tag: boolean;
  save: boolean;
  web: boolean;
  /** Unteraufträge an andere Agenten vergeben */
  delegate: boolean;
}

/** Ein Agent wie ihn der Kern speichert. */
export interface Agent {
  id: number;
  name: string;
  desc: string;
  /** „Wann einsetzen“: ein Satz für den Leiter */
  when: string;
  prompt: string;
  scope: Scope;
  memory: Memory;
  reset_min: number;
  perms: Perms;
  max_sessions: number;
  /** eingebaute Funktion ohne KI („check“); nicht änderbar */
  builtin: string | null;
  tier: Tier | null;
  provider: string;
  model: string;
  effort: string;
  /** kind of work: "engineering" gets no tools for the article master, prices, offers and libraries */
  tools?: string[] | null;
  typicals?: string[] | null;
  work: "all" | "engineering";
}

export interface AgentRow {
  agent: Agent;
  model: string;
  problem: string | null;
  status: "bereit" | "arbeitet" | "wartet" | "fertig";
  sessions: number;
  usable: boolean;
  standard: boolean;
  /** Grund, warum der Agent jetzt nicht gelöscht werden kann */
  keep: string | null;
}

export interface ProviderChoice {
  id: string;
  name: string;
  enabled: boolean;
  efforts: string[];
  models: string[];
  /** Modelle der Klassen [schnell, ausgewogen, stark] */
  tiers: [string, string, string];
}

export interface AgentsOverview {
  agents: AgentRow[];
  providers: ProviderChoice[];
  default_provider: string;
  project: string | null;
  project_title: string;
  file: string;
}

export const agents = {
  overview: () => invoke("agents_overview"),
  create: (agent: Agent) => invoke("agent_create", { agent }),
  update: (agent: Agent) => invoke("agent_update", { agent }),
  duplicate: (id: number) => invoke("agent_duplicate", { id }),
  remove: (id: number) => invoke("agent_delete", { id }),
  move: (id: number, to: number) => invoke("agent_move", { id, to }),
  restoreStandard: () => invoke("agents_restore_standard"),
};

/** Entwurf eines neuen Agenten (wie `Agent::default()` im Kern). */
export const newAgent = (): Agent => ({
  id: 0,
  name: "Neuer Agent",
  desc: "",
  when: "",
  prompt: "",
  scope: "Global",
  memory: "Reset",
  reset_min: 5,
  perms: { read: true, draw: false, tag: false, save: false, web: true, delegate: false },
  max_sessions: 3,
  builtin: null,
  tier: null,
  provider: "",
  model: "",
  effort: "",
  work: "all",
});
