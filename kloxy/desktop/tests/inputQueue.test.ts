import { test } from "node:test";
import assert from "node:assert/strict";
import { DrawingQueue } from "../src/sheet/inputQueue.ts";

test("a delayed commit cannot be overtaken by cancel, switching tools or the next wire", async () => {
  const queue = new DrawingQueue();
  const seen: string[] = [];
  let release!: () => void;
  const blocked = new Promise<void>(resolve => { release = resolve; });
  const first = queue.run(async () => { await blocked; seen.push("commit"); });
  const steps = ["up", "escape", "tool.line", "down"];
  const pending = steps.map(step => queue.run(async () => { seen.push(step); }));
  await Promise.resolve();
  assert.deepEqual(seen, []);
  release();
  await Promise.all([first, ...pending]);
  assert.deepEqual(seen, ["commit", ...steps]);
});

test("only adjacent waiting moves of the same view merge, never across edits", async () => {
  const queue = new DrawingQueue();
  const a = {}, b = {};
  const seen: number[] = [];
  const event = (n: number) => async () => { seen.push(n); };
  const first = queue.move(a, event(1));
  assert.equal(first, queue.move(a, event(2)));
  const click = queue.run(event(3));
  const move = queue.move(a, event(4));
  const other = queue.move(b, event(5));
  const last = queue.move(a, event(6));
  await Promise.all([first, click, move, other, last]);
  assert.deepEqual(seen, [2, 3, 4, 5, 6]);
});

test("a failed request rejects its own promise and releases the next action", async () => {
  const queue = new DrawingQueue();
  const failed = queue.run(async () => { throw new Error("offline"); });
  const cancel = queue.run(async () => "cancelled");
  await assert.rejects(failed, /offline/);
  assert.equal(await cancel, "cancelled");
});

test("Escape skips only the last queued preview and keeps the earlier snap and next wire", async () => {
  const queue = new DrawingQueue();
  const view = {};
  const seen: string[] = [];
  const event = (label: string) => async () => { seen.push(label); };
  const snap = queue.move(view, event("snap"));
  const click = queue.run(event("click"));
  const move = queue.move(view, event("move"), event("old"));
  queue.move(view, event("last"), event("answered"));
  queue.discardMove(view);
  const cancel = queue.run(event("escape"));
  const next = queue.move(view, event("next"));
  queue.discardMove({});
  await Promise.all([snap, click, move, cancel, next]);
  assert.deepEqual(seen, ["snap", "click", "answered", "escape", "next"]);
});
