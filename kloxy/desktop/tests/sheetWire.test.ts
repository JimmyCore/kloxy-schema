// Übertragung an gelöste Blatt-Fenster (src/shell/sheetWire.ts). Lauf: `node --test "tests/*.test.ts"` im Ordner desktop.

import { test } from "node:test";
import assert from "node:assert/strict";
import { pack, unpack } from "../src/shell/sheetWire.ts";

test("Set übersteht die Reise als JSON, auch verschachtelt", () => {
  const msg = { call: "setProposal", args: [{ page: 101, ids: new Set([4, 9]) }] };
  const wire = JSON.parse(JSON.stringify(pack(msg)));
  const back = unpack<typeof msg>(wire);
  assert.ok(back.args[0].ids instanceof Set);
  assert.deepEqual([...back.args[0].ids], [4, 9]);
  assert.equal(back.args[0].page, 101);
});

test("anderes bleibt, wie es ist", () => {
  const msg = { call: "refresh", args: [[101, 102], 7, null, { a: [1, { b: "x" }] }] };
  assert.deepEqual(unpack(JSON.parse(JSON.stringify(pack(msg)))), msg);
  assert.equal(pack(undefined), null);
});
