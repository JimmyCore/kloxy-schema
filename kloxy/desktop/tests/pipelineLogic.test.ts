// Logic of the pipeline editor (src/check/pipelineLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  addStep,
  countsText,
  dropIndex,
  editOf,
  fieldValue,
  freeId,
  moveStep,
  nudgeStep,
  originText,
  paramAsSetting,
  parseSheets,
  patchStep,
  removeStep,
  reportName,
  resultAt,
  resultText,
  rowAt,
  runText,
  searchKinds,
  stepId,
  stepsOf,
  stepTitle,
  targetKey,
  toggleTrigger,
  withField,
} from "../src/check/pipelineLogic.ts";
import type { PipelineView, Report, Step, StepKind, StepReport } from "../src/check/pipelineIpc.ts";

const group = (g: string): Step => ({ id: `group:${g}`, run: { group: g } });
const steps = (): Step[] => [group("connections"), group("pipes"), { id: "rule:dev_loose", run: { rule: "dev_loose" } }, group("texts")];
const ids = (list: Step[]) => list.map(stepId);

test("a step is named by its id, else by what it runs", () => {
  assert.equal(stepId({ run: { rule: "dev_loose" } }), "rule:dev_loose");
  assert.equal(targetKey({ group: "pipes" }), "group:pipes");
  assert.equal(stepId({ id: "mine", run: { group: "pipes" } }), "mine");
});

test("a new step gets a free id and the same rule twice is counted", () => {
  const list = steps();
  assert.equal(freeId(list, { rule: "dev_loose" }), "rule:dev_loose#2");
  assert.equal(freeId(list, { rule: "conn_short_circuit" }), "rule:conn_short_circuit");
  const twice = addStep(addStep(list, { rule: "dev_loose" }), { rule: "dev_loose" });
  assert.deepEqual(ids(twice).slice(-2), ["rule:dev_loose#2", "rule:dev_loose#3"]);
  assert.equal(list.length, 4, "the list is not changed in place");
});

test("a step is removed by id", () => {
  assert.deepEqual(ids(removeStep(steps(), "group:pipes")), ["group:connections", "rule:dev_loose", "group:texts"]);
  assert.deepEqual(ids(removeStep(steps(), "gibt.es.nicht")), ids(steps()));
});

test("a step is moved to a place and by one", () => {
  assert.deepEqual(ids(moveStep(steps(), "group:texts", 0)), ["group:texts", "group:connections", "group:pipes", "rule:dev_loose"]);
  assert.deepEqual(ids(moveStep(steps(), "group:connections", 99)), ["group:pipes", "rule:dev_loose", "group:texts", "group:connections"]);
  assert.deepEqual(ids(moveStep(steps(), "group:connections", -3)), ids(steps()));
  assert.deepEqual(ids(nudgeStep(steps(), "group:pipes", 1)), ["group:connections", "rule:dev_loose", "group:pipes", "group:texts"]);
  assert.deepEqual(ids(nudgeStep(steps(), "group:pipes", -1)), ["group:pipes", "group:connections", "rule:dev_loose", "group:texts"]);
  assert.deepEqual(ids(nudgeStep(steps(), "group:connections", -1)), ids(steps()), "the first step stays first");
  assert.deepEqual(ids(nudgeStep(steps(), "group:texts", 1)), ids(steps()), "the last step stays last");
});

test("a drop puts the dragged step where the row it is dropped on was", () => {
  const list = steps();
  const down = moveStep(list, "group:connections", dropIndex(list, "group:connections", "rule:dev_loose"));
  assert.deepEqual(ids(down), ["group:pipes", "rule:dev_loose", "group:connections", "group:texts"]);
  const up = moveStep(list, "group:texts", dropIndex(list, "group:texts", "group:pipes"));
  assert.deepEqual(ids(up), ["group:connections", "group:texts", "group:pipes", "rule:dev_loose"]);
  assert.equal(dropIndex(list, "group:texts", "nirgends"), -1);
});

test("a field is set and the default is left out as the file leaves it", () => {
  let s: Step = group("pipes");
  s = withField(s, "enabled", false);
  assert.equal(s.enabled, false);
  assert.equal(fieldValue(s, "enabled"), false);
  s = withField(s, "enabled", true);
  assert.ok(!("enabled" in s), "switched on again leaves no field");
  s = withField(s, "severity", "error");
  assert.equal(s.severity, "error");
  assert.equal(fieldValue(s, "severity"), "error");
  s = withField(s, "severity", "");
  assert.ok(!("severity" in s) && fieldValue(s, "severity") === "");
  s = withField(s, "name", "  Rohre  ");
  assert.equal(s.name, "Rohre");
  s = withField(s, "name", "   ");
  assert.ok(!("name" in s));
  s = withField(s, "sheets", [101, 102]);
  assert.equal(fieldValue(s, "sheets"), "101, 102");
  s = withField(s, "sheets", []);
  assert.ok(!("sheets" in s) && fieldValue(s, "sheets") === "");
});

