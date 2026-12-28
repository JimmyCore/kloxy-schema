import type { AiAgent, AiTask } from "../../ipc";

export const waitsOnOthers = (t: AiTask) => t.status === "wartet" && t.need.startsWith("wartet auf");
export const needsYou = (t: AiTask) => t.status === "wartet" && !waitsOnOthers(t);

export type SessionFilter = { agent: number | null; query: string };
export const emptyFilter: SessionFilter = { agent: null, query: "" };

const sections = ["Braucht dich", "In Arbeit", "Angeheftet", "Zuletzt verwendet"] as const;

/** Each session appears once. Keep delegated work with its parent, even when only a child matches. */
export function sessionList(tasks: AiTask[], agents: AiAgent[], filter: SessionFilter) {
  const names = new Map(agents.map(a => [a.id, a.name]));
  const counts = new Map<number, number>();
  const byId = new Map(tasks.map(t => [t.id, t]));
  const children = new Map<number, AiTask[]>();
  const roots: AiTask[] = [];
  const needle = filter.query.trim().toLowerCase();
  for (const t of tasks) {
    counts.set(t.agent, (counts.get(t.agent) ?? 0) + 1);
    if (t.parent == null || !byId.has(t.parent)) roots.push(t);
    else {
      if (!children.has(t.parent)) children.set(t.parent, []);
      children.get(t.parent)!.push(t);
    }
  }
  const matches = (t: AiTask) => (filter.agent === null || t.agent === filter.agent) &&
    (!needle || [names.get(t.agent), t.title, t.last, t.pages, t.need].join(" ").toLowerCase().includes(needle));
  const groups = sections.map(label => ({ label, items: [] as { task: AiTask; children: AiTask[]; updated: number }[] }));
  for (const task of roots) {
    const all = children.get(task.id) ?? [];
    const nested = all.filter(matches);
    if (!matches(task) && !nested.length) continue;
    const related = [task, ...nested];
    const index = related.some(needsYou) ? 0 :
      related.some(t => t.status === "arbeitet" || waitsOnOthers(t)) ? 1 :
      related.some(t => t.pinned) ? 2 : 3;
    const updated = related.reduce((latest, t) => Math.max(latest, t.updated), task.updated);
    groups[index].items.push({ task, children: nested, updated });
  }
  for (const g of groups) g.items.sort((a, b) => b.updated - a.updated);
  return { names, counts, groups: groups.filter(g => g.items.length) };
}

type ChatLocation = { docPath: string; aiTask: number | null; agent: number };

/** A late desktop reply must not navigate or show errors in a different conversation. */
export function sameChat(a: ChatLocation, b: ChatLocation): boolean {
  return a.docPath === b.docPath && a.aiTask === b.aiTask && a.agent === b.agent;
}

export function restoreDraft(sent: string, current: string): string {
  return current.trim() ? sent + "\n" + current : sent;
}

type VoiceContext = ChatLocation & {
  ai: { proposal: { session: number; revision: string } | null } | null;
};

/** Only a proposal visible in the originating conversation can receive a voice decision. */
export function voiceTarget({ docPath, agent, aiTask, ai }: VoiceContext) {
  const revision = ai?.proposal?.session === aiTask ? ai.proposal.revision : null;
  return { docPath, agent, aiTask, revision };
}
