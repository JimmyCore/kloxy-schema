// Logic of the device type tab in the symbol editor (src/symbols/devTypeLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { addConn, allConns, confirmConns, connOfPin, estimatedCount, partFromDrawing, patchConn, removeConn, removePart, setMain, setPinConn, shownAt, typeLabel, unshown } from "../src/symbols/devTypeLogic.ts";
import type { DeviceType } from "../src/symbols/ipcDevType.ts";

const contactor = (): DeviceType => ({
  id: "geraet.muster-k3",
  version: 1,
  maker: "Muster",
  typ: "K3",
  name: "Schütz",
  connections: ["A1", "A2", "13", "14"].map((name) => ({ name, role: "other" })),
  options: [{ key: "hk", label: "Hilfskontakt", connections: [{ name: "21" }, { name: "22" }] }],
  parts: [
    { symbol: "FEK001", main: true, pins: [{ pin: 0, conn: "A1", origin: "estimated" }, { pin: 1, conn: "A2", origin: "estimated" }] },
    { symbol: "FE1001", pins: [{ pin: 0, conn: "13" }] },
  ],
});

test("connections of options count, each name once, and what is not shown", () => {
  const t = contactor();
  assert.deepEqual(allConns(t).map((c) => `${c.name}${c.option ? `/${c.option}` : ""}`), ["A1", "A2", "13", "14", "21/Hilfskontakt", "22/Hilfskontakt"]);
  assert.deepEqual(unshown(t), ["14", "21", "22"]);
  assert.deepEqual(shownAt(t, "A2"), [[0, 1]]);
  assert.equal(typeLabel(t), "Muster K3 Schütz");
});

test("a pin is given a connection by hand, or cleared", () => {
  let t = setPinConn(contactor(), 1, 1, "14");
  assert.equal(connOfPin(t, 1, 1), "14");
  assert.deepEqual(t.parts![1].pins, [{ pin: 0, conn: "13" }, { pin: 1, conn: "14", origin: "stored" }]);
  t = setPinConn(t, 0, 0, "");
  assert.equal(connOfPin(t, 0, 0), "");
  assert.deepEqual(unshown(t), ["A1", "21", "22"]);
});

test("one main symbol; removing it makes the first remaining one main", () => {
  let t = setMain(contactor(), 1);
  assert.deepEqual(t.parts!.map((p) => !!p.main), [false, true]);
  t = removePart(t, 1);
  assert.deepEqual(t.parts!.map((p) => !!p.main), [true]);
});

test("a renamed connection follows into the pins, a removed one leaves them", () => {
  let t = patchConn(contactor(), 2, { name: "53" });
  assert.equal(connOfPin(t, 1, 0), "53");
  t = removeConn(t, 2);
  assert.deepEqual(t.parts![1].pins, []);
  t = addConn(t);
  assert.equal(t.connections.at(-1)!.name, "4");
});

test("connections assigned on the drawing surface map to the pins of their name", () => {
  const part = { symbol: "FE1001", pins: [{ pin: 0, conn: "13" }, { pin: 1, conn: "99" }] };
  // pin 2 drawn for 14, pin 1 renamed to 13: 13 moves there, 99 loses its pin
  const p = partFromDrawing(part, ["x", "13", "14"], ["13", "14"]);
  assert.deepEqual(p.pins, [
    { pin: 1, conn: "13", origin: "stored" },
    { pin: 2, conn: "14", origin: "stored" },
  ]);
  // nothing assigned: the mappings stay, those of pins that no longer exist go
  assert.deepEqual(partFromDrawing(part, ["a"], []).pins, [{ pin: 0, conn: "13" }]);
});

test("estimated connections are confirmed one by one, all at once, or by correcting them", () => {
  const t: DeviceType = {
    id: "geraet.p",
    version: 0,
    maker: "M",
    typ: "P",
    connections: [
      { name: "L", role: "l", origin: "estimated" },
      { name: "N", role: "n", origin: "estimated" },
      { name: "PE", role: "pe", origin: "stored" },
    ],
    options: [{ key: "st", label: "Störmeldung", connections: [{ name: "11", origin: "estimated" }] }],
  };
  assert.equal(estimatedCount(t), 3);
  const one = confirmConns(t, 0);
  assert.deepEqual(one.connections.map((c) => c.origin), ["stored", "estimated", "stored"]);
  assert.equal(one.options?.[0].connections[0].origin, "estimated", "one connection leaves the options alone");
  assert.equal(estimatedCount(confirmConns(t)), 0);
  assert.equal(patchConn(t, 1, { role: "l" }).connections[1].origin, "stored", "a correction confirms");
});
