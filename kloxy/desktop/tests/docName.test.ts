// The name of a schematic (src/commands/docName.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { docName } from "../src/commands/docName.ts";

test("an EWF project and a kloxy schematic show their folder name without the extension", () => {
  assert.equal(docName("C:\\Projekte\\Halle.ewf"), "Halle");
  assert.equal(docName("C:/Projekte/Halle.KXS"), "Halle");
  assert.equal(docName("C:\\Projekte\\Halle.ewd"), "Halle.ewd");
  assert.equal(docName(""), "");
  assert.equal(docName(null), "");
});