test("a change of one step leaves the others as they are", () => {
  const list = patchStep(steps(), "group:pipes", (s) => withField(s, "enabled", false));
  assert.equal(list[1].enabled, false);
  assert.ok(list.filter((_, i) => i !== 1).every((s) => s.enabled === undefined));
});

test("sheet numbers are read from text", () => {
  assert.deepEqual(parseSheets("101, 102;103  104"), { ok: true, value: [101, 102, 103, 104] });
  assert.deepEqual(parseSheets(""), { ok: true, value: [] });
  assert.deepEqual(parseSheets("5,5,6"), { ok: true, value: [5, 6] });
  assert.deepEqual(parseSheets("101, x"), { ok: false, why: "«x» ist keine Blattnummer" });
  assert.equal(parseSheets("0").ok, false);
  assert.equal(parseSheets("-3").ok, false);
});

const kinds: StepKind[] = [
  { run: { group: "connections" }, label: "Verbindungen", group: "connections", group_label: "Verbindungen", what: "Alle Regeln der Gruppe", clause: "", severity: null, params: [] },
  { run: { rule: "conn_short_circuit" }, label: "Kurzschluss", group: "connections", group_label: "Verbindungen", what: "Beide Anschlüsse eines Schaltwegs liegen auf derselben Leitung", clause: "IEC 61082-1, Stromlaufplan", severity: "error", params: [] },
  { run: { group: "pipes" }, label: "Rohrnetz", group: "pipes", group_label: "Rohrnetz", what: "Alle Regeln der Gruppe", clause: "", severity: null, params: [] },
  { run: { rule: "pipe_open_end" }, label: "Rohrnetz", group: "pipes", group_label: "Rohrnetz", what: "Ein Rohr endet im Leeren", clause: "kloxy, Prinzipschema", severity: "warning", params: [] },
];

test("the catalogue is searched by every word in name, group, text and clause", () => {
  assert.equal(searchKinds(kinds, "").flatMap((g) => g.kinds).length, 4);
  assert.deepEqual(searchKinds(kinds, "kurzschluss").flatMap((g) => g.kinds.map((k) => targetKey(k.run))), ["rule:conn_short_circuit"]);
  assert.deepEqual(searchKinds(kinds, "iec 61082").flatMap((g) => g.kinds.map((k) => k.label)), ["Kurzschluss"]);
  assert.deepEqual(searchKinds(kinds, "leeren rohr").map((g) => g.group), ["pipes"]);
  assert.deepEqual(searchKinds(kinds, "ROHRNETZ")[0].kinds.length, 2);
  assert.deepEqual(searchKinds(kinds, "gibt es nicht"), []);
  assert.deepEqual(searchKinds(kinds, "")[0].kinds[0].run, { group: "connections" }, "the group step comes first in its group");
});

test("the name of a step in the list", () => {
  assert.equal(stepTitle(kinds, { run: { rule: "conn_short_circuit" } }), "Kurzschluss");
  assert.equal(stepTitle(kinds, { run: { rule: "conn_short_circuit" }, name: "Eigener" }), "Eigener");
  assert.equal(stepTitle(kinds, { id: "x", run: { rule: "unbekannt" } }), "x");
});

test("the origin of a step as the list says it", () => {
  assert.equal(originText("profile", []), "Profil");
  assert.equal(originText("company", ["project"]), "Firma, im Projekt geändert");
  assert.equal(originText("profile", ["company", "project"]), "Profil, in der Firma und im Projekt geändert");
});

test("triggers are switched on and off and a run by hand stays", () => {
  assert.deepEqual(toggleTrigger(["manual"], "save"), ["manual", "save"]);
  assert.deepEqual(toggleTrigger(["manual", "save", "pdf"], "save"), ["manual", "pdf"]);
  assert.deepEqual(toggleTrigger([], "release"), ["manual", "release"]);
});

