// Texts of the chat (src/ai/chat/status.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { money, shortModel, statusLine, type StatusInput } from "../src/ai/chat/status.ts";

const cost = (o: Partial<Parameters<typeof money>[0]> = {}) => ({ tokens: [0, 0] as [number, number], cost: 0, cost_unknown: false, limit: 0, ...o });
const input = (o: Partial<StatusInput> = {}): StatusInput => ({ phase: "idle", secs: 0, latched: false, conversation: false, note: "", dragging: false, speaking: false, session: undefined, ...o });

test("money: empty before tokens, thousands shortened, unknown cost marked", () => {
  assert.equal(money(cost()), "");
  assert.equal(money(cost({ tokens: [400, 100], cost: 0.5 })), "500 Token, ca. 0.50 $");
  assert.equal(money(cost({ tokens: [1500, 500], cost: 1.234 })), "2.0k Token, ca. 1.23 $");
  assert.equal(money(cost({ tokens: [10, 10], cost_unknown: true, cost: 0.1 })), "20 Token, mind. 0.10 $");
  assert.equal(money(cost({ tokens: [10, 10], cost_unknown: true })), "20 Token, Kosten unbekannt");
});

test("shortModel: provider dropped, Claude ids with version", () => {
  assert.equal(shortModel("anthropic / claude-haiku-5-5"), "Haiku 5.5");
  assert.equal(shortModel("openai · gpt-x"), "gpt-x");
  assert.equal(shortModel("gpt-x"), "gpt-x");
});

test("statusLine: recording shows time and the hint for the way it was started", () => {
  assert.equal(statusLine(input({ phase: "recording", secs: 5 })).text, "Aufnahme 0:05: loslassen zum Erkennen, Esc bricht ab");
  assert.equal(statusLine(input({ phase: "recording", secs: 5, latched: true })).text, "Aufnahme 0:05: Knopf erneut klicken zum Erkennen, Esc bricht ab");
  assert.equal(statusLine(input({ phase: "recording", secs: 5, latched: true, conversation: true })).text, "Aufnahme 0:05: eine Pause beendet den Satz, Esc bricht ab");
  const near = statusLine(input({ phase: "recording", secs: 52.5 }));
  assert.equal(near.text, "Aufnahme 0:52: noch 8 s bis zum Zeitlimit, Esc bricht ab");
  assert.ok(near.meter && near.now);
});

test("statusLine: order of the states", () => {
  assert.equal(statusLine(input({ phase: "recognizing", note: "x" })).text, "Erkenne …");
  assert.equal(statusLine(input({ note: "Hinweis", dragging: true })).text, "Hinweis");
  assert.equal(statusLine(input({ dragging: true, speaking: true })).text, "Loslassen zum Anhängen …");
  assert.equal(statusLine(input({ speaking: true })).text, "Spricht, Esc oder Stopp unterbricht");
  const idle = statusLine(input({ session: cost({ tokens: [100, 0], cost: 0.2, limit: 2 }) }));
  assert.deepEqual(idle, { text: "100 Token, ca. 0.20 $ von 2.00 $", now: false, meter: false });
  assert.equal(statusLine(input()).text, "");
});
