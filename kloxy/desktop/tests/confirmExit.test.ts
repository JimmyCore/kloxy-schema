import { test } from "node:test";
import assert from "node:assert/strict";
import { confirmExit } from "../src/commands/confirmExit.ts";

function scenario(choice: string, dirty = true) {
  const doc = { path: "test.kxs", flags: { dirty }, gen: 2 };
  const events: string[] = [];
  const actions = {
    read: async () => { events.push("read"); return { ...doc, flags: { ...doc.flags } }; },
    choose: async () => { events.push("ask"); return choice; },
    save: async () => {
      events.push("save");
      doc.flags.dirty = false;
      return { ok: true, message: "" };
    },
  };
  return { doc, events, actions };
}

test("clean exit needs no prompt, cancel keeps the document open, discard requires an explicit No", async () => {
  const clean = scenario("Cancel", false);
  assert.equal(await confirmExit(clean.actions), true);
  assert.deepEqual(clean.events, ["read"]);
  for (const choice of ["Cancel", "", "No"]) {
    const { actions, events } = scenario(choice);
    assert.equal(await confirmExit(actions), choice === "No");
    assert.ok(!events.includes("save"));
  }
});

test("a discard decision expires when another view edits the project", async () => {
  const { actions, doc } = scenario("No");
  actions.choose = async () => { doc.gen++; return "No"; };
  await assert.rejects(confirmExit(actions), /inzwischen/);
});

test("save before exit checks the resulting document and keeps failed or partial saves open", async () => {
  const { actions, events } = scenario("Yes");
  assert.equal(await confirmExit(actions), true);
  assert.deepEqual(events, ["read", "ask", "read", "save", "read"]);
  const pending = scenario("Yes");
  pending.actions.save = async () => ({ ok: false, message: "blocked" });
  await assert.rejects(confirmExit(pending.actions), /blocked/);
  pending.actions.save = async () => ({ ok: true, message: "snapshot only" });
  await assert.rejects(confirmExit(pending.actions), /ungespeicherte/);
});
