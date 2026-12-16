// Users of the company in the window (src/users/usersLogic.ts): roles, initials, editing the table and its rules.
// Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import type { User } from "../src/users/ipc.ts";
import { addUser, badgeText, has, initials, removeUser, rolesLine, sameUsers, setField, setRole, usersProblem } from "../src/users/usersLogic.ts";

const anna: User = { account: "anna", name: "Anna Muster", short: "AM", roles: ["draw", "admin"] };

test("initials come from up to three words or from the account", () => {
  assert.equal(initials("Anna Muster"), "AM");
  assert.equal(initials("andrin.witschi"), "AW");
  assert.equal(initials("hans peter muster meier"), "HPM");
  assert.equal(initials("admin"), "AD");
  assert.equal(initials(""), "");
  assert.equal(badgeText({ short: "", name: "", account: "beat.keller" }), "BK");
  assert.equal(badgeText(null), "");
});

test("everyone draws; the roles read as one line", () => {
  assert.ok(has({ roles: [] }, "draw"));
  assert.equal(rolesLine({ roles: ["admin", "standard"] }), "Zeichnen, Firmenstandard, Benutzer verwalten");
});

test("editing a row: roles on and off, initials follow the name until typed", () => {
  let l = addUser([anna]);
  l = setField(l, 1, "name", "Beat Keller");
  assert.equal(l[1].short, "BK");
  l = setField(l, 1, "short", "BKE");
  l = setField(l, 1, "name", "Beat Kellerhals");
  assert.equal(l[1].short, "BKE", "typed initials stay");
  l = setRole(l, 1, "catalog", true);
  assert.ok(has(l[1], "catalog"));
  assert.ok(!has(setRole(l, 1, "catalog", false)[1], "catalog"));
  assert.deepEqual(removeUser(l, 1), [anna]);
});

test("the list keeps its rules before it is saved", () => {
  assert.equal(usersProblem([anna]), "");
  assert.match(usersProblem([{ ...anna, roles: ["draw"] }]), /Mindestens eine Person/);
  assert.match(usersProblem([anna, { ...anna, account: "ANNA" }]), /zweimal/);
  assert.match(usersProblem(addUser([anna])), /Konto fehlt/);
  assert.match(usersProblem([{ ...anna, short: "ABCDE" }]), /höchstens 4/);
});

test("two lists are the same whatever the order of the roles", () => {
  assert.ok(sameUsers([anna], [{ ...anna, roles: ["admin", "draw"] }]));
  assert.ok(!sameUsers([anna], [{ ...anna, name: "Anna" }]));
});
