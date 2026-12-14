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
| `triggers` | what starts the whole pipeline besides the planner: `save`, or a gate: `pdf`, `print`, `release`, `write_back`. Default `["manual"]`; a run by hand always works |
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

## Gates

A pipeline that lists `pdf`, `print`, `release` or `write_back` among its triggers is a gate in front of that step. The
step runs the pipeline first and goes on only when the run is green.

| Step | Gate trigger | What a red run stops |
|---|---|---|
| PDF | `pdf` | `Workspace::export_pdf` |
| Print | `print` | `Document::print_pdf`, the temporary PDF is not written |
| Release | `release` | `Workspace::rev_release`, nothing is prepared or written, the revision stays open |
| Write-back | `write_back` | the write-back of a kloxy twin into its EWF project; the kloxy project is saved, the EWF project stays as it is |

A pipeline that does not list the trigger lets the step pass without a run. A step that cannot run (see above) and a pipeline
file that cannot be read stop the gate too.

A red gate is passed with a reason (`export_pdf_with`, `print_pdf`, `rev_release_with`, `save_with`; the command
`file.save` takes the reason as its argument). A blank reason is none. The run is kept either way; when it was passed, its
report carries `overridden`, the reason. The message of a stopped gate starts with `[Prüftor] `, so the UI knows to ask
for a reason and to repeat the step with it. An AI tool or a script gets the message and has no way to give a reason.

A release keeps its report in `revisions.json` as `check` of the revision, with the reason when it was passed, and the
revision PDF ends its change list with a record page of it (result, reason, steps, findings). Opening the revision again
drops the `check`; the next release sets it.

The status bar shows the result of the newest kept run (`Flags::check`: red or green, trigger, counts, reason); a click
runs the pipeline by hand.

## Fix blocks

A fix block repairs the findings of its rules (`kxcore::fixes`). It makes a proposal first: the list of what it would
change, with the sheets and elements, and nothing changes. Applying the proposal is one undo step on either store.
The command of a block lists its proposal with the argument `vorschau` and applies it without an argument.

| Block | Command | Rules | What it does | What stays for the planner |
|---|---|---|---|---|
| Renumber | `fix.renumber` | `dev_tag_twice` | a device or cable that shares its tag with an earlier one gets the next free number of its letters (sheet digits stay); devices and cables count in one list of taken tags. A kloxy cable is renamed in the register (`RegisterEdit::RenameCable`), an EWF cable is its symbol on a sheet and is renamed there | a tag without letters has no number to count, and an EWF tag without a symbol cannot be reached |
| Colours | `fix.colours` | `conn_colour_potential` | a conductor gets the colour its potential needs (`Edit::SetConductorColor`, kloxy projects), a core of a cable too (`Document::set_core_colours`: the cores of the register on kloxy, the colours next to the project on EWF); all in one undo step | the colour of a conductor on an EWF project: EWF keeps none there |
| Title block | `fix.titleblock` | `doc_title_field` | an empty sheet title becomes the name of the document kind of the sheet; an empty project text gets the text the project data hold for the head of the project (one change of the project file for all sheets) | a field no source knows: a project text without a value in the project data (a kloxy project holds the texts only in its head), a further title line, free fields. The result lists each one |
| Cross references | `fix.references` | `ref_place_wrong`, `ref_mirror_wrong` | the places and the contact mirrors are set to what the register says | a mirror with fewer rows than its coil has contacts |

An edit, a command and saving already follow cross references and contact mirrors; the block repairs what a project
brings along (made elsewhere, opened without a change since).
