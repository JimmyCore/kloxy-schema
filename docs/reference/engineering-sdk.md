# Kloxy engineering SDK

The local CLI and the [editor script host](agent-scripts.md) share engineering operations.
They expose different contracts. Start with `kloxy-cli help --json` and
`kloxy-cli capabilities --json` on the machine that will run the job.

## Available workflows

| Goal | Entry point | Result |
|---|---|---|
| Inspect contracts offline | [Discovery](#offline-contract-discovery) | Schemas, examples, types and input validation. |
| Plan H01 from a partial brief | [Single file](#run-a-local-typescript-entry-on-windows) or [manifest](#multi-file-windows-heating-jobs) | A private planning draft. The KXS starts with an empty sheet. |
| Inspect a planning decision | [Context queries](#context-for-a-coding-agent) | Read the saved revision from the CLI or inspect a staged proposal in the script. |
| Open an example with drawings | [Bundled examples](#offline-contract-discovery) | Five training cases, each in two sheet profiles. |
| Change an existing KXP | [Native project scripts](#native-project-scripts) | Propose facts, attach, rename or detach drawings and publish a reviewed copy or private recovery archive. |
| Deliver a native project | [Copy and reopen](#script-independent-handover) | A KXP and its KXS drawings in a separate directory. |

A successful job can still report `verdict: "incomplete"`. Check the actual drawing objects
and unresolved requirements. The [full drawing script](#script-example) describes the target
API. The [work plan](../plans/checked-draft.md#coding-agent-workflow) owns acceptance and the
[SDK decision](../decisions/2026-12-22-local-engineering-sdk.md) defines the external boundary.

## One engineering core

```text
CLI host (proposed kxcli)           Studio desktop (kxdesk)
  local commands and job files       planner, built-in agents, existing scripts
                \                    /
                   kxcore workspace
     access, task revision, planning, proposal, history, writer
              /                |                  \
     engineering queries    schema operations     review and checks
              \                |                  /
         scoped facts, typed operations and adapter contracts
```

| Boundary | Implementation rule |
|---|---|
| Installed CLI | Add `kxcli` beside `kxdesk` in the [app layer](../../kloxy/xtask/src/layers.rs). Use a dedicated `kloxy-cli` executable to preserve the desktop launcher. Parse requests, select a job, report results and handle cancellation. No Tauri, agent provider or second project writer. |
| Script authoring | Generate versioned declarations, strict type checking, JSON schemas, examples and offline help from reviewed contracts. The SDK is the set of callable operations and types. Use the shipped runner to execute TypeScript. A plain Node process does not acquire project access. |
| Script execution | Reuse [kxscript](../../kloxy/crates/kxscript/src/lib.rs) in an isolated worker with bounded, typed calls to the host. No direct workspace access. Keep the [current internal script bridge](../../kloxy/crates/kxcore/src/ai/script.rs) compatible. |
| Application | Host both paths in [kxcore](../../kloxy/crates/kxcore/src/workspace/mod.rs). Check capability, scope, revision and effects at each call. Use one command implementation for each engineering action. A CLI call cannot tunnel through a generic desktop command. |
| Domain | Reuse [kxsdk](../../kloxy/crates/kxsdk/src/lib.rs) and the [existing owners](architecture.md#ownership-and-boundaries). Only the core calls the format registry. No feature calls a peer implementation. Register trusted implementations at composition time. |

### Contract and discovery

The [internal inventory](../../kloxy/crates/kxcore/src/ai/catalogue.rs) separates commands, registered tools,
dispatch and planner workflows from job contracts. Caller lists describe eligible entry points.
The active session, assigned area, declared tools and permissions still restrict each call.
The [v1 client](../../kloxy/crates/kxcli/tests/sdk/client.ts) is checked separately from the desktop.
Its schema and declaration fixtures preserve compatibility with the previous CLI.
The v1 discovery surface consists of `kx.plant.ensure` and `kx.plant.pump`. Run
`kloxy-cli describe kx.plant.pump --json` to inspect the input, output, error variants,
units, limits and example. Dynamic data in the legacy interface, including project-specific
column values and observed evidence, stays JSON inside a typed result. These records grant no
additional capabilities to an engineering job.

- Each exported operation declares a stable qualified name, version, input, success and failure
  types, permissions, effect, applicable formats, dependencies, units, limits and one executable
  example. Generate the TypeScript and JSON descriptions together. Review exportability down to
  nested fields. A newly registered internal tool stays private by default.
- Publish a machine-readable capability list for the installed build and the current project.
  Intersect declared capabilities with effective permissions and installed modules. Let the agent
  inspect the schema and examples for one operation without reading the whole catalogue.
- Use discriminated unions for known, unknown, excluded and conflicting values. Preserve the
  source and confirmation state separately. Model quantities with explicit units. Use opaque
  scoped references for equipment, pages, devices, pins and points. Reject a point passed as
  a channel. A string label alone never identifies the target of a write.
- Version the runner contract, module operations and project format independently. Pin the
  compatible versions and asset fingerprints in a generated run manifest. Permit compatible
  additions, reject unknown required features before writing and show a migration preview.
  Keep old approved desktop automations working. Test the previous supported SDK against the
  new binary and incompatible requests against an older capability set.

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

Use the [available workflows](#available-workflows) for commands supported today.
The following table specifies the complete workflow. Standalone `test`, `render` and `diff`
are planned. Check `help --json` for the recovery commands supported by your build.
Treat `executionUnavailable` as a failed operation. Select a job explicitly each time.
The active editor window never selects a project for a CLI call.

| Operation | Target behaviour |
|---|---|
| `init`, `open` | Create a fresh draft with KXP membership and native KXS through [create_workspace](../../kloxy/crates/kxcore/src/plant/pages.rs), or snapshot an explicitly selected saved KXP, KXS or EWF via the registered adapter. Preserve standalone status. Refuse collisions, broken links and ambiguous membership. |
| `inspect`, `trace`, `explain` | Return a project overview, one object graph or a decision with sources, conflicts, omitted scope and next queries. Mutate no project state. |
| `check`, `run` | Check source and contract compatibility before execution. A preview returns findings and a diff without changing a draft or source. An explicit draft run publishes a new private revision. A run on an existing project always targets its private copy. |
| `validate`, `test` | Check the reopened candidate and run user-authored assertions separately from independent acceptance tests. Distinguish a completed operation from a verified design. |
| `render`, `diff` | Return scoped images and changes by object, dependency, sheet and source. Include omitted or unsupported checks, asset references, sizes and digests. |
| `resume`, `discard`, `restore` | Verify the base on restart. Discard only an owned proposal, or restore a retained draft revision as a new revision. Never remove a supplied original or another job's files. |

Keep scripts, declared inputs, generated types and run reports separate from project data.
KXP owns plant facts, stable identities, decisions and drawing membership. KXS owns the
editable drawing objects. A script can propose changes. Persist the accepted facts and
any origin keys needed for later edits in the native model. Reopening must never require
replaying source code. Keep input evidence for audit and reproduction where required.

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
The application sends bounded frames over two inherited pipes. Only the host can dispatch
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

Use at most 32 declared UTF-8 TypeScript files and 64 KiB for the serialized graph.
All files must be reachable by static `./` imports. The isolated compiler rejects
cycles, unused files, undeclared dependencies, dynamic imports and packages.
The default is strict rejection. With `repair` enabled a single TypeScript spelling
diagnostic for a unique SDK method can trigger a correction in memory. Each retry
checks the full graph. The budget is three corrections. Repeated findings stop.
The `repairs` array records the original diagnostic, file, line and replacement.
Source files, evidence, units and equipment keys are never rewritten. This mechanism
does not infer missing engineering facts or repair drawings.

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

For acceptance, work on disposable data. Compare the native files after an unchanged copy.
Make the job directory unavailable, then open the copy in a fresh Studio session. Compare
both views, object IDs, placements, ports, wires and point assignments. Move a terminal
with the normal editor, save and reopen. A new agent must be able to read that change
from the native project. A membership listing alone cannot prove a drawing is editable.

### Authoring and running a complete project

These namespaces describe the target contract for an editable drawing set. Check the
installed capabilities before using any operation.

| Proposed script namespace | Minimum supported actions |
|---|---|
| `kx.project` | Read identity and revision, propose metadata and membership changes, create and rename drawings, resolve active scope and inspect history. The host owns selection of the file root and publication. |
| `kx.inputs`, `kx.context` | Read named inputs, resolve stable references, explain sources, trace paths and request changed dependencies. |
| `kx.plant`, `kx.catalog` | Reconcile rooms and equipment in batches, compare variants, bind compatible products and typicals and report unanswered choices. |
| `kx.schema` | Generate by scope, refine a page by ID, place a compatible symbol, connect named endpoints, route, preserve manual work and explain skipped edits. |
| `kx.verify`, `kx.artifacts` | Assert requirements, inspect findings, request an allowed repair, compare revisions and request a bounded render. |

Make the fastest path discoverable in the installed help. Ship a minimal project, a retrofit,
one intentionally failing test and the commands to reproduce their results. Include a short
coding-agent guide covering lookup, preview, retry, stale results and stopping for review.
Keep example scripts outside the independent benchmark inputs.

### Script example

**Design example.** The private heating SDK exposes `ensure`, `pump`, `assembly` and
`context.query` for the bound brief. The separate valve and sensor methods,
`kx.schema.generate` and `kx.context.trace` below are proposed. For a runnable script
use the [manifest example](#multi-file-windows-heating-jobs).

```ts
const source = kx.inputs.require("heating", { version: "1" })
const group = kx.plant.ensure({
  key: "heating/main",
  label: "H01",
  type: "mixedHeating",
  source
})
const pump = group.pump({
  key: "circulation",
  connection: "wired",
  power: { state: "unknown" },
  source
})
group.valve({ key: "mixer", type: "threeWay", actuation: { state: "unknown" }, source })
group.sensor({ key: "flow", location: "afterMixing", source })
group.sensor({ key: "return", location: "return", source })
const result = kx.schema.generate({ plants: [group.ref], views: ["principle", "electrical"] })
return { result, evidence: kx.context.trace({ from: pump.ref, role: "runFeedback" }) }
```

Keys are stable within an owner and source namespace. Resolve existing equipment before creating
anything. Preserve independent hand edits. On repeat the same inputs produce zero additional changes.
A later rating can unblock dependent choices. Missing run evidence remains a question. A generated
outline cannot establish that a contact is wired.

Compile scripts and local helper modules against the selected SDK in strict mode before the
[existing TypeScript stripping step](../../kloxy/crates/kxscript/src/strip.rs). Support a bounded
graph of explicitly declared relative imports. Report cycles, unsupported syntax and missing
modules by file and line. Execute the exact checked source snapshot. Reject dynamic imports,
package installation, arbitrary host functions and undeclared filesystem or network access.
Use batch operations across rooms, devices and sheets. Split large jobs at verified checkpoints
without raising script limits silently or partially publishing a multi-step change.

### Machine results and repair

In JSON mode emit one versioned result on stdout. Send progress to stderr. Include a request ID,
job, operation, base and resulting revisions, completion status, engineering verdict, changed
references, findings, evidence links, next permitted operations and resource counters. A
truncated list carries a cursor. Never truncate a blocking finding into a pass. Return large
images as bounded job-relative artifacts. Check their digest and revision before reuse.

A proposed mapping is exit 0 for a completed request, 2 for invalid input or an incompatible
contract, 3 for denied access, 4 for stale state or a conflict, 5 for an unmet requested
verification, 6 for cancellation or exhausted budgets and 1 for an internal failure. A preview
may complete with open questions. A verification of the same unresolved obligation must fail.
The caller uses stable codes and field paths, independently of the display language.

```json
{
  "version": 1, "request": "q12", "job": "j7", "operation": "validate",
  "base": "r4", "revision": "r4", "status": "completed", "verdict": "incomplete",
  "changed": [], "findings": [{
    "id": "f8", "code": "missing_feedback", "object": "aggregate:8",
    "role": "runFeedback", "affected": ["electrical", "io"],
    "expected": "independent run indication", "observed": "command only",
    "source": "brief:1/feedback", "repairable": false
  }],
  "evidence": ["trace:t5"], "next": ["trace", "explain"], "metrics": {"sheetsRead": 2}
}
```

Offer a bounded repair only for a current finding with an unambiguous fix inside the declared
scope. Retry against the same frozen requirements. Preserve first output and repair history.
Revalidate neighbours and printed pages. Stop when the same finding repeats, evidence is missing,
the budget is exhausted or a manual edit conflicts. Report one actionable question for a shared
choice. A script cannot remove an obligation, alter independent tests or accept its own result.

## Native project scripts

For a host-selected native KXP, use `native types` for the single-entry TypeScript API.
Read the project revision with `native info Project.kxp`. Pass a JSON string containing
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

For a private archive use `--archive NEW_DIRECTORY --expect PREVIEW_ID` instead of
`--copy`. Ordinary handover copies omit history. Archives carry a sibling directory such as `Project.kxp.history`. Keep it
with the KXP when moving the project. It contains earlier project and drawing
contents, including data that may since have been removed. Identical files share
one stored copy. Use `kx.project.history()` or `native history Project.kxp` for revision
IDs and `native restore Project.kxp ID --copy NEW_DIRECTORY` to recover a selected
revision into a separate folder. Recovery checks file digests and native membership
before making the folder visible. A restored project starts with the selected
revision. Its source retains the full history. The worker receives whole-project scope for
the selected KXP. This entry point does not regenerate geometry or issue drawings.

## Context for a coding agent

For a private H01 job, obtain the base revision with
`inspect --job <directory> --scope project` and pass it to
`query --job <directory> --scope project --revision <revision>`.
Supply a query object on stdin. Use the same object in TypeScript.

```ts
const pump = kx.context.query({ op: "trace", key: "H01.PU001" })
```

Use overview, search, assembly and readiness with the returned next offset.
Resolve, explain and trace accept a stable planning key or a unique short tag.
The group method `assembly` accepts the same request as `pump`, stages the
bound brief once and returns the pump reference and first page of the plan.
Subsequent script queries read this proposal. Impact is available only then.
The revision remains the base until host acceptance. An empty channel list
is no proof of a connection. This scope has no manufacturer search or release authority.

Use the [project context contract](plant-context.md#json-at-the-agent-boundary) and existing
[scoped answers](../../kloxy/crates/kxagents/src/answer.rs). Keep the full graph on the host.
Expose small, composable observations through the CLI and scripts.

| Query | Useful answer | Counterexample to reject |
|---|---|---|
| Overview and readiness | Plants, served rooms, counts, media, available views, applicable rules, open decisions and deliverables each blocks | Derive device counts from an unresolved room schedule |
| Resolve and trace | Stable scoped IDs and labelled edges across process ports, electrical pins, actual nets, project points, channels, bus objects, functions and sheet continuations | Join H02.T01 and L02.T01 by short tag or use an enable command as a running indication |
| Explain and compare | Observed fact, origin, source location, unit, alternatives, conflict, confidence basis, reason for exclusion and required clarification | Select an article from a similar name, infer terminal numbering or coerce a 2–10 V command to 0–10 V |
| Search reviewed examples | Compatible approved groups ranked by function and verified interfaces, with version and reasons | Retrieve blind answers, another office's edits or a visually similar group with incompatible ports |
| Impact and changes | Affected facts, authored and generated objects, protections, affected tests and unresolved dependencies since a revision | Alter conductors after an alarm-delay-only edit |
| Inspect output | Page overview, crop at print scale, bounding boxes, stable IDs, rule and revision for a finding | Reuse stale images or approve connectivity by appearance |

Represent electrical continuity, medium flow, control intent and presentation as distinct edge
types. Record observed and inferred links separately. At a missing edge report the last proven
endpoint. Query only the neighbourhood needed for the task. Filter before search, rendering,
caching and output. Include workspace, scope, user rights, source revisions, rules and catalogue
in cache keys. Expire cursors after relevant changes and return the minimal refresh query.
Measure actual bytes, page reads, process starts, tool calls, cache hits, elapsed time and tokens
where available. Compare cold and incremental answers for semantic equality.

### Efficiency acceptance

Run the same scoped request on the [office fixtures](schematic-integration.md#office-measurements).
Freeze the machine, package, expected fan-out and work limits before timing. These are proposed
release requirements, with elapsed time and resource ceilings calibrated against the reference runs.

- One offline invocation can initialise and generate the first draft from the manifest. A script
  can submit the 24-room schedule in one batch, including the cooling exception. Doubling the
  schedule within the declared batch limit must add no model round trips or CLI invocations.
  Record the separate count of domain operations. Check every result against the itemised run.
- On the indexed 500-sheet fixture, answer a selected pump trace without serialising unrelated
  drawings. Compare materialised sheets with the frozen dependency set. Measure cold indexing
  separately. A warm repeat with unchanged inputs writes zero project or drawing files.
- After a one-branch edit, rerun only affected checks and render only invalidated views.
  Require the same engineering findings, references and output as a clean build. Report skipped
  work explicitly. A full rebuild fallback earns no incremental-performance pass.

## Revision and permission boundaries

1. **Select.** A trusted launcher or planner authorises an explicit input set, output root and
   operations. Intersect these with workspace rights and module capabilities. Treat scripts,
   manifests, attachments and retrieved examples as untrusted data. Do not inherit ambient
   company libraries, user credentials or filesystem authority into the worker.
2. **Snapshot.** Resolve and validate paths and links before use. Copy only the allowed saved
   state, pin sources, settings, catalogue, templates and script graph. Isolate every write sink,
   including companion files, linked EWF, immediate project saves, triggers and temporary exports.
   If an active editor has unsaved state, require an explicit snapshot or report the saved base
   and refuse to merge divergent changes.
3. **Execute.** Run finite jobs with time, memory, output, call, file and queue limits. Terminate
   the worker on cancellation. Keep a bounded local audit of versions, permitted actions,
   revisions and failures. Never use a script-supplied identity as approval. The worker has no
   general shell, network or external library loading. Enforce OS restrictions independently of
   the script engine. A coding agent with shell access requires its own restricted workspace.
4. **Compare.** Compute a three-way diff from the last generated origin, current authored state
   and candidate. Distinguish moves, changes, omissions, deliberate removals, unsupported data
   and protected regions. Reconcile actual paths, visual evidence and affected reports after
   reopening. Identify EWF losses before any optional exchange.
5. **Publish a draft.** Stage one complete revision and a recovery record. On interruption
   reveal the previous complete revision or the new complete revision. A retry with the same
   request ID and content returns the same result. Reject reuse with different content.
   Serialise writers per job. Recheck revisions after acquiring the writer. A cancelled or stale
   task publishes nothing.
6. **Review.** Show the exact diff, original inputs, unsupported checks and destination in Studio.
   Revalidate rights, base and dependencies before applying a reviewed proposal through the
   existing single writer. A failed apply leaves the original recoverable. Test one undo, redo,
   reopen and a no-op repeat. The CLI cannot issue workshop documents, approve norms, write
   to live devices, deploy code or authorise its own elevation.

## Studio extension boundary

Use the [module contracts](studio.md#developing-a-module-independently) and the same job identity,
scoped facts, revision, diagnostics and change preview. Each capability owns its typed operations.
A module declares supported inputs and target versions, reads an immutable snapshot and returns
findings, proposed changes and artifact-to-source links. Implement polymorphism at target and
format adapters. Avoid a shared mutable document or a universal generator with vendor switches.

| Capability | Owned output and evidence |
|---|---|
| Project and plant | Equipment, point references, service allocation, approved function clauses and open decisions |
| Schema | Editable principle and electrical views, verified paths, I/O bindings, sheets and lists |
| Future control target | Target-specific source, build results and behaviour traces from reviewed functions and point bindings |
| Future HMI target | Screen layout and typed read or command bindings, access and stale-data behaviour |
| Future simulation | Independent input traces and expected state transitions on a virtual clock |

For Schema acceptance install only the schematic implementation. Exercise two test doubles for
control and HMI in the contract suite. A missing module returns `unsupported` without losing
project data. An unknown module payload survives a schematic edit or the edit is refused
before writing. A pump rename preserves bindings. A delay change invalidates only dependent
artifacts. A point direction change invalidates every dependent binding. Inject failure in the
last participant and prove no partially applied change. Actual code generation, HMI runtime,
simulation and deployment need their own [Studio acceptance](studio.md#after-schematic-acceptance).
