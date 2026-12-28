import { test } from "node:test";
import assert from "node:assert/strict";
import { activeTab, defaultDock, dockFloat, floatTabs, isDockTab, moveTab, normalizeDock, setActive, setFloatRect, zoneOfTab } from "../src/dock/model.ts";

test("the chat has a full column and all tool families are available at once", () => {
  const d = defaultDock();
  assert.deepEqual(d.zones.right, ["chat"]);
  assert.deepEqual(d.zones.right2, []);
  assert.equal(activeTab(d, "left2"), "inspektor");
  for (const id of ["aggregate", "steuerung", "platz"]) assert.equal(zoneOfTab(d, id), "left2");
  for (const id of ["sps-belegung", "dp", "pruefen"]) assert.equal(zoneOfTab(d, id), "bottom");
  for (const id of ["ea", "module", "sps-katalog"]) {
    assert.equal(isDockTab(id), false);
    assert.equal(floatTabs(d, [id], "panel-old"), d);
    assert.equal(zoneOfTab(moveTab(d, id, "left"), id), null);
  }
  assert.deepEqual(normalizeDock(d), d);
});

test("window actions cannot remove a docked column or resurrect a closed window", () => {
  const d = defaultDock();
  assert.equal(dockFloat(d, "left"), d);
  assert.equal(setFloatRect(d, "left", { x: 10, y: 20, w: 400, h: 300 }), d);
  const detached = floatTabs(d, ["chat"], "panel-chat");
  const closed = dockFloat(detached, "panel-chat");
  assert.equal(zoneOfTab(closed, "chat"), "right");
  assert.equal(moveTab(closed, "chat", "panel-chat"), closed);
});

test("unknown active zones in saved layouts do not break the workspace", () => {
  const d = defaultDock();
  assert.deepEqual(normalizeDock({ ...d, active: { ...d.active, constructor: "chat" } }), d);
  assert.equal(setActive(d, "constructor", "chat"), d);
});

test("upgrade only the original two right groups and preserve deliberate docking choices", () => {
  const d = defaultDock();
  d.rev = 3;
  d.zones.left2 = ["symbole", "platz", "aggregate", "katalog", "steuerung", "sps-katalog"];
  d.hidden = ["geraete"];
  d.zones.right = ["inspektor"];
  d.zones.right2 = ["chat"];
  d.active = { left: "projekt", left2: "symbole", right: "inspektor", right2: "chat" };
  d.size.right = 414;
  const next = normalizeDock(d);
  assert.equal(next.size.right, 414);
  assert.equal(activeTab(next, "right"), "chat");
  assert.equal(activeTab(next, "left2"), "inspektor");
  assert.equal(activeTab(next, "left"), "projekt");
  assert.equal(zoneOfTab(next, "sps-katalog"), null);
  assert.deepEqual(normalizeDock(next), next);
  const floating = floatTabs(d, ["chat"], "panel-chat", null);
  const custom = normalizeDock(floating);
  assert.equal(zoneOfTab(custom, "chat"), "panel-chat");
  assert.equal(zoneOfTab(custom, "inspektor"), "right");
});
