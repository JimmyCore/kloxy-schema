// The stack of open windows (src/shell/panels/stack.ts): a window opened from another shows on top of it, closing returns.
// Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { layers, popPanel, pushPanel, type Panels } from "../src/shell/panels/stack.ts";

const none: Panels = { panel: null, panelStack: [] };

test("a window opened with none open stands alone, and closing it leaves none", () => {
  const s = pushPanel(none, "app.settings");
  assert.deepEqual(s, { panel: "app.settings", panelStack: [] });
  assert.deepEqual(popPanel(s), none);
  assert.deepEqual(popPanel(none), none);
});

test("a window opened from another shows on top, and closing it returns to the one below", () => {
  const s = pushPanel(pushPanel(none, "app.settings"), "proj.company");
  assert.deepEqual(s, { panel: "proj.company", panelStack: ["app.settings"] });
  assert.deepEqual(layers(s), ["app.settings", "proj.company"]);
  assert.deepEqual(popPanel(s), { panel: "app.settings", panelStack: [] });
});

test("opening the window on top again changes nothing; opening one below brings it back and closes the ones above", () => {
  const s = pushPanel(pushPanel(pushPanel(none, "a"), "b"), "c");
  assert.deepEqual(pushPanel(s, "c"), s);
  assert.deepEqual(pushPanel(s, "a"), { panel: "a", panelStack: [] });
  assert.deepEqual(pushPanel(s, "b"), { panel: "b", panelStack: ["a"] });
});

test("the order of drawing is the lowest first", () => {
  assert.deepEqual(layers(none), []);
  assert.deepEqual(layers({ panel: "c", panelStack: ["a", "b"] }), ["a", "b", "c"]);
});
