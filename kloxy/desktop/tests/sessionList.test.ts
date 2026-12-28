import { test } from "node:test";
import assert from "node:assert/strict";
import { emptyFilter, sessionList, sameChat, restoreDraft, voiceTarget } from "../src/ai/chat/sessionList.ts";
import type { AiAgent, AiTask } from "../src/ipc";

const agents: AiAgent[] = ["Leiter", "Zeichner"].map((name, id) => ({
  id, name, desc: "", draw: true, dispatch: false, model: "", problem: null,
}));
const task = (id: number, changes: Partial<AiTask> = {}): AiTask => ({
  id, agent: 0, title: "Lüftung", updated: id, parent: null, last: "", pinned: false, status: "fertig",
  pages: "", mode: "fragen", steps: [0, 0], cost: 0, created: 0, need: "", ...changes,
});

test("agent filter and search keep the matching delegation with its context", () => {
  const tasks = [task(1), task(2, { agent: 1, parent: 1, pages: "103" }), task(3, { parent: 1 })];
  for (const query of ["ZEICHNER", "103", ""]) {
    const { counts, groups } = sessionList(tasks, agents, { agent: 1, query });
    assert.equal(counts.get(1), 1);
    assert.deepEqual(groups[0].items.map(i => [i.task.id, i.children.map(t => t.id)]), [[1, [2]]]);
  }
  assert.equal(sessionList(tasks, agents, { agent: 0, query: "103" }).groups.length, 0);
});

test("pending decisions, active work and pins outrank recency without duplicating sessions", () => {
  const tasks = [task(1), task(2, { pinned: true }), task(3, { parent: 2, status: "wartet", need: "Plan" }),
    task(4, { pinned: true }), task(5, { status: "wartet", need: "wartet auf Leiter" }), task(6, { parent: 99 })];
  const { groups } = sessionList(tasks, agents, emptyFilter);
  assert.deepEqual(groups.map(g => g.items.map(i => i.task.id)), [[2], [5], [4], [6, 1]]);
});

test("late replies cannot take over another chat, agent or project", () => {
  const current = { docPath: "H01", agent: 1, aiTask: 7 };
  assert.equal(sameChat(current, { ...current }), true);
  for (const change of [{ agent: 2 }, { aiTask: 8 }, { aiTask: null }, { docPath: "L01" }]) {
    assert.equal(sameChat(current, { ...current, ...change }), false);
  }
});

test("a failed send keeps the message and any text entered while waiting", () => {
  assert.equal(restoreDraft("Pumpe prüfen", ""), "Pumpe prüfen");
  assert.equal(restoreDraft("Pumpe prüfen", "Ventil prüfen"), "Pumpe prüfen\nVentil prüfen");
});

test("recordings follow the active task and its proposal revision only", () => {
  const task = { docPath: "H01", agent: 1, aiTask: 7 };
  const proposal = { session: 7, revision: "v1" };
  const target = voiceTarget({ ...task, ai: { proposal } });
  assert.deepEqual(target, { ...task, revision: "v1" });
  assert.equal(voiceTarget({ ...task, aiTask: 9, ai: { proposal } }).revision, null);
  assert.equal(voiceTarget({ ...task, ai: null }).revision, null);
  assert.notDeepEqual(voiceTarget({ ...task, ai: { proposal: { ...proposal, revision: "v2" } } }), target);
});
