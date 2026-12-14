# Check pipeline

A pipeline runs rules of the catalogue (`kxmodel::norm`) over the open project and keeps a report of every run with the
project. Why: [the norm check is a pipeline](../decisions/2026-12-11-norm-check-as-a-pipeline.md). The runner is
`kxcore::pipeline`, the types are `kxmodel::pipeline`.

## The file

`pipeline.json`, JSON, checked against [`pipeline.schema.json`](pipeline.schema.json) (generated from the types).

```json
{
  "format": "kloxy-pipeline",
  "version": 1,
  "name": "Freigabe",
  "triggers": ["manual", "save"],
  "gate": { "red_from": "error" },
  "steps": [
    { "run": { "group": "connections" } },
    { "name": "Kurzschluss", "run": { "rule": "conn_short_circuit" }, "severity": "error", "sheets": [101, 102] },
    { "run": { "group": "pipes" }, "enabled": false }
  ]
}
```

| Field | Meaning |
|---|---|
| `triggers` | what starts the whole pipeline besides the planner: `save`. Default `["manual"]`; a run by hand always works |
| `gate.red_from` | a finding of this severity or a worse one makes the run red: `error` (default), `warning`, `info`, or `null` for never |
| `steps[].run` | `{"rule": "<rule id>"}` or `{"group": "<group>"}`; ids are the snake case names of `RuleId` and `Group` |
| `steps[].enabled` | `false` switches the step off: it stays in the report and runs nothing |
| `steps[].severity` | every finding of the step gets this severity instead of its rule's |
| `steps[].sheets` | only findings on these sheet numbers count; empty means all |
| `steps[].name` | the name in the report; default is the name of what runs |

An unknown field, rule or group is refused with the line of the fault. A step that cannot run on the store (a check the
format does not have) is reported as not run and makes the run red.

## Where the file is

One function, `kxcore::pipeline::locate`: the file beside the project first, then the company folder.

| Where | Path |
|---|---|
| kloxy project | `<Name>.kxs/pipeline.json` |
| EWF project, and the kloxy twin of it | `<Name>.kx/pipeline.json` |
| company | `<company folder>/pipeline.json` |

## Reports

Every run keeps a report: pipeline name and layer, trigger, time, the gate, the result (red or green), the counts and per
step the rule or group, status (ran, off, not run), note, time and findings with their element ids (500 per step, the
rest is counted). A project keeps the last 20 runs.

| Store | Where the runs are | Written |
|---|---|---|
| kloxy project | `checks.json` in the project folder (schema in [`kxs.schema.json`](kxs.schema.json)); no runs, no file | with the project |
| EWF project | `checks` in the project file `<Name>.kx.json` | with the project |

A kloxy twin of an EWF project and the EWF project keep one history: saving the twin writes its runs into the project
file, and reading the EWF project again takes over runs made there. Where both sides changed the history since the last
sync, the twin keeps its own.

A run by hand counts as a change of the project until it is saved. A pipeline that starts on `save` runs while saving,
after the follow-up of the save and before the files are written, so the report belongs to the state that is saved. What
it finds never stops the save; the message of the save names the result.

The command is `check.pipeline`.
