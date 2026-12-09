// Voice input decisions (src/ai/voiceFlow.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { HOLD_MS, VAD_TICK, appendDictation, micRelease, routeHeard, vadStart, vadStep, type HeardCtx } from "../src/ai/voiceFlow.ts";

const ctx = (o: Partial<HeardCtx> = {}): HeardCtx => ({ conversation: false, autoSend: false, session: true, working: false, proposal: false, ...o });

test("conversation: an open proposal is accepted or discarded by voice", () => {
  const c = ctx({ conversation: true, proposal: true });
  assert.equal(routeHeard("Übernehmen.", c), "accept");
  assert.equal(routeHeard("ok übernimm ihn bitte", c), "accept");
  assert.equal(routeHeard("Nein, verwerfen!", c), "discard");
  assert.equal(routeHeard("übernehmen und dann -K2 zeichnen", c), "send", "a longer sentence is a task");
  assert.equal(routeHeard("übernehmen", ctx({ conversation: true })), "send", "without a proposal nothing to accept");
});

test("dictation fills the input field unless auto send can go out", () => {
  assert.equal(routeHeard("Motor zeichnen", ctx()), "dictate");
  assert.equal(routeHeard("Motor zeichnen", ctx({ autoSend: true })), "send");
  assert.equal(routeHeard("Motor zeichnen", ctx({ autoSend: true, working: true })), "dictate", "the task is busy");
  assert.equal(routeHeard("Motor zeichnen", ctx({ autoSend: true, session: false })), "dictate");
  assert.equal(appendDictation("", "Motor"), "Motor");
  assert.equal(appendDictation("Pumpe   ", "Motor"), "Pumpe Motor");
});

test("a pause after speech ends the sentence, silence aborts", () => {
  const v = vadStart(0);
  let now = 0;
  const feed = (level: number, ms: number) => {
    let r = "go";
    for (let t = 0; t < ms && r === "go"; t += VAD_TICK) r = vadStep(v, level, (now += VAD_TICK));
    return r;
  };
  assert.equal(feed(0.05, 1000), "go", "noise only");
  assert.equal(feed(0.8, 500), "go", "speaking");
  assert.equal(feed(0.05, 1000), "go", "short pause");
  assert.equal(feed(0.05, 500), "end", "pause over 1.1 s");

  const quiet = vadStart(0);
  let r = "go";
  for (let t = VAD_TICK; t <= 13000 && r === "go"; t += VAD_TICK) r = vadStep(quiet, 0.05, t);
  assert.equal(r, "abort");
});

test("short press latches, hold ends the recording", () => {
  assert.equal(micRelease(HOLD_MS - 1, true, false), "latch");
  assert.equal(micRelease(HOLD_MS + 1, true, false), "release");
  assert.equal(micRelease(10, false, false), "release", "mic did not open");
  assert.equal(micRelease(10, true, true), "keep", "already latched: the next click ends it");
});
