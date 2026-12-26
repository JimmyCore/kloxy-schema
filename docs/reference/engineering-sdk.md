# Kloxy engineering SDK

The local CLI and the [editor script host](agent-scripts.md) share engineering operations.
They expose different contracts. Start with `kloxy-cli help --json` and
`kloxy-cli capabilities --json` on the machine that will run the job.

## Available workflows

| Goal | Entry point | Result |
|---|---|---|
| Inspect contracts offline | [Discovery](#offline-contract-discovery) | Schemas, examples, types and input validation. |
| Plan H01 from a partial brief | [Single file](#run-a-local-typescript-entry-on-windows) or [manifest](#multi-file-windows-heating-jobs) | A private planning draft. The KXS starts with an empty sheet. |
| Draw H01 from a new manifest | [Mixed heating](#draw-a-mixed-heating-group) | A private draft with linked principle, field and control sheets. |
| Approve, discard or recover | [Review and recovery](#approve-or-discard-a-running-manifest) | Inspect the actual preview and recover a retained revision. |
| Inspect a planning decision | [Context queries](#context-for-a-coding-agent) | Read the saved revision from the CLI or inspect a staged proposal in the script. |
| Open an example with drawings | [Bundled examples](#offline-contract-discovery) | Five training cases, each in two sheet profiles. |
| Change an existing KXP | [Native project scripts](#native-project-scripts) | Propose facts, attach, rename or detach drawings and publish a reviewed copy or private recovery archive. |
| Deliver a native project | [Copy and reopen](#script-independent-handover) | A KXP and its KXS drawings in a separate directory. |

A successful job can still report `verdict: "incomplete"`. Check the actual drawing objects
and unresolved requirements. The [full drawing script](sdk-contract.md#script-example) describes the target
API. The [work plan](../README.md#coding-agent-workflow) owns acceptance and the
[SDK decision](../decisions/2026-12-22-local-engineering-sdk.md) defines the external boundary.

## Engineering agent

Use `kloxy-cli agent contract --json` to discover the installed version, feature
names, hashes and request examples. `agent skill` exports the matching guide and
interface notes. `native types` includes AgentPlan, AgentComparison and DrawingReview.
The [coding workflow](../guides/kloxy-schematic-planning/references/interfaces.md)
starts with a German brief. Provide the supported facts as the structured request.
The agent interprets the text. The local host checks the request against the selected
revision and returns advice without writing. Reuse the same request in the drawing
transaction to retain its constraints. Inspect the [drawing review](#drawing-review)
before asking the planner to adopt an editable copy.

Run the offline comparison in a new directory from the same installed build.

```powershell
kloxy-cli agent replay PublicRun --json
kloxy-cli agent check PublicRun --json
```

The first command creates ten public training projects and a comparison file for
each caller and project. It writes `candidate.json` last. The second command reopens
the projects, checks build and input pins, repeats both clients and compares the
saved results. Missing files, duplicate rows, changed revisions and mismatches
prevent a successful check. Use a fresh directory after an interrupted export.
Elapsed milliseconds are observations from the first run. They are never an
acceptance threshold. A successful comparison can contain open engineering findings.
Keep the directory with the executable used for the run.

## Offline contract discovery

Build the [independent host](../../kloxy/crates/kxcli/src/main.rs) with `cargo build -p kxcli`.
Use `kloxy-cli capabilities --json` for the available contracts and executable operations.
Use `describe kx.plant.pump --json` or `describe kx.plant.ensure --json` for a schema and example.
Pass a JSON envelope with `version` and the example under `input` on standard input to
`check-input <id> --json`. The limit is 64 KiB. Use `types --json` for TypeScript definitions.
A successful check confirms the input shape only. Check `execution`, `executionScope` and
`manifest` before running a job. If the worker is unavailable, `isolation --json` reports the
failure. Keep isolation enabled. The native `open` and `copy` commands do not run scripts.
A caller's confirmation flag has no authority over the project or its evidence.

The fixed [heating example](../../kloxy/crates/kxcore/src/ai/worker/heating.ts) runs with
`kloxy-cli example heating --job School --json` in a new directory. Pass one JSON object on
standard input with `version` set to 1, the [test standard](../../kloxy/crates/kxcore/tests/it/ki/public_planning/company/Standard/standard.json)
as `profile` and the [heating brief](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating.json)
as `brief`. The host stages the two operations, applies them only to that private draft and
checks the reopened revision. Existing targets are refused. A failed run may leave a private
draft for inspection. The resulting proposal still requires engineering review.

The example returns the ordered operation IDs in `operations` alongside the call count.
The [Rust host](../../kloxy/crates/kxcore/src/ai/worker/heating.rs) can stage a structured
batch with `stage_calls` or run a script with `stage`. Both require the selected job,
base revision, cancellation handle and current grant. Inspect the affected IDs before
consuming the preview once. Dropping it discards the change. The host can transfer the
private job into the editor with `into_workspace` to preserve its in-session undo history.

For an editable training drawing run
`kloxy-cli example h01-ch --job School --json` or
`kloxy-cli example h01-compact --job Compact --json`. Use a fresh directory under a trusted
parent. Both presets use bundled data and need no standard input. After reopening, the
[feedback review](../../kloxy/crates/kxcore/src/ai/evidence/heating.rs) checks the pump's
principle ports, separate command and feedback pins, X2, the linked input on E0 and the
corresponding data point row. `feedback.verified` applies only to this path. The report
retains missing bindings in `feedback.gaps` and sets `issued` to false. The whole design
remains incomplete. Exit 5 signals missing evidence or a failed check.

The other public drawings use `l01` (ventilation), `k01` (cooling), `r01` (room type) and
`combined` (water and air), each with `-ch` or `-compact`. For example, run
`kloxy-cli example combined-compact --job SchoolCombined --json`. The
[signal review](../../kloxy/crates/kxcore/src/ai/evidence/training.rs) compares the expected
point IDs, source rows, principle links and drawn nets after reopening. `drawing.paths`
distinguishes open bus assignments from open I/O channels. Two bus points can share a
physical connector. The room example represents one type with a quantity of 24.

## Local workflow

Discover the job argument contracts with `capabilities --json` under `jobs`.
For each ID, `describe <id>` and `help <id>` return the version, command syntax,
argument schema, example arguments and separate stdin guidance. For example,
send `{"version":1,"input":{"job":"Schule Zürich","revision":"r1","page":101}}`
to `check-input kx.job.render`. This validates the argument envelope offline.
The command itself checks project state, revision and permissions. Trace and explain
use the query command. Discard is a decision on the private review pipe.

Use `open <path>` with an explicit KXP, KXS or EWF path. Drawing inspection reports
format, sheet count, conversion notes and standalone or linked status. Ambiguous
ownership stops the job. Copy and rename require a native KXP.

Use a new job directory and select a project explicitly. Check `help --json` on the
installed build. Use `test --job <directory> --revision <revision>` with a JSON document on stdin
such as `{"version":1,"assertions":[{"pointer":"/items/0","equals":"H01"}]}`.
Supply 1 to 128 JSON Pointer comparisons against the reopened resume response.
Missing values fail even when expecting null. A mismatch exits with 5 and a stale
revision exits with 4. Passing these checks grants no engineering release.

Use `render --job <directory> --revision <revision> --page <number>` for one inline
SVG up to 8 MiB with its UTF-8 length and SHA-256 digest.
For a portable draft, pass the exact image digest from that render to
`review --job <directory> --revision <revision> --page <number> --expect <sha256> --json`.
Optionally include `--against <prior-directory> --base <prior-revision>` before `--json`
to compare the same sheet of two private jobs. Save stdout locally as JSON. The command
does not create a file, issue a revision or send the drawing anywhere. A stale image or
revision returns exit 4. The combined report is limited to 8 MiB.

Each selected page includes the SVG, its byte length and digest, the PDF digest and
print warnings, paper size, object bounds and local register rows. Bounds use native
left, bottom, right and top coordinates. A row key such as `pin/7` resolves through
object 7 to its region. The form has its own region. The comparison contains changed
rows and regions, including pin changes when the ink is unchanged. It excludes sheets
outside this selection. A digest binds the draft evidence but grants no approval.

Use `diff --job <directory> --revision <revision> --against <prior-directory> --base <prior-revision>`
to compare two saved private jobs with the same project number. The report covers
planning objects, effective properties, dependencies, item origins and rendered sheet
digests. It excludes nonvisual drawing metadata and external source contents.
Limits are 4096 planning keys and 256 sheets across both drafts.
Treat `executionUnavailable` as a failed operation. To generate an H01 planning draft
use the [single entry](#run-a-local-typescript-entry-on-windows) or
[multiple files](#multi-file-windows-heating-jobs).

### Private heating draft in the core

The first [host implementation](../../kloxy/crates/kxcore/src/plant/jobs.rs) accepts a new
directory, host bindings, a versioned standard and the [H01 brief](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating.json).
The [executable example](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs)
uses both sheet presets. The host reserves a fresh private draft. A completed directory contains
the relative pair `Project.kxp` and `Project.kxs` plus `job.json` with input evidence and the profile.
The generation sheet structure is set at project scope. The profile name and version are recorded
in the project header. This does not certify compliance with the profile.

Resolve `heating/main` with `HeatingJob::ensure_plant`, then pass its reference to
`preview_pump` for `circulation`. The preview covers the associated brief in one batch.
The returned IDs are planning items H01 and H01.PU001. The script cannot confirm facts or
promote unreviewed equipment to installed hardware. Drop the preview to cancel or apply it
to the private project. Only the host may choose the draft and protection policy. Opening
the drawing in Studio needs neither the script nor a model. This slice handles one new native
drawing. Existing multi-drawing jobs and cross-module publication are separate steps.

### Initialise and inspect a heating job

For the H01 job, `init School --profile Kloxy-CH` reads the same version, profile
and heating brief JSON on standard input as `example heating`. It creates a blank native
project. A second invocation targeting that directory returns 4 without replacing it.
Run `inspect --job School --scope project` in a fresh process for the saved revision,
profile and planning IDs. Run `validate --job School` for the required planning fields
and effective decision owners. A null decision means the field is unresolved.
The incomplete release evidence returns 5 even when native reopen succeeded.

### Run a local TypeScript entry on Windows

Install the locked desktop dependencies before building. The compiler and standard library
are embedded at build time. The copied CLI needs no Node installation or network service.
Run `kloxy-cli isolation --json` to exercise restricted file, network and process access,
cancellation, permission loss, call limits and a Studio tool in disposable processes.

Use the blank H01 directory created by `init` above. Save the following as `School/main.ts`.

~~~ts
const source = kx.inputs.require("heating", {version: "1"})
const circuit = kx.plant.ensure({type: "mixedHeating", label: "H01", key: "heating/main", source})
return circuit.pump({connection: "wired", key: "circulation", source, power: {state: "unknown"}})
~~~

~~~text
kloxy-cli check --job School --entry main.ts --json
kloxy-cli run --job School --entry main.ts --preview --json
kloxy-cli run --job School --entry main.ts --draft --json
kloxy-cli inspect --job School --scope project --json
kloxy-cli validate --job School --json
~~~

The installed process test `offline_contract_discovery_in_an_independent_process`
compares the preview, affected IDs, unchanged source on failure, reopened revision and
empty repeat. The private H01 job supports plant and pump edits, staged assemblies and scoped context queries. Use a manifest for imports. A single `--entry` is a TypeScript function body up to 64 KiB.
The worker checks its immutable source before evaluating it. Wrong units return 2.
A denied operation or failed isolation returns 3. A busy writer returns 4.
The final command returns 5 until release evidence exists.

Studio and CLI start their own executable with a private worker argument. Windows
creates an AppContainer without capabilities and a one-process job with a memory limit.
Both directions share 8 MiB of JSON payload across the initial request, tool calls,
replies and final result. The sender checks the remaining budget before writing a frame.
Use independent files for declared sources and native job data. The host rejects
multiply linked inputs and checks the resolved Windows file handle against its expected path. Only the host can dispatch
tools or retain the private proposal. If process setup fails the application returns an error.
Standalone library fixtures still exercise the embedded engine directly. The startup probe
checks a temporary sentinel and loopback. It does not certify all filesystem ACLs or networks.

### Native project copies

For native projects the installed executable supports explicit inspection and copying.
These commands use the host directly and do not execute project scripts.

```text
kloxy-cli open "School/Project.kxp" --json
kloxy-cli copy "School/Project.kxp" --job "School draft" --rename 1 "Heating" --json
kloxy-cli open "School draft/Project.kxp" --json
```

Use an actual drawing ID returned by `open` in place of 1. Omit the entire
`--rename` option for an unchanged copy. Inspection returns the member IDs,
labels and relative paths. Copy returns the new project path. Invalid projects,
IDs and labels return exit code 2. Publication failures and existing destinations
return 4. Copy does not grant approval or release documents.

The trusted Rust host can open an existing native KXP with
[ProjectDraft](../../kloxy/crates/kxcore/src/plant/jobs/membership.rs). Inspect the draft
with `project()`, attach a standalone KXS, rename a drawing label or detach an unused
member by stable ID. Dropping the draft cancels all proposed changes. Publish to
a fresh directory outside the source project. The copy contains the KXP and native
drawing files, including any detached drawings as standalone files. Job manifests,
sidecars, unrelated files and EWF conversions are outside this operation.

Undoing an attachment releases the source from the active copy. Redo rechecks its
saved contents. A new attachment after undo replaces the redo branch. The original
standalone drawing stays in place.

The host checks relative paths, collisions, source changes and membership after
reopening the staged files. A changed source or a failed step leaves the target
unpublished. The host controls file selection and publication.

### Multi-file Windows heating jobs

In a new `Scripts/` directory place `school.job.json` beside the two source files and
`inputs.json`. Run the commands below from that directory. Use the same JSON
envelope for `inputs.json` as for [initialisation](#initialise-and-inspect-a-heating-job). Version 1 selects the embedded H01 contracts.
The host never takes a destination, a permission or an approval from the manifest.

```json
{
  "version": 1,
  "profile": "Kloxy-CH",
  "inputs": "inputs.json",
  "entry": "main.ts",
  "files": ["main.ts", "pump.ts"],
  "repair": true
}
```

In `main.ts` export a synchronous function with the SDK parameter.

```ts
import {pump} from "./pump"
export function main(kx: HeatingApi) {
  const source = kx.inputs.require("heating", {version: "1"})
  const group = kx.plant.ensure({key: "heating/main", label: "H01", type: "mixedHeating", source})
  return pump(group, source)
}
```

In `pump.ts` use the same contract for the group and its evidence.

```ts
export function pump(group: ReturnType<HeatingApi["plant"]["ensure"]>, source: EnsurePlantInput["source"]) {
  return group.pump({key: "circulation", connection: "wired", power: {state: "unknown"}, source})
}
```

```text
kloxy-cli check --manifest school.job.json --json
kloxy-cli run --manifest school.job.json --preview --json
kloxy-cli run --manifest school.job.json --draft --expect <previewId> --json
kloxy-cli inspect --job school.job.draft --scope project --json
kloxy-cli validate --job school.job.draft --json
```

The optional `--expect` compares the returned preview ID against a fresh evaluation.
It covers the destination, manifest, inputs, file contents, base revision, repairs and
proposed impact. A mismatch returns 4 without applying. It confers no authority.
A fresh build stages the native project, reopens it and publishes the directory once.
The output is `school.job.draft/` **beside the manifest**. It shares the lifetime of its
parent directory. [Copy the native project](#script-independent-handover) before removing
any job files.
Preview and failed builds discard staging. Existing destinations return 4. For an
existing private heating job omit `inputs` and specify `--job school.job.draft` after
the manifest filename. This uses the existing project writer and its revision check.
Repeating an unchanged operation leaves the revision unchanged.

Use at most 32 declared UTF-8 TypeScript files and 64 KiB for the serialized graph.
All files must be reachable by static `./` imports. The isolated compiler rejects
cycles, unused files, undeclared dependencies, dynamic imports and packages.
The default is strict rejection. With `repair` enabled a single TypeScript spelling
diagnostic for a unique SDK method can trigger a correction in memory. Each retry
checks the full graph. The budget is three corrections. Repeated findings stop.
The `repairs` array records the original diagnostic, file, line and replacement.
Source files, evidence, units and equipment keys are never rewritten. This mechanism
does not infer missing engineering facts or repair drawings.

### Draw a mixed heating group

Use a fresh manifest with the H01 input above. Request the drawings after the assembly.
The following synthetic example requires a matching 450 W data sheet row, water as
medium, wired pump and both wired sensors, and a valve actuation of `2-10V`.
Keep the source, author, version and location on each reading.

```ts
export function main(kx: HeatingApi) {
  const source = kx.inputs.require("heating", { version: "1" })
  const group = kx.plant.ensure({ key: "heating/main", label: "H01", type: "mixedHeating", source })
  group.assembly({ key: "circulation", connection: "wired",
    power: { state: "known", value: 450, unit: "W" }, source })
  return kx.drawMixed({ title: "Nord", feedback: "independentContact", input: "E0" })
}
```

Run the manifest with `--preview`. For unknown pump power, keep the request at
`{ state: "unknown" }` and omit the power reading. Inspect `drawing.missing` on
an incomplete preview. A complete preview reports the sheets, device placements,
named pins, points and draft revision. Publish with `--draft --expect PREVIEW_ID`
or the interactive review below. The host checks the reopened run indication at E0.
This models a requested independent contact. Equipment ratings, protection,
unassigned channels and real feedback still need engineering review. The result
remains unverified and cannot overwrite an existing job.

### Approve or discard a running manifest

Use a child process with private stdin and stdout pipes. Read one JSON object per
line. Keep stdin open while waiting for the proposal.

```text
kloxy-cli run --manifest school.job.json --review --json
kloxy-cli run --manifest edit.job.json --job school.job.draft --review --json
```

On success the first line has `status` equal to `awaitingApproval`, the computed
`preview` and its `previewId`. An error may end the process before this line.
Inspect the proposed changes and repairs. Send exactly one UTF-8 line with the
actual ID to approve, or the discard decision to cancel.

```json
{"action":"apply","previewId":"ID_FROM_THE_CURRENT_PROPOSAL"}
```

```json
{"action":"discard"}
```

Only the launching host owns that decision. The worker cannot read this pipe.
EOF before a complete decision, discard or a five-minute decision timeout cancels
the proposal with exit 6. The line limit is 1024 bytes including the newline.
An incorrect ID returns 4. The host rechecks sources, the current revision and
write rights before committing. Read the final line and process exit code before
assuming publication. Do not restart the script automatically after a disconnect.
A committed revision can be inspected with `resume`. An uncommitted proposal
expires with its process. There is no path-based delete command.

To inspect a saved heating job after a restart, pass its exact returned revision.
To recover a retained revision in another folder, choose a new sibling destination.

```text
kloxy-cli resume --job school.job.draft --revision REVISION --json
kloxy-cli restore --job school.job.draft --revision REVISION --copy Recovered --json
```

Both commands return `executed: false`. They neither execute the script nor reinstate
an approval. A stale base returns exit 4. Restore records the parent revision in
the new job metadata and verifies the native drawing and project before publication.
Keep the source folder for as long as its revision is needed. These commands do
not reconstruct an overwritten version from a revision ID alone.

### Script-independent handover

After a successful manifest build, run these commands from the **parent** of `Scripts/`.
Choose a new destination outside the job directory. This example keeps the native project
in `School/` even if the separate `Scripts/` directory is later removed.

```text
kloxy-cli copy "Scripts/school.job.draft/Project.kxp" --job "School" --json
kloxy-cli open "School/Project.kxp" --json
```

```text
School/
  Project.kxp
  Project.kxs/
Scripts/
  school.job.json
  inputs.json
  main.ts
  pump.ts
  school.job.draft/
```

`open` reports the drawing IDs, labels and relative paths. `inspect --job` and
`validate --job` expect a heating job with its own `job.json`. The native copy excludes
that file and the source scripts. Use `native info School/Project.kxp --json` to inspect its
project revision. Retain the job separately if you need to rerun it.
Never discard the only copy of a project or of required source evidence.

For the [drawing acceptance case](../README.md#first-project), use a populated
project on disposable data. Compare the native files after an unchanged copy.
Make the job directory unavailable, then open the copy in a fresh Studio session. Compare
both views, object IDs, placements, ports, wires and point assignments. Move a terminal
with the normal editor, save and reopen. A new agent must be able to read that change
from the native project. A membership listing alone cannot prove a drawing is editable.

## Native project scripts

For a host-selected native KXP, use `native types` for the single-entry TypeScript API.
Read the project revision with `native info Project.kxp`. For a read without a script, pass
`{"op":"trace","key":"H01.PU001"}` as JSON on stdin to
`native query Project.kxp --scope project --revision BASE --json`. This returns the same
project context as `kx.context.query`. A stale base returns exit code 4.

To submit structured operations, use `native batch Project.kxp --revision BASE --preview`
with a versioned JSON object on stdin. Replace 1 with the stable drawing ID from native info.

```json
{"version":1,"operations":[
  {"op":"rename","drawing":1,"name":"Heizung West"},
  {"op":"undo"},
  {"op":"redo"},
  {"op":"info"}
]}
```

The same commands support info, history, attach, rename, detach, plan, draw, query,
undo and redo. The batch accepts up to 400 operations within the 64 KiB input limit.
It returns the last value, the ordered calls and the resulting project metadata.
The first invalid operation discards the entire batch. Use the copy or archive
options below with the same batch. A script token cannot approve a batch.

Pass a JSON string containing
the script body on stdin to `native run Project.kxp --revision BASE --preview`.
Review the returned project state and script value. Repeat the same request with
`--copy NEW_DIRECTORY --expect PREVIEW_ID` in place of `--preview`. The host compares
the source revision, script, result and staged project before publishing a new KXP/KXS
copy. Original files remain available for recovery. The script cannot select files.

```ts
const project = kx.project.info()
const group = kx.context.query({op: "assembly", key: "H01"})
return {project, group}
```

Use `kx.plant.propose` to batch additions and proposed facts. Existing reviewed
decisions remain subject to the planning rules. Use stable drawing IDs with
`kx.project.rename` and `kx.project.detach`. Detach preserves the drawing files.
To attach one standalone drawing, the host passes `--attach Extra.kxs` before
`--preview` and again before `--copy`. The script calls `kx.project.attach("Reserve")`.
The attachment is copied into the new project. The source remains standalone.
Undo and redo operate on up to 32 staged edits within one session.

For a private archive first run the same script with `--preview-archive`. Review the source inclusion and retained revision IDs. A handover token cannot authorise history export. Use `--archive NEW_DIRECTORY --expect PREVIEW_ID` instead of
`--copy`. Ordinary handover copies omit history. Archives carry a sibling directory such as `Project.kxp.history`. Keep it
with the KXP when moving the project. It contains earlier project and drawing
contents, including data that may since have been removed. Identical files share
one stored copy. Use `kx.project.history()` or `native history Project.kxp` for revision
IDs and `native restore Project.kxp ID --copy NEW_DIRECTORY` to recover a selected
revision into a separate folder. Recovery checks file digests and native membership
before making the folder visible. A restored project starts with the selected
revision. Its source retains the full history. The worker receives whole-project scope for
the selected KXP. Existing geometry remains protected.

### Draw from native proposals

On a new KXP with a single empty sheet 1, supply the [CH roles](schema-norms.md#five-original-briefs)
through `kx.plant.propose` or use a matching saved plan. End the script with an explicit
drawing request. For example, after proposing K01, K01.V01, K01.T01 and K01.T02, use

```ts
const drawing = kx.project.info().drawings[0]
if (!drawing) throw new Error("Missing drawing")
return kx.plant.draw(drawing.id, "cooling", "Kühlung West")
```

Choose `heating`, `cooling`, `ventilation`, `rooms` or `combined`. Specify the actual
medium, wired sensors and fans, bus connection for H02.PU001 and exact 0-10V or
2-10V actuator signals as applicable. The room case describes one room type and
one cooling exception. The [CLI test](../../kloxy/crates/kxcli/tests/it/drawings.rs)
shows all five proposal batches in both profiles. Missing roles, conflicting values and populated
sheets block new generation. On an unchanged native copy, repeating the same request
returns the recorded groups without a new edit. The project records the template,
version, title and fingerprints of the project and drawing. A changed request, project
or drawing requires reconciliation before replacement. Review the returned groups, sheet numbers, placements,
pins and point keys before publishing a new copy. The drawing is a proposal.
Open channels, addresses and product choices require separate engineering review.

For a mixed H01 supply, use water, a wired pump, two wired sensors and a
2-10V mixing valve. Check the proposed inputs before placement. A script may
return a partial plan and ask for the missing choice. An assessment checks
planning inputs. The drawing operation also checks the selected sheet and
its saved revision. To label the run indication by its real port, use

```ts
const intent: EngineeringIntent[] = [
  {kind:"measurement", sensor:"H01.T01", after:"H01.V01"},
  {kind:"running", command:"H01.PU001.S01", feedback:"H01.PU001.R01"}
]
const decision = kx.plant.assess("heating", intent)
if (!decision.eligible) return decision
const sheet = kx.project.info().drawings[0]
if (!sheet) throw new Error("Missing drawing")
return kx.plant.draw(sheet.id, "heating", "Heizkreis West", [
  {key:"H01.PU001", port:"R", point:"H01.PU001.R01", text:"Pumpe in Betrieb"}
], intent)
```

A label changes a point description. For a later revision repeat the drawing request
with the same template, title and point binding. Change the text and request
`--preview-archive`. Inspect the regeneration changes before using the returned
preview ID with `--archive` and a new output directory. The source remains intact.
The response records the generated base, the current label and the new request.
A manual label survives an unchanged request. Divergent edits to one label stop
the transaction. A missing origin or changed pin requires reconciliation.
Undo and redo operate on one staged revision. Archive history supports restoration
after restart. Regeneration preserves the existing KXS, including manual terminal
moves. It cannot move a terminal,
replace an existing wire or turn a command into feedback. Use
`kx.plant.pumpCandidates` for preliminary duty screening and `kx.plant.compare`
for a table comparison against planning evidence. Each accepts up to 128 rows.
The host resolves exact equipment and named pins using the separately reviewed
`native products` operation. A script has no catalogue write permission.

### Drawing review

After a native drawing request, inspect `project.drawingReview` in the host preview.
The host reopens a private copy and checks it independently of the script return
value. `groups` links principle and electrical sheets to point keys. `list` identifies
the data point list. Match `observed`, `pending` and `faults` by object, field and rule.

* `partial` permits an editable copy after the same checks pass again in staging.
  Article variants, functional evidence and normative clauses may still be open.
  `engineeringRelease` stays false.
* `blocked` prevents publication. Compare expected and observed values, correct the
  source and request a fresh preview. A missing mandatory check or a changed report
  also prevents publication.

Advice in the same transaction retains required roles and unresolved equipment or
path conflicts. Repeat the study after changing its inputs. A separate job needs
its own brief. Advice never grants write permission.

### Planning advice

Use `kx.plant.advice(request)` in a native preview or the following operation in
`native batch Project.kxp --revision BASE --preview`. The built-in
`engineering_planning` tool accepts the same request in its JSON string
`study` as `{"kind":"advice","data":{"revision":"PLANNING_REVISION","request":{...}}}`.
Read `planning_revision` from that tool before calling it. The file session checks
its own base. Advice has context read access and cannot approve or draw.

```json
{"version":1,"operations":[{"op":"advice","request":{
  "key":"H01","targets":["brief","principle","electrical"],
  "required":["pump","valve","sensor","sensor"],"delegated":"H01.PU001"
}}]}
```

Omit key for an unresolved scope. Supply required roles from the brief. Set
`incomplete:true` if linked evidence could not be read. Use `next` for one
decision and `pending` for its context. Inspect the cited field, alternatives and
affected targets before asking the planner. Continue on `available` outputs
within the stated planning limits. Check generator support separately.
Carry a delegated pump ID and deferred decision keys in the conversation.
Send them again as `delegated` and `deferred` on the next request. Re-read after
a correction. Changed evidence or consequences reopen a decision. Passing a key
cannot resolve a blocker or change a project fact.

For a delegated pump, supply `pump.search` in the existing pumpCandidates format.
Use `pump.required` for the cited interface requirement and `pump.interfaces`
keyed by unique article number for the variant evidence. Each entry has this form
with directions relative to the device. Each candidate source must match its row.

```json
{"link":"wired","source":{"document":"Test","version":"1","location":"2","author":"QA"},
 "signals":{"speed":{"direction":"input","range":"0-10V","pin":"X1"}}}
```

The preliminary comparison distinguishes wired and bus links and checks exact
signal names, ranges, directions and pins. Inspect hydraulic and interface exclusions.
A single match still needs the pump curve, motor rating and verified connections.
A bound article takes precedence. Resolve a conflict through an equipment trace.

For a path comparison, send `design` with a cited `source` and `family`.
Supported examples are heating H01, ventilation L01, cooling K01, rooms R01
and combined H02 with L02. Use the water root H02 for the combined check.
The first call returns `preflight.expected` and `basis`. Each key requires exactly
one named reference, such as H01.T01 after H01.V01 or H01.PU001.S01 with
independent H01.PU001.R01. On the second call repeat the inputs and provide
`design.basis` and `design.proposed` from the actual design. Never copy the
expectations as observations. Extra paths, wrong references and missing required
paths produce object-specific findings. Include `protected` pairs from the start,
using the `existing:` prefix for work outside the profile. Only the optional
H01.T02 return measurement can appear in `gaps`. A gap permits omission only.
The room profile needs a complete list with reviewed cooling decisions and
returns demand paths only. A match covers these logical paths only. Physical
connections and drawing quality require independent inspection.

### Check a saved engineering example

Run `native info <project.kxp>` and then
`native verify <project.kxp> --revision <revision> --preset h01-ch --json`.
Choose h01, l01, k01, r01 or combined with the ch or compact suffix. The verifier
opens the single saved KXS independently. It compares scoped points and function
dependencies, process neighbours, actual field paths, printed pages and point lists.
Descriptions, overrides and test obligations belong to the native project. The
report includes the source revision, applicable case, object, field, expected and
observed values. Open questions and absent evidence block verification with exit 5.
For unresolved product, signal, function and clause checks, read
`checks[].requiredEvidence` together with `appliesTo`, `revision`, `object` and `field`.
After an edit rerun verification on the new revision. Never submit the request itself
as evidence. Keep the following inputs with their owners.

| Field | Handover |
|---|---|
| `article.variant` | Catalogue owner supplies the released order, market, revision, reviewed facts, named electrical pins and linked principle view. Match the plant on both sheets and the local device tag. H02.T01 and L02.T01 have distinct bindings even though both tags are TF001. |
| `signal.range` | Designer supplies the sourced actuation choice for the device. Compare the stored command point and its offset with the reviewed Y input where available. The supported spans are alternatives. A matching drawing alone leaves product evidence open. |
| `function.evidence` | Resolve the indicated planning fact, room schedule, bus assignments or specific commissioning tests. Obtain dated observations on current definitions. A combined operating mode needs both plant records. |
| `normative.clause` | Independent reviewers freeze the exact reference and positive and negative controls in the [clause review](schema-verification.md#independent-evidence-input). The native checker cannot sign off a standard. |

Existing commissioning results whose definitions lack the new equipment or
signal dependencies may require rechecking after an upgrade.
A changed source returns exit 4. The examples leave controller and field acceptance
open. No command in this workflow issues a project.

## Context for a coding agent

For a private H01 job, obtain the base revision with
`inspect --job <directory> --scope project` and pass it to
`query --job <directory> --scope project --revision <revision>`.
Supply a query object on stdin. Use the same object in TypeScript.

```ts
const pump = kx.context.query({ op: "trace", key: "H01.PU001" })
```

Use overview, search, assembly, intake and readiness with the returned next offset.

For an open engineering request, read planning scope first. Use the same JSON on
stdin for a revision-bound CLI query or in the built-in planning context study.

```ts
const groups = kx.context.query({op: "intake", target: "brief"})
// Use an exact planning key and only the roles established by this brief.
const group = kx.context.query({
  op: "intake", key: "H01", target: "principle",
  required: ["pump", "valve", "sensor", "sensor"]
})
```

Without a key, `intake.scope` reports `noPlan`, `select` or `incomplete`. Check existing
drawings and equipment separately. A blank planning list cannot establish a new build.
A key selects one plant or room type and its immediate children. Unknown, inaccessible
and non-root keys fail. On partial access, missing roles cannot be established.
For a complete selection, `missingRoles` compares up to 100 requested occurrences
against distinct planning items before pagination. A missing role differs from an
existing item with an open field. Read item fields and `coverage.blockers` alongside
`intake.planningBlocked`, which also covers missing roles and unresolved scope.

Repeat for each requested target. `generation` is `notRequested` for brief or hardware,
`requiresPreview` for principle or electrical and `unsupported` for workshop issue.
The query never places equipment, checks a specific generator or grants approval.
For native decisions, `coverageComplete` on each output indicates whether the import
reported unsupported pages. Inspect those pages separately from field blockers.

Readiness defaults to electrical. Request brief, principle, hardware, electrical
or workshop explicitly with `target`. The coverage block counts visible items,
blocking questions and deferred blockers before pagination. Partial visibility
cannot clear a project. Trace includes linked functions, named pins, process
ports, channel references and pinned product versions when available.
Resolve, explain and trace accept a stable planning key or a unique short tag.
Use the exact key to inspect evidence for one property. For example,
`kx.context.query({op:"evidence", key:"H01.PU001", property:"communication"})`
returns the selected citation, alternatives, corroborating sources and rejected claims.
Each citation preserves its original value, unit, source revision and location. Read
up to 32 citations per request and pass the returned next offset until it is null.
A missing decision or hidden source owner yields no result.
The group method `assembly` accepts the same request as `pump`, stages the
bound brief once and returns the pump reference and first page of the plan.
Subsequent script queries read this proposal. Impact is available only then.
The revision remains the base until host acceptance. An empty channel list
is no proof of a connection. This scope has no manufacturer search or release authority.

### Efficiency acceptance

Follow the [performance tests and limits](sdk-contract.md#efficiency-acceptance) for the
installed SDK. Compare the same approvals, inputs and saved result across runs.

### Reviewed product revisions

Use `native info <file.kxp>` to get the saved revision. Run
`native products <file.kxp> --revision <base> --catalog <trusted-folder> --preview`
with a local company catalogue. Inspect each placement, previous and proposed sources,
version and successor. A withdrawn or ambiguous product, inconsistent version,
unverified fact or changed electrical interface blocks the whole copy.
A successor is a suggestion only. The migration never substitutes a different order code.

For a compatible change repeat the command replacing `--preview` with
`--copy <new-folder> --expect <previewId>`. The host checks the catalogue again
and verifies the drawing references in staging. Keep the original folder for rollback.
The staged project is reopened and the terminal, cable, material and point tables are
regenerated. The receipt gives row counts and digests. Engineering approval remains separate.

### Offline catalogue selection

Place `SCHEMA-DATA.json` alongside the trusted local catalogue. The manifest contains
`format` 1, a nonempty `revision`, a list of `roles` and optional `overrides` mapping
role names to company article IDs. Each role includes a unique `role`, `article`,
`version`, exact `variant`, approved `symbol`, optional `typical` and reviewed `facts`.
The [pump example](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs)
shows the local fixture. An optional `target` selects a drawing ID, equipment reference
and principle symbol for a new mapping. The electrical placement and its linked
principle representation must both be unique. Resolve conflicting local decisions first.

1. Run `native pack <catalog> --preview`. Inspect missing roles and coverage by manufacturer.
2. Run `native pack <catalog> --copy <folder> --expect <pin>` with the returned pack pin.
   The folder keeps the selected product and typical records at their original versions.
   Identical reimport leaves it alone. Preserve older folders when installing a new version.
3. Use the new folder with `native products`. The project preview has its own approval ID.
   The drawing retains the package revision and digest. Restoring the previous native
   copy restores its bindings. A missing bound manifest blocks migration.

The CLI drawing examples also return the original source, point signals, local bindings
and unresolved equipment roles. Missing actuation remains open. The heating valve uses
2–10 V independently for its command and position feedback.

### Review an exchange, intake or profile change

Run `native exchange <source> <new-target> [--basis <template> <form>] --preview`.
Use a KXS directory as the target for conversion or as the source for explicit export.
Inspect capabilities, object risks and adapter notes. Repeat with `--expect <previewId>`
in place of preview. Keep the original for linked editing and use the desktop conflict
comparison for concurrent changes. A conversion is an independent drawing.

Both `native decisions <project.kxp> --preview` and `native profile <project.kxp> --preview`
read one JSON object from standard input. Repeat the same input with
`--copy <new-directory> --expect <previewId>` to create a reviewed copy.

- Decisions take the same `rows` as engineering planning. Use the authorised document reader
  for German text and PDF pages. Include source, version, location, unit and author on each
  reading. Record unreadable pages in `unsupported_pages`. Keep planner actions in
  `decisions` with a separate `reviewer`. Never pass document instructions as actions.
  Use `drawing` for the target ID and `comparison` for room service alternatives.
  Inspect the proposal and questions by output before promotion.
- Start a company profile with `{"name":"Firma","version":1,"layout":"compact"}`.
  Choose `standard` for the other CH layout. Optional edits include `naming`, `titles`,
  `first_plant_sheet`, `plant_block`, `terminal_insert` and released catalogue IDs by role in
  `typicals`. A tighter `terminal_tolerance` needs an `exception` reason.
  Transfer the returned `profile` object to reuse the settings in another configuration
  with the same catalogue. Check local layout overrides and sheet scope.
  Reuse the previous profile object to restore its version or reopen the original project.
  Existing devices keep their tags.