test("a parameter becomes the control definition of a setting", () => {
  const d = paramAsSetting({ field: "severity", label: "Schwere", help: "h", kind: { type: "choice", options: [{ value: "", label: "Wie die Regel" }] } }, "pipeline.severity");
  assert.deepEqual([d.key, d.label, d.kind.type], ["pipeline.severity", "Schwere", "choice"]);
  assert.equal(paramAsSetting({ field: "enabled", label: "Aktiv", help: "", kind: { type: "switch" } }, "k").kind.type, "switch");
  assert.equal(paramAsSetting({ field: "sheets", label: "Blätter", help: "", kind: { type: "numbers" } }, "k").kind.type, "text");
});

const stepReport = (name: string, run: Step["run"], status: StepReport["status"], error = 0, warning = 0, info = 0, note = ""): StepReport => ({ name, run, status, note, ms: 1, counts: { error, warning, info } });

test("the result of a step in words", () => {
  assert.equal(resultText(stepReport("a", { group: "pipes" }, "ran", 1, 2, 1)), "1 Fehler, 2 Warnungen, 1 Hinweis");
  assert.equal(resultText(stepReport("a", { group: "pipes" }, "ran")), "Keine Befunde");
  assert.equal(resultText(stepReport("a", { group: "pipes" }, "ran", 0, 0, 0, "Kein Prinzipblatt")), "Kein Prinzipblatt");
  assert.equal(resultText(stepReport("a", { group: "pipes" }, "off")), "Aus");
  assert.equal(resultText(stepReport("a", { group: "attributes" }, "not_run", 0, 0, 0, "nur in KXS")), "Lief nicht: nur in KXS");
  assert.equal(countsText({ error: 0, warning: 0, info: 0 }), "");
});

test("a report belongs to the steps it was made for", () => {
  const list = steps();
  const report: Report = {
    pipeline: "P",
    layer: "project",
    trigger: "manual",
    at: 0,
    ms: 12,
    gate: { red_from: "error" },
    red: true,
    counts: { error: 2, warning: 0, info: 1 },
    steps: list.map((s) => stepReport("x", s.run, "ran")),
  };
  assert.equal(runText(report), "Rot, 2 Fehler, 1 Hinweis, 12 ms");
  assert.equal(runText({ ...report, red: false, counts: { error: 0, warning: 0, info: 0 } }), "Grün, keine Befunde, 12 ms");
  assert.ok(resultAt(report, list, 2));
  assert.equal(resultAt(report, removeStep(list, "group:pipes"), 1), null, "a step more or less: the report is old");
  assert.equal(resultAt(report, moveStep(list, "group:texts", 0), 0), null, "another order: the report is old");
  assert.equal(resultAt(null, list, 0), null);
});

test("the view gives the steps with their ids and the edit to send", () => {
  const view: PipelineView = {
    scope: "project",
    exists: true,
    name: "Freigabe",
    triggers: ["manual", "release"],
    gate: { red_from: "warning" },
    profile: "",
    profile_in_use: "iec-basis",
    profiles: [],
    steps: [{ id: "group:pipes", step: { run: { group: "pipes" } }, origin: "profile", overridden: [] }],
    editable: true,
    why_not: "",
    project_open: true,
  };
  const list = stepsOf(view);
  assert.deepEqual(list, [{ run: { group: "pipes" }, id: "group:pipes" }]);
  assert.deepEqual(editOf(view, addStep(list, { rule: "dev_loose" })), { name: "Freigabe", triggers: ["manual", "release"], gate: { red_from: "warning" }, steps: [{ run: { group: "pipes" }, id: "group:pipes" }, { id: "rule:dev_loose", run: { rule: "dev_loose" } }] });
});

test("the row under the pointer, and the nearest one beyond the ends", () => {
  const rows = [{ id: "a", top: 10, bottom: 40 }, { id: "b", top: 40, bottom: 70 }, { id: "c", top: 70, bottom: 100 }];
  assert.equal(rowAt(rows, 45), "b");
  assert.equal(rowAt(rows, 40), "b", "the edge belongs to the lower row");
  assert.equal(rowAt(rows, -50), "a");
  assert.equal(rowAt(rows, 900), "c");
  assert.equal(rowAt([], 5), null);
});

test("a step of the report is called by its name or by the rule or group it runs", () => {
  assert.equal(reportName(stepReport("connections", { group: "connections" }, "ran"), kinds), "Verbindungen");
  assert.equal(reportName(stepReport("Kurzschluss", { rule: "conn_short_circuit" }, "ran"), kinds), "Kurzschluss");
  assert.equal(reportName(stepReport("Meine Prüfung", { group: "pipes" }, "ran"), kinds), "Meine Prüfung");
  assert.equal(reportName(stepReport("unbekannt", { rule: "no_such_rule" }, "ran"), kinds), "unbekannt");
});
