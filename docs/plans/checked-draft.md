---
id: SCHEMA
prefixes: DRAFT AI EFF DELIVERY GEN INT NORM PERF PLAN PLANT MCP STUDIO
title: Kloxy Schema work packages
status: active
---

# Kloxy Schema work packages

**Goal for this iteration.** Deliver an editable schematic from a partial brief or a retrofit,
through the planner workspace, built-in tools, [coding agent SDK](#coding-agent-workflow) and desktop interactions. Measure the same
saved project against the [Kloxy Schema CH test standard](../reference/schema-norms.md#company-test-standard)
and independent references. Use the [release table](#release-table) to check all 27 areas.
Follow the [next iteration](#next-iteration) across both columns of the
[implementation packages](#implementation-packages). The [acceptance packages](#acceptance-packages) cover the separate evidence
and final release. [STATUS](../STATUS.md) counts the remaining rows in this plan.

## Current capabilities

| Route | What works | What remains to prove |
|---|---|---|
| Planner in Studio | Create a standalone KXS or a KXP with linked schematics. Use native drawing tools, personal symbol folders and the EWF adapter. | Complete the manual retrofit, recovery and MacSchema acceptance cases. |
| [Training drawings](../reference/engineering-sdk.md#offline-contract-discovery) | Five public cases in Standard and Compact produce editable project copies. The CLI reopens them and checks selected signal paths. | Verify the catalogue, controls, workshop outputs and protected edits for both profiles. |
| [Authored heating job](../reference/engineering-sdk.md#multi-file-windows-heating-jobs) | The Windows CLI checks a TypeScript entry or declared modules, previews a private H01 plan, saves it and reads its revision back. | Generate both drawings from the authored job, then edit and verify the saved result in Studio. |
| [Existing KXP](../reference/engineering-sdk.md#native-project-scripts) | A native script reads the selected project, proposes facts, attaches, renames or detaches drawings and publishes a reviewed copy. Optional archives support revision recovery. | Prove recovery across process termination and regenerate affected geometry while preserving manual changes. |
| [Native handover](../reference/engineering-sdk.md#script-independent-handover) | `copy` transfers KXP and its KXS files to a new directory. `open` can read that copy without scripts or job metadata. | Exercise the entire handover from authored drawings through a manual change and a later agent revision. |

**The next milestone is an editable H01 drawing pair from a user-authored job.** The partial
[heating brief](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating.json) yields five
planning IDs (`H01`, `H01.PU001`, `H01.V01`, `H01.T01`, `H01.T02`). The new job's KXS
still has a starter sheet with no placed equipment. A bundled drawing exercises a different
path. Keep the two results separate even when the equipment names match.

## Handoff for parallel work

### Implementation packages

The number gives the stage. A covers [verification and delivery](#agent-1)
and B covers [engineering and desktop](#agent-2). The SCHEMA IDs below
refer to the existing [implementation rows](#stages). Each row has one owner and one
status. Use the full acceptance tests in those rows together with the package exit test.
Keep work already merged and finish the missing behaviour.

| Stage | Agent 1 | Agent 2 | Integrated result |
|---|---|---|---|
| 1 | [1A · Transactions and isolation](#1a-transactions-and-isolation) | [1B · Native project lifecycle](#1b-native-project-lifecycle) | Safely edit and recover a private native project. |
| 2 | [2A · CLI and scoped access](#2a-cli-and-scoped-access) | [2B · Product and symbol selection](#2b-product-and-symbol-selection) | Run a packaged job and resolve an exact product or ask for the missing fact. |
| 3 | [3A · Visual and workshop evidence](#3a-visual-and-workshop-evidence) | [3B · Catalogue and Swiss templates](#3b-catalogue-and-swiss-templates) | Reopen each reference pair and reconcile sheets, bindings and lists. |
| 4 | [4A · Engineering checks and repairs](#4a-engineering-checks-and-repairs) | [4B · Drawings from authored jobs](#4b-drawings-from-authored-jobs) | Generate and check editable principle and electrical drawings through the SDK. |
| 5 | [5A · Desktop and regression tests](#5a-desktop-and-regression-tests) | [5B · Manual editing and desktop access](#5b-manual-editing-and-desktop-access) | A planner and a desktop agent can work on the same native objects. |
| 6 | [6A · Installed workflow and release report](#6a-installed-workflow-and-release-report) | [6B · Review and regeneration](#6b-review-and-regeneration) | Complete a new project and a retrofit, with a reproducible report for every release criterion. |
| 7 | [7A · Verification and measurements](#7a-verification-and-measurements) | [7B · Reference data and review coordination](#7b-reference-data-and-review-coordination) | [Independent release](#release-decision) on one candidate after all 27 criteria pass. |

### Next iteration

One engineer takes both columns through review and merge. A and B identify responsibilities
and preserve the existing links, IDs and evidence assignments. There is no wait for a
second development session. References to Agent 1 and Agent 2 below identify columns A and B, including in the
evidence rows. The [stage rows](#stages) remain the only status register.
Keep independent answers outside production code and keep approval with the named reviewers.

**First integration test.** Extend the [manifest test](../../kloxy/crates/kxcli/tests/it/manifest.rs)
with two runs from the same brief. The existing partial job must still leave unknown power
open and must not create equipment on its own. In the second run, explicitly request drawings
with reviewed choices. Assert both native views and returned IDs, remove the disposable job
folder and reopen the handover. Trace `H01.PU001.R01` to E0 and reject a command echo.
Change a source value in the script and verify the affected objects change. Calling the
training preset would fail this test. Keep this case in the suite through the last merge.

**Execution order.** Start the test with the first change and complete it in step 4.
Keep the existing partial case green. Add each new assertion with the operation it checks.
The steps below connect the existing package exit tests. They add no separate status or
release credit. Complete prerequisites before closing a dependent row. When a reviewed
input is unavailable, use labelled fixtures for development, leave that check open and
continue with the next independent case.

| Step and packages | Implementation in the existing architecture | Integration test before closing the work |
|---|---|---|
| 1 · 1A + 1B · SCHEMA-23, SCHEMA-44, SCHEMA-37 | Retain the manifest review pipe, guarded publication and optional history. Join the [worker](../../kloxy/crates/kxcore/src/ai/worker/native.rs), project draft and permitted workspace edits under one revision, authority check, audit and reversible change. Use storage adapters at the boundary. | Exercise typed, tool, script and permitted desktop paths. Kill a separate process during staging and publication, then recover. Include a second failed call, revoked rights, refused isolation and exhausted limits. Compare originals, linked files and caches. Reopen the complete old or approved new revision, undo and redo. Hand over just KXP and its relative KXS files. |
| 2 · 2A + 2B · SCHEMA-24, SCHEMA-38, SCHEMA-30, SCHEMA-31 | Integrate the shared order-code search from `engineering-jobs` and verify it against `main`. Complete CLI recovery and offline packaging, paged scope checks and provider capability handling. Resolve permitted catalogue variants and graphics once for both clients. Bind named pins, view, revision and exact signal range. | Resume or discard after interruption on a non-ASCII path with spaces. Replay partial provider replies without a duplicate write. Compare scoped cold and incremental queries on 500 sheets. Cover conflicting codes in both orders, two motor graphics, wrong actuator, swapped Y/U, missing pins, stale evidence and 2–10 V after reopen. |
| 3 · 3B + 3A · SCHEMA-32, SCHEMA-21, SCHEMA-26, SCHEMA-18 | Import the reviewed versioned pack and pin the project to its sources. Diff template, supplier and company changes. Bind existing editor and print views and workshop rows to the same stored revision, object IDs and scale. | Start with H01, then reopen all five families under both profiles. Repeat import, withdraw a variant, conflict with a local override, roll back and reopen offline. Check every output in SCHEMA-18. Reject stale or clipped crops, private neighbours, a missing terminal and a forced issue. Accept a documented exception only within scope. |
| 4 · 4A + 4B · SCHEMA-25, SCHEMA-41, SCHEMA-40, SCHEMA-33, SCHEMA-39 | Implement the scoped context and independent finding contract first. Bind reviewed control cases to real paths. Extract reusable placement and wiring from the [starter](../../kloxy/crates/kxcore/src/plant/jobs/starter/examples.rs) so [jobs](../../kloxy/crates/kxcore/src/plant/jobs.rs) pass resolved assemblies instead of preset names. Expose typed batches and named edits through the shared registry. Finish the bounded repair loop against reopened results. | Pass the first integration test and the [family cases](../reference/schema-norms.md#control-and-drawing-cases) in both profiles. Compare built-in and SDK answers in the same scope. Verify rooms, points, products, channels, ports, sheets and stable keys. Inject one fault per case. Stop on ambiguous, stale, repeated or empty checks. Recheck neighbours and require an unchanged rerun. |
| 5 · 5B + 5A · SCHEMA-34, SCHEMA-35, SCHEMA-27, SCHEMA-20 | Expose scoped selection, revision, allowed actions, comparison and focus in the visible desktop. Extend the [Windows driver](../../kloxy/tools/desktop-access.ps1) from navigation to the installed workflow. Feed first display, corrections, save and reopen into the independent comparison. | Run keyboard and pointer journeys on standalone KXS, KXP and linked EWF. Press Escape during routing and immediately start another wire. Deliver a late result from the old route and verify it cannot change either wire. Choose a specific channel from the box menu, verify its point and list row after undo, redo and reopen. Exercise unsaved edits, interrupted save, zoom, DPI, wrong window and blocked approval. Fail skipped or stale comparisons. |
| 6 · 6B then 6A · SCHEMA-42, SCHEMA-43, SCHEMA-45, SCHEMA-28 | Produce a bounded revision-specific review bundle. Compare generated base, current manual edits and new proposal by origin and dependency. Publish one reviewed change. Run the installed CLI from an external process and ingest its evidence into the existing release report. | Move a terminal, change a specification, decline, accept, undo, redo and repeat after restart. Preserve manual edits, unrelated sheets and unknown data with both Studio substitutes. Reject stale or partial publication. Test clean start, retrofit, correction, upgrade and offline reinstall. Complete SCHEMA-45 before SCHEMA-28. Inject missing, duplicate and stale evidence and require the report to stay incomplete. |

**Review and completion.** For each change, reproduce the failure through the public entry
point. Review permissions, ownership, cancellation and recovery alongside the happy path.
Fix findings and rerun affected checks. At package end run the [repository checks](../guides/testing.md),
inspect the staged diff and merge through the queue. Record the exact tests and covered IDs
in the commit. Mark a row done only with its full acceptance criteria and merged implementation.
Keep the first display distinct from automatic repairs and the final reopened result.

**Acceptance preparation and sign-off.** Prepare [7B inputs](#7b-reference-data-and-review-coordination)
and freeze the [7A workloads](#7a-verification-and-measurements), versions and limits before scoring.
Keep the 120 development identities, ten CH combinations and blind tasks separate. Run the
performance package at the end against the fixed baseline. Include failed attempts, costs and
missing approvals. Recheck affected evidence after a fix. Use the [release calculation](#release-calculation)
on one candidate. Implementation ends with zero open code rows. Release also requires every
evidence row, 27/27 and the independent SCHEMA-R decision last.

### Agent 1 closeout

Column A covers the CLI, worker, permissions, independent checks, renderer, test drivers and
release report. Start with the [entry tests](../../kloxy/crates/kxcli/tests/it/main.rs) and
[manifest tests](../../kloxy/crates/kxcli/tests/it/manifest.rs). Preserve the typed contracts
and the negative cases for wrong units, a failed second call and a stale preview.

**Offline evidence.** The [manifest regression](../../kloxy/crates/kxcli/tests/it/manifest.rs)
checks stale resume, restore to a new folder and protected destinations. It copies the
authored H01 project, removes the entire authoring folder and exercises the
[native editor](../../kloxy/crates/kxcli/tests/it/native.rs) with undo, redo, save and cold reopen.
The independent CLI test repeats a sheet edit on all ten public training variants.
The 500-sheet equipment and paged example tests cover functional equivalence only.

**Remaining integration.** SCHEMA-39 must return the generated principle, field sheet,
point and port IDs from the authored H01 assembly. The manifest test currently finds
H01.PU001 in planning and edits sheet 1. Extend it to trace H01.PU001.R01 to E0 on
the generated sheets. SCHEMA-42 must expose the revision-bound render and print regions
and SCHEMA-43 the reviewed regeneration diff preserving a moved terminal. Training
copies cannot substitute for these calls. The [review pipe](../reference/engineering-sdk.md#approve-or-discard-a-running-manifest)
covers explicit discard, loss of the caller before approval and a stale decision.
The final planning delta and publication of linked copies recheck host authority.
Hard process termination during publication, provider coverage, all issue types,
installed UI automation, version upgrades and release evidence ingestion remain open.
Keep signed reviews, office measurements and authorised live trials separate.

**Provider checks.** The [offline HTTP cases](../../kloxy/crates/kxai/tests/transport.rs)
cover all three adapters with a complete pair of calls, truncated or malformed input,
duplicate IDs and unavailable tools. The host rejects the entire invalid batch before dispatch.

**Independent tests.** The [automatic repair comparison](../../kloxy/crates/kxcore/tests/it/listen/feedback.rs)
exercises stale and zero-budget stops, repair, repeat and cold verification on native
and linked copies. Selected objects produce an SVG and a one-to-one PDF crop.
The [CLI transcript](../../kloxy/crates/kxcli/tests/it/transcript.rs) emits KLOXY_CLI records
with --nocapture. A fresh binary copy and profile do not prove installer upgrade.
The [Windows probe](../../kloxy/tools/desktop-access.ps1) checks the three sheet buttons
in the project navigator on both H01 presets. The embedded development build exercises
visible controls only. Keyboard, installer and recovery runs still require a separate
Windows test session. SCHEMA-34 must expose selection ID, revision, approval state and comparison
controls before the full 5A workflow can assert these values externally.

#### 1A Transactions and isolation

**SCHEMA-23, SCHEMA-44.** Use the existing host transaction and private heating draft.
Deliver a single apply, audit and rollback path for typed calls, scripts and permitted
desktop commands. Give 1B the revision, cancellation and commit interface first.
Prove that a cancelled, interrupted, revoked or over-budget batch leaves the original,
linked files and caches unchanged. Reopen after approval, undo and redo. Execution must
stop if the worker cannot establish isolation.

#### 2A CLI and scoped access

**SCHEMA-38, SCHEMA-24.** Connect the runner to 1A and 1B. Ship the offline executable,
types, help and examples. Finish interrupted job recovery and revision-bound, paged
queries. Supply 4B with the access filter, query limits and response format. On a clean
installation use a path with spaces and umlauts, interrupt a job, resume or discard it
and verify one write. Compare cold and incremental context on 500 sheets and exercise
each provider's declared capabilities with offline replies.

#### 3A Visual and workshop evidence

**SCHEMA-26, SCHEMA-18.** Use 2A and the existing training copies. Publish bounded
editor and print views with object IDs, revision and scale for 6B. Trace every required
handover row back to the saved object and revision. Compare again with the pinned
templates from 3B. Detect a clipped label, stale crop, missing terminal and an invalid
forced issue. Check valid exceptions and ensure adjacent private content stays hidden.

#### 4A Engineering checks and repairs

**SCHEMA-25, SCHEMA-41.** Use 2A, 3A and the reviewed 3B inputs. Publish the rule and
finding interface for 4B first. Keep independent expected endpoints in the test harness.
Give 4B the public examples. Exercise the real feedback path and a command echo.
Identify the failing endpoint, apply only an unambiguous bounded repair and
recheck neighbours after reopening. A stale repair, empty test set or repeated fault
must stop. A spelling correction to a script cannot satisfy this check.

#### 5A Desktop and regression tests

**SCHEMA-20, SCHEMA-27.** Run the [comparison matrix](#verification-handoff) with the 3B profiles
and the generated projects from 4B. Drive the packaged Windows application using
the accessible controls from 5B. Compare first display, correction, save and reopen
by revision. Cover keyboard input, cancellation, stale selection and a blocked
approval. A skipped case or stale comparison must fail for its recorded reason.

#### 6A Installed workflow and release report

**SCHEMA-45, SCHEMA-28.** Build the independent runner early against training copies.
Finish with 4A, 5A and 6B on a clean installation. Run the [coding agent workflow](#coding-agent-workflow)
from an empty directory and on a retrofit. Cover correction, rollback, upgrade and
offline reinstall. Prove [script-independent handover](../reference/engineering-sdk.md#script-independent-handover)
on drawings produced by the authored job. Report commands, exit codes, changed IDs,
revisions and linked evidence. Complete SCHEMA-45 before closing SCHEMA-28. The report
must keep missing, duplicate and stale evidence visible even before stage 7.

### Agent 2 handoff

Column B covers project persistence, engineering actions and queries, catalogue content,
generation, bindings and editor behaviour. Start with a [native copy](../reference/engineering-sdk.md#native-project-scripts).
Use the [public Swiss cases](../reference/schema-norms.md#five-original-briefs) for development.
Keep independent answers outside generation and retrieval.

#### 1B Native project lifecycle

**SCHEMA-37.** Extend the existing KXP session with attachment, project history and
persistent recovery. Use the transaction interface from 1A. Deliver a fresh project,
a standalone KXS and a linked retrofit fixture to 2A. Add, rename and detach a drawing,
interrupt a save, restore a revision and reopen without the authoring environment.
Verify relative membership, stable IDs, collision handling and unchanged originals.
Place the handover KXP and all its KXS files outside any optional script directory.
Verify that another agent can read them after the disposable job folder is removed.

#### 2B Product and symbol selection

**SCHEMA-30, SCHEMA-31.** Start from the variant records and the
[actuator request](../reference/schema-norms.md#product-selection-case).
Use one search and binding implementation for the editor and agent. Give 3B reviewed
variants, port maps and expected refusals. Test two motor graphics for one device,
a mismatched actuator, swapped Y/U pins and an ambiguous order code. Preserve an
exact 2–10 V range or reject it explicitly. Confirm the bindings after reopen.

#### 3B Catalogue and Swiss templates

**SCHEMA-32, SCHEMA-21.** Use 2B and the reviewed product manifest. Ship the versioned
offline pack and pin drawings to its sources. Hand the first H01 pair to 3A and 4A early.
Finish all five families under both sheet profiles. Change a data sheet and a company
override, show the conflict, roll back the update and open the older project offline.
Repeating an import or template operation must preserve IDs and manual changes.

#### 4B Drawings from authored jobs

**SCHEMA-40, SCHEMA-33, SCHEMA-39.** Build the scoped context from 2A and 1B.
Connect the 3B templates and control cases to the 4A finding interface. Deliver the
[first H01 drawing pair](#next-shared-result) from an authored script, then extend it to
ventilation, cooling, rooms and the combined plant in both profiles. Return stable plant,
device, port, sheet and I/O references. Prove the incomplete brief stays incomplete,
the reviewed variant produces native objects and a repeated run makes no change.
A prebuilt example or a KXP plan with an empty KXS cannot close this package.

#### 5B Manual editing and desktop access

**SCHEMA-34, SCHEMA-35.** Deliver stable accessible names, IDs, focus order and a
scoped inspector for 5A first. Use 2B bindings and 4B drawings. Exercise symbol and
folder edits, wire routing, cross-sheet references, conflicts, renumbering, undo and
redo with keyboard and pointer. Reopen KXS, KXP and linked EWF cases after an
interrupted save. Preserve selection, hand edits and matching lists.

#### 6B Review and regeneration

**SCHEMA-42, SCHEMA-43.** Use the revisioned views and list links from 3A, generated
objects from 4B and edits from 5B. Deliver a review bundle and a three-way comparison
of the original generated objects, current manual edits and proposed replacement.
Move a terminal and change a device specification. Preview, decline, accept, undo,
redo and retry after restart. Preserve the terminal and unaffected sheets. Reject
stale publication. Test both Studio substitutes without losing unknown module data.

### Integration for both agents

- Column A covers the [CLI host](../reference/engineering-sdk.md#one-engineering-core),
  operation inventory, result types, packaging and independent expected failures.
  Column B supplies the project operations, exact ranges, templates, bindings and their
  examples. Keep the [SDK examples](../reference/engineering-sdk.md#script-example)
  consistent with the registered contracts. Test each action through its public entry point.
- Exchange the transaction interface from 1A before 1B finishes recovery, the finding
  interface from 4A before 4B finishes the control cases and the accessible controls
  from 5B before 5A completes external tests. Finish 6B before signing off 6A.
- When generated inputs change, integrate the current `main` and regenerate the inventory, [script declarations](../reference/kloxy.d.ts)
  and [KXS schema](../reference/kxs.schema.json) together. Check the `2-10V` choice
  in `tool.build_typicals`. Run `the_type_file_follows_the_registers` and
  `the_schema_file_follows_the_types` on the combined inputs.
- Work in a dedicated worktree and use the [normal merge queue](../guides/testing.md#into-main).
  Report the package, SCHEMA IDs, merged commit, callable operation or fixture, exact
  test, remaining gap and next step. Keep evidence in the commit or the relevant
  benchmark. Preserve existing row IDs and run `node kloxy/tools/docs.mjs --write`
  after reconciling the plan.

### Next shared result

Use one H01 project for the three exchanges. Repeat the first two as regression tests.
For the third, record the script-generated revision separately from the [training copies](../reference/schema-norms.md#company-test-standard). When a dependency is missing,
name the operation, fixture, expected behaviour and failing test, then continue independent work.

| Exchange | Agent 1 · SDK | Agent 2 · Engineering | Proof needed to proceed |
|---|---|---|---|
| 1 · Bind the same inputs | SCHEMA-22 and 36. Use the [two typed contracts](../../kloxy/crates/kxsdk/src/tools/engineering.rs) for discovery, input checks and generated types. | SCHEMA-21 and 37. Load the [CH profile](../reference/schema-norms.md#company-test-standard), create the native school draft and supply the [partial H01 brief](../../kloxy/crates/kxcore/tests/it/ki/public_planning/heating.json). | Resolve `heating/main` and `circulation` once. Keep unknown power open. Reject a stale revision, wrong project, protected edit and unsupported unit. Check the explicit 2–10 V variant separately. |
| 2 · Execute one safe change | SCHEMA-23 and 44. Bind the worker to the host-selected job and source revision. SCHEMA-38 reports the available operations and checks the reviewed preview ID. | SCHEMA-37 and 39. Connect the plant and pump operations to the existing workspace. Return the actual project and equipment references and affected objects. | Run a normal draft, cancellation and a failed second edit. Reopen and compare. Zero source writes before acceptance, zero duplicates on retry. A caller-supplied `confirmed` flag cannot approve a fact. |
| 3 · Verify both views | SCHEMA-18 and 20. Check the reopened drawing, connections and issue records against independent observations. | SCHEMA-21 and 39. Generate the principle and electrical sheets from the reviewed script inputs and protect a manual change. Use the same point and device IDs in the lists. | Trace a real run indication to the intended input. A command echo fails for the expected reason. Preserve the manual change and record missing evidence. Test the second sheet profile. |

### Acceptance packages

Stage 7 closes the [release table](#release-table). Prepare its inputs during development.
Use the [five public briefs](../reference/schema-norms.md#five-original-briefs) and
[shared cases](../reference/schematic-integration.md) without waiting for a customer.
Each line assigns one coordinator for the existing evidence rows. The named reviewer
or authorised operator in each row still performs and records the evaluation.

#### 7A Verification and measurements

The implementation owner coordinates reproducible execution and the evidence report. Prepare the hardware baseline
with stage 1 and run the measurements in the final performance package. Freeze workloads, budgets, independent answers and versions before scoring.

| Work | Evidence rows | Exit test |
|---|---|---|
| [Offline comparison](#automated-verification) | EFF-4, PLAN-V, PLANT-V, GEN-7, GEN-10, GEN-12, SCHEMA-SDK, SCHEMA-CHECK, SCHEMA-CLI, SCHEMA-V | Replay the editor, SDK and installed CLI against independent answers. Run SCHEMA-V after 6A and the required comparisons. Every seeded fault fails for its intended reason. |
| [Office hardware](#release-measurements) | PERF-1, PERF-2, PERF-3, PERF-4, PERF-5, PERF-6, SCHEMA-CLI-P | Record the baseline, fix ceilings before scoring and measure the full desktop and worker processes. Include 500-sheet incremental work and the unchanged repeat. |
| [Live models](#live-model-evaluation) | AI-10a, GEN-11, INT-6, PLANT-L, SCHEMA-AGENT, SCHEMA-CLI-L, SCHEMA-L | With the authorisations and reviews required by each row, compare held-out jobs by family and caller. Apply the [first-pass, time and safety targets](#measures). Keep failed attempts in the denominator. |

#### 7B Reference data and review coordination

The implementation owner assembles the inputs and prepares disposable project copies for the reviewers.
Start the first two lines alongside stage 1. Keep the independent reference answers out
of the catalogue, generated examples and agent context.

| Work | Evidence rows | Exit test |
|---|---|---|
| [Engineering inputs](#engineering-inputs) | GEN-13, PLANT-D, PLAN-D, NORM-1, NORM-1a, SCHEMA-D, SCHEMA-DATA | Supply reviewed references, sources, exclusions, product variants, test limits and both profiles. Freeze SCHEMA-DATA for 2B and 3B, then complete SCHEMA-D with the reviewed baseline. |
| [Independent baselines](#manual-acceptance) | DELIVERY-0, AI-10, INT-6b | Review both sheet profiles, reference tasks and blind cases before the corresponding comparisons. |
| [Planner and workshop reviews](#manual-acceptance) | PLAN-R, PLANT-R, GEN-14, NORM-9, DELIVERY-2, DELIVERY-3, DELIVERY-4, DELIVERY-6, DELIVERY-7 | Obtain the required reviews of plans, drawings, clauses, issue data, MacSchema exchange and the independent test import. Recheck corrections after reopen. |
| [Desktop and SDK handover](#manual-acceptance) | SCHEMA-UI, SCHEMA-CLI-R | After the matching 7A checks, have independent reviewers repeat the packaged UI and script-free transfer on the candidate. Return the evidence for the dependent live trials. |

#### Final release

**SCHEMA-R** belongs to the planner and trade reviewers. The implementation owner supplies evidence.
Close the implementation when every required code row in both agent sections is `done` on
`main`. For release, all preceding evidence rows must also pass for the candidate and the
[release calculation](#release-calculation) must show **27/27**. Record the independent
[release decision](#release-decision) last. Regenerate the [summary](../STATUS.md) and confirm
zero remaining implementation rows and zero outstanding evidence items. Check for dropped
requirements and stale results before declaring the release complete.

If a check fails, the package owner reproduces it, adds a regression case, fixes the
implementation and reruns affected comparisons. Identify stale evidence when a build,
input or profile changes. Keep unverified items open. Assign each new implementation
gap to one owner and one package, preserving the original failing acceptance check.

Use the [blueprint](../reference/architecture.md), [shared cases](../reference/schematic-integration.md)
and [five public briefs](../reference/schema-norms.md#five-original-briefs). No customer site is
needed. MCP stays [deferred](#deferred) and contributes no work, acceptance prerequisite or credit.
PLC hardware, point mapping and documented functions are in scope. Controller software, simulation
and web HMI follow in [Studio](../reference/studio.md#after-schematic-acceptance).

[Implementation](#stages) · [Inputs](#engineering-inputs) · [Automated checks](#automated-verification) ·
[Human review](#manual-acceptance) · [Model trials](#live-model-evaluation) ·
[Hardware](#release-measurements) · [Release](#release-decision)

## Coding agent workflow

**Deliverable.** A coding agent with the installed SDK, an allowed job folder and a brief can
author and run TypeScript, create or update a project, inspect the saved result and correct a
draft from structured findings. No repository checkout, desktop automation, model provider
inside Kloxy or MCP is needed. Follow the [SDK contract](../reference/engineering-sdk.md)
and [architecture decision](../decisions/2026-12-22-local-engineering-sdk.md).
See [current capabilities](#current-capabilities) for runnable paths. The following steps
define acceptance for the complete workflow.

**First project to demonstrate before scaling up**

1. Start in an empty output root. Discover the installed capabilities. Initialise a native school
   project with the [CH profile](../reference/schema-norms.md#company-test-standard). Read the
   German heating brief and write [a small script](../reference/engineering-sdk.md#script-example).
2. Leave pump power and valve actuation open. Preview both views. The affected selection is
   incomplete. Show the source and the one decision that unblocks it. No invented product,
   protective device, feedback contact or verified verdict.
3. Supply the separately reviewed input variant. Generate an editable principle and electrical
   drawing on a private revision. Trace the run indication from the contact through terminals
   to the expected I/O point. Compare findings, images, lists and changed IDs after a cold reopen.
4. Inject a command echo in place of feedback. Require a failing test with the right endpoint.
   Correct the script using the approved evidence, rerun and preserve a manual terminal move.
   An unchanged repeat produces no new objects or edits. A lost response causes no duplicate write.
5. Reopen in Studio, review the exact diff and test decline, accept, undo and redo. Repeat on a
   saved retrofit with a concurrent manual change. The original stays intact until review.
6. Hand over a [native copy](../reference/engineering-sdk.md#script-independent-handover).
   Reopen it without the job or scripts. Edit the same kinds of objects as in a hand-drawn
   project, save, reopen and let a fresh agent inspect the changed project from its native data.

**Ownership.** Follow the [next iteration](#next-iteration) for both columns. Use the
SCHEMA-26 renderer in SCHEMA-42. Supply the schema, examples and compatibility tests
for each operation. Synchronise on the generated contract before editing shared files.

**Dependency order.** SCHEMA-22 and 36 supply the operation catalogue and typed contracts.
SCHEMA-23 and 44 guard writes through SCHEMA-38. SCHEMA-37, 39 and 40 supply the project,
drawing operations and queries. SCHEMA-45 combines these paths and passes results to
SCHEMA-28. No implementation row waits for a live trial.

The [Studio module contract](../reference/engineering-sdk.md#studio-extension-boundary) is
tested with substitutes in this iteration. It feeds STUDIO-1 through STUDIO-4 later.
Keep deployed controllers, HMI runtimes and simulation outside Schema acceptance.

## Release table

This table maps the scope in the repository to the next acceptance check. Each row requires
its implementation and evidence from the same candidate. See the [release calculation](#release-calculation)
for scoring. The target is **27 of 27**. A partial implementation earns no release credit.

| Area | Current scope | Implementation · SCHEMA IDs | Required result and evidence |
|---|---|---|---|
| Architecture | Shared engineering core and format adapters | 1, 19, 22, 23, 38, 43 | Layer and adapter tests pass, one writer, no format or view dependency in engineering logic. SCHEMA-V. |
| Native KXP and KXS | Standalone KXS, KXP copies, scripted rename and detach | 14, 19, 35 | Open, change, interrupt, recover, undo and reopen without identity drift. PLANT-V, SCHEMA-V. |
| EWF and other adapters | MacSchema adapter and linked-file checks | 19, 23, 35 | Standalone and linked round trips, unchanged bytes, losses explained, test adapter parity and MacSchema reopen. GEN-12, DELIVERY-3. |
| CAD editing | Native tools, routing and layout checks | 12, 13, 35 | Both sheet kinds editable at print scale, routing and manual positions survive changes. DELIVERY-4, PERF-6. |
| Symbols and libraries | Symbol classes, variants and personal folders | 31, 35 | Same motor across graphics, personal tree, authoring and port checks survive reopen. SCHEMA-CHECK, DELIVERY-2. |
| Catalogue software | Variant records, ranked search and partial bindings | 29–32 | Import, technical search, version pin, replacement and rollback. SCHEMA-CHECK. |
| Verified products | Reviewed pack and coverage counts pending | 29–32 | Every required variant on the frozen list has reviewed evidence and bindings. Publish actual verified / required counts by manufacturer. GEN-13, SCHEMA-DATA, GEN-14, SCHEMA-AGENT. |
| PLC hardware and I/O | Station capacity, channel assignments and tracing | 8, 10, 11, 31 | Reconcile slot, channel, reserve, address, conductor and signal. GEN-7, GEN-10, DELIVERY-6. |
| Project and plant model | Partial briefs, equipment and room exceptions | 2–5, 17, 33, 37, 39 | Preserve partial facts, revisions, room exceptions and regulation clauses. PLAN-D, PLAN-V, PLAN-R. |
| Principle and hydraulics | Process paths and sample principle sheets | 6, 21, 25, 33 | Validate flows, ports, bypass and sensor positions independently across sheets. PLANT-D, PLANT-V, DELIVERY-4. |
| Electrical generation | Built-in generation and training drawings | 7, 9–12, 21, 31 | Correct named terminals, switching and continuations, including combinations without an exact typical. GEN-7, GEN-10, GEN-14. |
| Agent context and planning | H01 and native project queries, staged impact | 16, 24, 30, 40 | Retrieve just the authorised evidence, explain decisions, abstain on missing facts. PLAN-V, INT-6. |
| Checks and repairs | Connectivity, readability and selected repairs | 11, 13, 15, 25 | All required defects detected for the right reason. Valid cases pass, unsupported repairs stop. PLANT-V, SCHEMA-V. |
| Swiss starter drawings | Five training cases in two profiles | 21, 32, 33 | Five paired editable sets × two sheet profiles, protected change and repeat. GEN-13, DELIVERY-0, DELIVERY-4, DELIVERY-7. |
| Standards and rule coverage | Public CH baseline with clause review pending | 18, 25, 33 | Each in-scope claim traced to applicable evidence and tests. NORM-1, NORM-1a, NORM-9. |
| Workshop and handover | Output generation and partial comparisons | 18, 19, 20 | Every issued sheet and list reconciled, corrected and independently reopened. DELIVERY-3, DELIVERY-6. |
| End-to-end workflow | Offline examples and a separate H01 planning job | 14, 17, 35 | Partial brief to reviewed issue and retrofit with no lost or repeated decisions. PLAN-R, PLANT-R. |
| Office performance | [Drawing replay](../benchmarks/2026-12-19_tempo-office.md) on a proxy machine | 20, 24, 26–28, 35, 38, 40, 43 | Bounded reads, render and edits within frozen budgets on office hardware. EFF-4, PERF-1 through PERF-6, SCHEMA-CLI-P. |
| Real model reliability | [Offline checks](../benchmarks/2026-12-18_int-offline.md) available, live trials pending | 20, 24, 28, 30, 45 | Meet the [paired targets](#measures) with independent tasks and recorded misses. AI-10, AI-10a, GEN-11, INT-6b, INT-6, PLANT-L, SCHEMA-L, SCHEMA-AGENT, SCHEMA-CLI-L. |
| Internal SDK | Operation inventory and typed declarations | 22, 23, 36 | Every supported action has a typed contract, lifecycle, example and denial case. SCHEMA-SDK. |
| Structured tool calls | Shared host transactions for selected calls | 22–24 | Schema, error, scope, dry run and single commit parity. SCHEMA-SDK. |
| TypeScript automation | Isolated Windows entries and multi-file H01 jobs | 22, 23, 36, 38, 41, 44 | Same rights, rollback, bounded runtime and generated types. SCHEMA-SDK. |
| Model portability | Provider capability checks pending across models | 24, 26 | Each advertised provider passes its declared capability profile. SCHEMA-SDK, SCHEMA-L, SCHEMA-AGENT. |
| Visual and multimodal checks | Layout checks available, revisioned images pending | 26, 42 | Versioned render evidence catches seeded visual faults, with a tested fallback. SCHEMA-CHECK, SCHEMA-UI, SCHEMA-AGENT. |
| Desktop automation tests | Packaged Windows workflow pending | 27, 34, 35 | Shipping application passes the external interaction suite. SCHEMA-CHECK, SCHEMA-UI. |
| Common desktop access for agents | Selected accessible controls and inspector commands | 27, 34 | A second client completes the same scoped Kloxy tasks via the visible UI. SCHEMA-UI, SCHEMA-AGENT. |
| Coding agent SDK and local CLI | Manifest, preview, planning draft and native handover | 22–26, 36–45 | A coding agent independently produces, tests and revises an editable project through the installed SDK. SCHEMA-CLI, SCHEMA-CLI-R, SCHEMA-CLI-L, SCHEMA-CLI-P. |

External coding agents use the [local SDK](../reference/engineering-sdk.md) for reproducible jobs.
Desktop agents use the visible Windows application and its accessibility tree. Both paths
keep the Rust SDK internal. Report both separately from built-in tools. Neither requires
a remote service, hidden approval command or general-purpose access to the desktop.
Treat a desktop agent as having the rights of the signed-in user. An accessible confirmation
button alone cannot prove human approval. Use disposable copies and stop before approval. Keep
the reviewed issue in a separate planner session outside the driver's control. A general third-party
programming API remains outside this claim.

## Stages

### Agent 1

**SDK, verification and delivery.** Start with the [closeout instructions](#agent-1-closeout) and the [H01 exchanges](#next-shared-result).
Keep expected results independent of generation.

| Id | Work | Done when | Status |
|---|---|---|---|
| DRAFT-8 | Join the drawing and persistence cases in one H01 replay | Extend the [school and retrofit runs](../../kloxy/crates/kxcore/tests/it/listen/feedback.rs) for both starts on native KXS and linked EWF copies. Drive approval via the desktop command and the agent via registered tools. Exercise the [acceptance cases](../reference/schematic-integration.md#acceptance-cases), including interrupted work, save, reopen and a repeat. Fail the test if a helper supplies the reviewed intent, candidate list, repair or passing verdict in place of the production path. | done |
| SCHEMA-1 | Define executable coverage for complete plants | Extend the existing [integration cases](../reference/schematic-integration.md) with a versioned test matrix for the [reference jobs](../reference/schematic-integration.md#reference-jobs). Record each required role, connection, permissible open end, protected edit, output and expected refusal independently of generation. Fail the test on a missing case, hidden skip or duplicate identity. Keep the development and blind inputs separate. | done |
| SCHEMA-6 | Verify water and air paths through complete branches | After SCHEMA-1 and SCHEMA-2 extend the [principle graph](../../kloxy/crates/kxsdk/src/principle/graph.rs) across equipment and sheet continuations. Follow ports, branches, flow evidence, mixing and isolation states where defined. Identify the affected branch and source on wrong-side sensors, reversed ports, crossed media, disconnected sections and ambiguous direction. Preserve intentional open ends. Compare fresh and incremental traces after a change. | done |
| SCHEMA-12 | Lay out and route complete drawing sets | After SCHEMA-1 extend [sheet planning](../../kloxy/crates/kxsdk/src/plant/sheet_plan.rs) and [routing](../../kloxy/crates/kxsdk/src/wiring/autolayout.rs) for grouped equipment, page breaks, spare areas, potential rails, continuation references, labels and company layouts. Integrate SCHEMA-9 and SCHEMA-10. Test dense and rotated examples on both sheet kinds. Compare deterministic routes, crossings and page use. Preserve manual anchors and report unsatisfied constraints. | done |
| SCHEMA-11 | Check physical continuity independently of the generator | Start with SCHEMA-1 and the existing requirement checks. After SCHEMA-10 compare actual named pins, required and forbidden paths, point identities and channel or bus assignments in a reopened copy against independent expectations. Link findings to sheet, object and source. Reject a bypass, swapped equal-type destinations, missing conductor, wrong station and a label-only connection despite matching counts. Preserve the supported switching checks. | done |
| SCHEMA-13 | Verify readability in the editor and on issued pages | After DRAFT-7 and SCHEMA-12 extend [readability checks](../../kloxy/crates/kxcore/src/check/readability.rs) to printed PDF scale, clipping, text and symbol collisions, ambiguous line crossings, terminal labels, references and title blocks. Test intentional junctions, valid near misses, long names and missing fonts. Compare object geometry and rendered pages. Preserve the [warning policy](../decisions/2026-12-08-layout-rules-warn.md) for manual drawing. | done |
| SCHEMA-15 | Repair related findings without weakening the brief | After DRAFT-6, DRAFT-7 and SCHEMA-11 through SCHEMA-14 add bounded proposals for a missing required component, incompatible article, cross-sheet endpoint and displaced group. Reuse the existing repair budget and the original obligations. Recheck electrical, process, layout and neighbouring work after every step. Stop on ambiguity, protected work, uncertain sizing, repeated failure or loss of permission. Compare a cold rebuild. | done |
| SCHEMA-18 | Reconcile every workshop and handover output | After SCHEMA-11 through SCHEMA-14 extend existing release comparisons across drawing PDF, cabinet, materials, cables, terminals, I/O, registers, EDE, function descriptions, test records and revision changes. Trace each supported row to a source and revision. Flag missing, stale, extra and unverified outputs. Exercise the approved NORM profile, a legitimate recorded exception and an invalid forced issue. A bypass never earns a verified result. | active (code) |
| SCHEMA-19 | Recover interrupted changes and exchange existing projects | After SCHEMA-14 and SCHEMA-18 exercise native, standalone and linked EWF copies through the shipping registry. Cover takeover, a missing symbol, conflicting external edits, interrupted writes, recovery, version upgrade, unrepresentable data and fallback to the previous issue. Verify unrelated bytes, hand edits, identity mapping and loss reports. Run the same supported operations through the test adapter. Fix uncovered recovery paths without a second writer. | done |
| SCHEMA-20 | Automate the complete release comparison | Extend SCHEMA-1 alongside development. Finish after SCHEMA-2 through SCHEMA-19, SCHEMA-21 and DRAFT-8. Drive the desktop and built-in agent operations on copies through production entry points. Compare expected, first displayed, repaired, saved and reopened results. Include cancellation, bounded reads on 500 sheets and injected missing evidence. Emit one report linking independent findings, costs where available and the original matrix outcomes. Preserve unresolved fields for SCHEMA-28. Test that a skipped case, stale report or false success prevents closure. | active (code) |
| SCHEMA-22 | Publish the internal SDK operation catalogue | Start from [kxsdk::api and host tools](../reference/agent-scripts.md), the [registry](../../kloxy/crates/kxcore/src/ai/register.rs) and the [shared scenarios](../reference/schematic-integration.md). Inventory reads, selection, edits, generation, check, repair, review, undo, save and issue. For each operation declare stable ID, version, input and result types, units, errors, scope, effects, mode, limits and permitted callers. Mark planner-only actions explicitly. Provide the internal source definitions for SCHEMA-36. Classify every existing script method and its result, including legacy callers. Fail on drift, missing classification, unreviewed expansion or incompatible version. | done |
| SCHEMA-23 | Enforce one transaction across SDK, tools and scripts | Structured heating calls and QuickJS share a host transaction with per-call permission checks and cancellation. After SCHEMA-22 test typed operations, structured calls, bounded QuickJS scripts and allowed desktop commands on the same task and revision. Resolve permissions per nested call including generic dispatch. Preview a batch on a private copy. Reject invalid IDs, stale approval, revoked rights, out-of-scope reads and file or network effects. Cancel, exhaust limits and inject failure mid-batch without live changes. Apply once with planner approval, audit, undo, redo and reopen across adapters. | active (code) |
| SCHEMA-24 | Bound agent context and verify provider compatibility | After SCHEMA-22 connect [context](../../kloxy/crates/kxcore/src/ai/context.rs) to revisioned object, connection, source, example and decision queries. Provide a compact overview, paged details and changed objects only. Compare fresh and cached results on 500 sheets. Declare model capabilities for structured calls, images and streaming. Replay recorded synthetic replies for each supported provider, including partial calls, invalid units, retries, cancellation, timeouts, poisoned source text and unavailable capabilities. No implicit provider switch or duplicate edit. | active (code) |
| SCHEMA-25 | Check the company standard and control evidence independently | Use the [CH cases](../reference/schema-norms.md#control-and-drawing-cases) and SCHEMA-11, 13 and 18. Resolve rule, applicability, source, revision, severity and observed object or endpoint. Distinguish company policy, manufacturer limits and reviewed clauses. Compare process, control, I/O, wiring, printed output and handover after reopen. Exercise each valid case, missing evidence and a single targeted fault. An unavailable check stays visible and blocks the affected verified claim. Add the SCHEMA-21 drawings when available. | active (code) |
| SCHEMA-26 | Give agents revisioned visual evidence | After SCHEMA-24 reuse the editor and print renderers for an overview and bounded crops with page, object IDs, scale, revision and before/after links. Mask unrelated content before disclosure. Test clipped labels, wrong junction dots, occlusion, stale crops, adjacent confidential objects and unavailable images. Reconcile visual observations with geometry and connectivity. Never infer electrical continuity or approve issue from pixels. Measure render time, bytes and cancellation. | active (code) |
| SCHEMA-27 | Exercise the real Windows application from outside | Start after SCHEMA-17 and complete with SCHEMA-34. Drive a packaged build in an isolated user session through Windows UI Automation and keyboard input. Cover open copy, select, inspect, query product, propose, compare both sheets, defer, cancel, resume and inspect a reopened result. Record the accessible tree, focus and redacted evidence on failure. Test DPI, language, wrong window, stale selection, blocked approval and cancellation. Avoid internal IPC and coordinate-only assertions. | open (code) |
| SCHEMA-28 | Calculate release coverage and prevent false passes | Extend SCHEMA-20 after SCHEMA-22 through SCHEMA-27 and SCHEMA-29 through SCHEMA-45. Implement the [release calculation](#release-calculation) in the existing comparison report. Record expected and executed identities, evidence links, revision, path, performance and model metrics. Inject a missing profile, stale render, duplicate run, empty product role, unreviewed clause and a skipped or failed trial. Verify the affected row stays open. The calculation runs with incomplete evidence before the first acceptance run. | active (code) |
| SCHEMA-36 | Generate the typed engineering SDK | After SCHEMA-22 define the [exported subset](../reference/engineering-sdk.md#contract-and-discovery). Generate inputs, return values, typed references, unit-bearing values, errors, schemas, examples and offline help. Eliminate untyped results across the existing script declarations. Type-check valid scripts and reject wrong pins, dimensions, nullability, missing capabilities and incompatible major versions. Test installed and previous supported clients, drift, nested private fields and legacy automation compatibility. | done |
| SCHEMA-38 | Ship a local command line for project jobs | Start discovery after SCHEMA-22. Register the app layer and package the [CLI](../reference/engineering-sdk.md#local-workflow), versioned declarations, examples and offline type checker. Integrate SCHEMA-36 and SCHEMA-37. Native open and copy with optional drawing rename use ProjectDraft. Enable script execution only through SCHEMA-44. Support explicit project selection, [one-command manifest builds](../reference/engineering-sdk.md#authoring-and-running-a-complete-project), previews, draft runs, resume, machine-readable output, help, interruption and documented exit codes. Exercise the installed binary and paths containing spaces or non-ASCII characters with no developer environment. Later capabilities register as they land. | active (code) |
| SCHEMA-41 | Provide engineering assertions and a repair loop | After SCHEMA-25, SCHEMA-36 and SCHEMA-38 run typed local tests for requirements, topology, physical continuity, I/O, layout and issued data. Compare against frozen expectations outside script control. Report [actionable failures](../reference/engineering-sdk.md#machine-results-and-repair) with field paths, object IDs, revisions and sources. Add bounded repairs for supported findings. Test a correct refusal, false pass, empty suite, changed requirement, repeated fault, budget stop and stale repair. Revalidate neighbours and cold results. | active (code) |
| SCHEMA-44 | Isolate external scripts and their effects | After SCHEMA-23 and SCHEMA-36 implement the [job boundaries](../reference/engineering-sdk.md#revision-and-permission-boundaries) in the shared host and restricted worker. Validate the exact import graph before execution. Bound time, memory, output, tools and cancellation. Deny undeclared files, escaping links, network, shell, automatic triggers and privilege expansion. Instrument KXP immediate saves, companion files, linked originals and caches. Prove no live writes on error, interrupted execution, forged scope, rights revocation or a hostile project. | active (code) |
| SCHEMA-45 | Automate the installed coding agent workflow | Start the [first project](#coding-agent-workflow) with SCHEMA-38 and the H01 operations. Complete after SCHEMA-36 through SCHEMA-44. Drive the packaged CLI from an independent process with only documented commands, generated types and permitted inputs. Test blank start, saved retrofit, editing a script, failure and correction, cold reopen in Studio, rollback, repeated run, version upgrade and offline reinstall. Emit machine-readable results for SCHEMA-28. Keep scripted replay, human review and actual agent trials distinct. | active (code) |

### Agent 2

**Planning, catalogue, drawings and desktop.** Follow the [Agent 2 packages](#agent-2-handoff)
and supply the [H01 project and drawing pair](#next-shared-result).
Keep the released catalogue separate from evaluation answers.

| Id | Work | Done when | Status |
|---|---|---|---|
| SCHEMA-2 | Describe reusable equipment and its interfaces | Extend [catalogue plant types](../../kloxy/crates/kxcatalog/src/plant_type.rs) and [typicals](../../kloxy/crates/kxcatalog/src/typical.rs) with the missing versioned links between equipment roles, technical ranges, media ports, pins, variants, point roles, articles and approved examples. Cover pumps, valves, fans, dampers, sensors and room devices. In the catalogue editor show missing or incompatible links before publication. Test migration, replacement and pinned project versions. | done |
| SCHEMA-3 | Carry partial briefs through to every pilot equipment type | After SCHEMA-2 extend [planning](../../kloxy/crates/kxproject/src/planning/mod.rs), [promotion](../../kloxy/crates/kxproject/src/planning/requirements.rs), tables and capture beyond the pump and mixing valve. Resolve equipment by stable role and profile. Preserve original units, cited alternatives, deferred decisions and exclusions through paste, import, correction and reopen. Test a renamed type, contradictory document revision, missing rating and repeated promotion with no duplicates. | done |
| SCHEMA-4 | Derive plant alternatives from room requirements | After SCHEMA-3 extend the school case from room counts to served zones, equipment, point demand and quantities. Compare an individual and a shared solution using approved profiles. Show assumptions, missing design inputs, effort and cost differences where supplied. Ask once for a common choice. Verify 24 assigned rooms, 23 cooled, one preserved exception and no invented devices or firm order quantities. | done |
| SCHEMA-5 | Trace functional requirements to schematic evidence | After SCHEMA-2 extend [feedback roles](../../kloxy/crates/kxproject/src/feedback.rs) to documented enable conditions, interlocks, operating states, setpoints, alarms and dependent signals for the reference jobs. Retain text-only descriptions. Show missing, conflicting and unsupported clauses. Changing only a documented delay updates affected records and test obligations without moving wires. Never report controller behaviour as tested from text. | done |
| SCHEMA-7 | Explain and validate engineering selections | After SCHEMA-2 and SCHEMA-3 extend [equipment selection](../reference/plant-context.md#equipment-selection) with reviewed project inputs, units and bounded calculation or lookup methods for the supported pump, valve, feeder, protection, switching and cable choices. Show inputs, source version, applicable range, alternatives and uncovered checks. Exercise boundary values, conflicting tables, missing load or cable data and a changed rating against independent results. No extrapolation or automatic safety approval. | done |
| SCHEMA-8 | Plan station, cabinet and network capacity | After SCHEMA-2 extend [assignment](../../kloxy/crates/kxplc/src/assign.rs) from individual demands to a provisional station, module, cabinet, terminal, supply and bus plan. Use explicit profile limits and reserves. Compare wired and bus variants. Preserve locked assignments, detect overload, duplicate addresses, incompatible channels and unavailable capacity. Report remaining demand and show the changed parts list. | done |
| SCHEMA-9 | Compose a complete plant without an exact typical | After SCHEMA-4 through SCHEMA-8 and DRAFT-4 extend the [generator](../../kloxy/crates/kxsdk/src/plant/generate.rs) to connect compatible reviewed subassemblies by role and interface across plants and sheets. Test an unseen combination with no exact match. Reject a visually similar incompatible group, including a signal range or direction mismatch. Missing evidence stops only dependent work and is visible in coverage. Reordered inputs yield the same identities, connections and origin records. | done |
| SCHEMA-10 | Generate conductor and terminal detail across boundaries | After SCHEMA-8 and SCHEMA-9 complete supported panel, field and bus paths from device pin through conductor, terminal, jumper and continuation to the specified destination. Bind cores, reserves, shields, references and ports where documented. Keep an unverified bundled link distinct from known individual pin assignments. Compare drawings, terminal and cable lists for a shared return, repeated local tag and cross-cabinet connection. | done |
| SCHEMA-21 | Ship editable Swiss starter templates | Start from the [public briefs and sheet presets](../reference/schema-norms.md#start-a-project). Load the [company test standard](../reference/schema-norms.md#company-test-standard). Use existing KXS drawings, catalogue bindings and profile selection. Supply exact range handling and the first H01 pair early to SCHEMA-29 and SCHEMA-20. H01 is available as a private desktop copy with linked principle and electrical sheets, independent run indication and a manual edit replay test. All five training copies include process and field views in both presets. Complete the reviewed catalogue links and conflict comparison. Preserve exact source ranges through planning, including the [2–10 V case](../reference/schema-norms.md#from-brief-to-drawing). Offer a copy for local changes, show conflicts and keep older projects pinned. Integrate SCHEMA-9, SCHEMA-10 and SCHEMA-12. Verify both presets, reopen, an unsupported interface and a repeat without duplicate objects. | active (code) |
| SCHEMA-14 | Preserve authored work through plant revisions | After SCHEMA-9 and SCHEMA-10 extend [regeneration](../../kloxy/crates/kxsdk/src/plant/regenerate.rs) across device substitutions, wired-to-bus changes, deleted branches, readdressing and revised company templates. Preview old, proposed and protected values. Retain moved terminals, deleted parts and unaffected overrides. Reject stale inputs. Verify cancellation, one local undo, redo, reopen and zero additional changes on repeat. | done |
| SCHEMA-16 | Reuse reviewed corrections with explicit consent | After SCHEMA-1 and DRAFT-1 connect [corrections](../../kloxy/crates/kxagents/src/corrections.rs) to desktop review. Preview a redacted before and after example, save it locally on request, match by compatible roles and versions, explain reuse and support deletion after restart. Promotion to a company library needs separate approval. Test revoked rights, obsolete templates, cross-client isolation, exclusion of blind tasks and no implicit model training. | done |
| SCHEMA-17 | Guide a planner through a whole project change | After DRAFT-8 and SCHEMA-14 through SCHEMA-16 connect the existing project explorer, planning table, both drawings, I/O, checks and issue preview by stable selection. Show one prioritised decision list with affected objects and evidence. Allow keyboard navigation, defer, resume, compare, accept or discard by valid scope. Test a partial failure, manual edit during agent work and reopening without repeated questions. Keep native actions available offline. [Desktop navigation](../reference/plant-context.md#inspect-one-change-in-studio) is implemented. Desktop decisions and bounded repairs from SCHEMA-15 use the displayed revision. | done |
| SCHEMA-29 | Capture product variants with source evidence | Extend [equipment](../../kloxy/crates/kxcatalog/src/equipment.rs) and SCHEMA-2. Key manufacturer, series, order code, regional variant and revision. Review permitted PDF or manual input by field with source, page, revision, units, pins, ports, voltage, command and feedback direction, span, scaling and protocol. Retain conflicting versions and unknowns. Import twice without duplicates. A lead, terminal and product code are different identifiers. Reuse the exact range support from SCHEMA-21. | done |
| SCHEMA-30 | Search the reviewed catalogue in engineering language | After SCHEMA-29 share one indexed query across desktop and agent. Test order codes, aliases, German abbreviations, units, typos and the [actuator request](../reference/schema-norms.md#product-selection-case). Explain ranking, conflicts, gaps and one useful clarification. Return alternatives without binding on ambiguity. Require exact match or explicit refusal on the frozen queries. Distinguish verified products from legacy guesses. Measure warm and cold queries offline. | active (code) |
| SCHEMA-31 | Bind products to compatible graphics and typicals | After SCHEMA-29 extend [article resolution](../../kloxy/crates/kxcore/src/docs/articles.rs), symbol classes and typicals. Match function, view, verified port/pin map, signal span, direction and supply. Electrical preview resolves named pins on the selected sheet against the exact version and function. ProjectDraft pins reviewed sources and checks electrical and linked principle placements after reopening a native copy. Resolve alternatives across source, personal and company views. Eliminate first-match selection for unresolved groups. Test two motor drawings for one device, a distinct actuator, swapped Y/U, absent pin, different bus variant, stale source and equal-looking incompatible symbol. Recheck electrical and principle views after reopen. | active (code) |
| SCHEMA-32 | Deliver the reviewed product pack and manage updates | After SCHEMA-30 and SCHEMA-31 import the SCHEMA-DATA manifest incrementally. Supply a versioned local pack, original symbol and typical links, provenance, customer overrides and offline search. Pin projects to a revision. Diff a changed data sheet, withdrawn product, substitute and conflicting company override before migration. Revalidate dependent points, terminals, lists and drawings. Test rollback, offline reopen, missing files and identical reimport. Report every uncovered role. | open (code) |
| SCHEMA-33 | Ship regulation and control examples with both drawing sets | After SCHEMA-21 and SCHEMA-31 bind the [control cases](../reference/schema-norms.md#control-and-drawing-cases) to functional descriptions, plant points, actual paths and test records in both profiles. Expose the company profile, source, locks, proposal, missing sequence and affected contracts. Demonstrate a changed control clause, device substitution and wired-to-bus change. Preserve local overrides and keep text-only evidence unverified. Reuse SCHEMA-25 findings. | open (code) |
| SCHEMA-34 | Expose the planner workflow to desktop agents | After SCHEMA-17 add stable accessible roles, names, automation IDs, focus order and keyboard commands to the explorer, decisions, catalogue, drawing selection, comparison and findings. Provide a bounded, synchronised object and connection inspector for the canvas. Announce selection, revision, busy state, errors and allowed actions. Reuse normal desktop commands and permissions. Expose no hidden objects or privileged automation endpoints. Test keyboard-only work and changed zoom with SCHEMA-27. | active (code) |
| SCHEMA-35 | Close the manual editing and retrofit workflow | Use SCHEMA-14, SCHEMA-17, SCHEMA-31 and SCHEMA-34. Complete keyboard and pointer journeys for symbol editing, folder changes, placement, pins, wire routing, cross-sheet references, renumber, copy, conflict resolution and protected edits. Exercise an unsaved edit during a proposal, save failure, recovery, undo, redo and reopening through KXS, KXP and EWF. Render only affected sheets. Verify active selection, no lost work, matching lists and bounded memory on dense projects. | open (code) |
| SCHEMA-37 | Manage complete project jobs without a window | Start from [workspace creation](../../kloxy/crates/kxcore/src/plant/pages.rs) and SCHEMA-19. Integrate SCHEMA-22 and SCHEMA-23 for the approved operations. Initialise a native project with a pinned profile. Expose project metadata, history and drawing membership to typed scripts. The native host stages membership changes by stable ID and publishes a separate KXP/KXS copy. Native scripts attach a host-selected standalone drawing, rename and detach by ID with session undo and redo. Published copies carry recoverable KXP and KXS revisions. Verify the final 1A transaction integration. Preserve standalone files. Stage existing projects through adapters. Validate manifests, relative paths, source revisions, collision handling, move, copy, restore and interrupted work. Show that a planner can reopen the result without the script. | active (code) |
| SCHEMA-39 | Expose high-level plant and drawing operations | After SCHEMA-36 and SCHEMA-37 compose existing planning and generation APIs behind the [typed script example](../reference/engineering-sdk.md#script-example). H01 supports a typed assembly preview from the bound brief. Native scripts stage planning additions and proposed facts in batches. Complete with SCHEMA-21, SCHEMA-31 and SCHEMA-33 across all five families. Cover rooms, equipment, alternatives, exact products, point functions, I/O, principles and electrical sheets in batches. Support explicit fine edits by scoped ID and named port. Test key reuse, partial input, missing choices and protected work. No coordinate scripting required for standard assemblies. | active (code) |
| SCHEMA-40 | Expose the engineering context to scripts and CLI | Private H01 and native KXP scripts share revision-bound planning queries and the desktop channel tracer. Use SCHEMA-24 and SCHEMA-36 to project the [scoped graph](../reference/engineering-sdk.md#context-for-a-coding-agent) into overview, resolve, trace, search, explain, readiness and impact queries. Include versions, units, provenance, missing edges, conflicting sources and changed objects. Accept stable references across renames and reject ambiguous tags. Demonstrate one grouped question, exact versus approximate products, independent feedback and a 500-sheet incremental query. Prove permission filtering and parity with the built-in agent on identical scope. | active (code) |
| SCHEMA-42 | Deliver reviewable visual and engineering artifacts | After SCHEMA-18, SCHEMA-26 and SCHEMA-38 expose render, inspect and diff results for an explicit private revision. Bind page regions, finding IDs, schematic objects, list rows and print evidence. Test a rotated sheet, missing font, clipped text, stale image, changed pin and unchanged neighbour. Export bounded previews and a portable draft review bundle. Verify that no final issue, external transfer or hidden sheet disclosure occurs. | open (code) |
| SCHEMA-43 | Regenerate a project across module boundaries | Extend SCHEMA-14, SCHEMA-23, SCHEMA-37 and SCHEMA-39. Native script copies check the reviewed preview against the executed script and staged KXP. Track script keys, authored overrides, dependency digests, template versions and generated origins. Compute the three-way diff, publish recoverable draft revisions and support one reviewed apply, undo and redo. Exercise concurrent owners, duplicate requests, cancellation, deleted parts, no-op reruns and restart. Run [Studio contract tests](../reference/engineering-sdk.md#studio-extension-boundary) with two substitutes. Preserve unknown module data and reject partial publication across modules. | active (code) |

### Engineering inputs

Start from the [published sources](../reference/schema-norms.md#public-source-register) and original fixtures.
Run available cases immediately. Freeze an independent reference before scoring that case.
Collect only missing evidence. Company-specific inputs are optional for this baseline.

| Id | Work | Done when | Status |
|---|---|---|---|
| GEN-13 | Build the public catalogue and reference model | Use the five briefs, public data sheets and two isolated profiles. Hand-author a reference drawing and separate model with device roles, variants, ranges, ports and expected pin groups. Identify unknowns and pin source revisions before comparison. Reuse original template bindings. Keep future customer overlays optional. | open (data) |
| PLANT-D | Freeze independent pilot inputs | Reuse GEN-13 and the H01 replay. Add a conflicting source, protected hand edit, permitted scope and expected point and connection lists authored outside the generator. A second reviewer checks the baseline. Split evaluation families before retrieval. | open (data) |
| PLAN-D | Complete the school schedule and expected decisions | Extend the public R01 schedule and H01 group with 20 matched rooms, four imported rooms, an excluded cooling service, two source revisions and unresolved pump and valve choices. Record expected questions, quantities and blocked outputs independently. Keep unseen variants separate. | open (data) |
| NORM-1 | Confirm applicable editions for the declared scope | Start with the [edition register](../reference/schema-norms.md#edition-and-scope-register). Verify the applicable Swiss versions, amendments and contractual scope, including NIV, NIN, cabinet and machinery boundaries. Record access for each normative claim. Continue public checks independently of clause access. | open (data) |
| NORM-1a | Map verified clauses and distinguish Kloxy rules | Extend the [rule evidence](../reference/schema-norms.md#rule-evidence) with reviewed edition, exact clause reference, method, scope and severity for each claimed rule. Check DCC to ICC migration and existing designation profiles. Leave unavailable clauses unverified. Keep licensed text outside the repository. | open (data) |
| SCHEMA-D | Complete the independent reference set | Reuse GEN-13, PLAN-D, PLANT-D and DELIVERY-0. Freeze SDK inputs, query scopes, expected error codes, change sets and protected originals independently from scripts. Supply only missing authorised inputs, expected results, acceptance limits and independent variants for the [reference jobs](../reference/schematic-integration.md#reference-jobs). Pin versions, reviewers, critical faults, sample sizes and manual baselines before comparison. Keep private files out of the repository. | open (data) |
| SCHEMA-DATA | Freeze the required product and search set | Agent 2 derives the variant list from GEN-13 before scoring. Include a pump, valve and actuator, fans, dampers, sensors, room equipment, I/O and bus components across the five jobs. Cover every required role and interface, both wired and bus where specified, a near match and a missing option. Pin required order codes, revisions, sources, redistribution scope, approved mappings and expected results for exact, ambiguous and impossible queries. An independent reviewer validates each entry. Count legacy and unreviewed records separately. | open (data) |

### Automated verification

Run existing checks on the agreed data. Keep reference answers outside all generation paths.

| Id | Work | Done when | Status |
|---|---|---|---|
| DRAFT-V | Compare the integrated offline run with the baseline | After DRAFT-8, extend the [matched offline comparison](../benchmarks/2026-12-21_checked-draft.md) with the combined task. Preserve the build and input fingerprints, outcomes by case, missing evidence and resource deltas in the existing benchmark reports. Apply the [exit criteria](#release-decision). Reuse the run for diagnostics in PLAN-V and PLANT-V. Both still require independent engineering inputs. | done |
| EFF-4 | Check cache eviction and repeated undo | Run the [desktop replay](../reference/schematic-integration.md#office-measurements). On a single-sheet label edit verify unrelated revisions remain intact. Compare cold and evicted results and verify the starting state after 100 edits and undo. Use PERF-4 for CPU and memory ceilings. | open (check) |
| PLAN-V | Replay the planning pilot offline | With PLAN-D, run the [pilot](../reference/schematic-integration.md#school-and-heating-group-pilot) from empty and existing projects. Compare expected quantities, unanswered fields, questions, accepted changes and refusals. Use PLANT-V for the connected schematic, EFF and PERF for resource evidence. | open (check) |
| PLANT-V | Replay the integrated change without a provider | With PLANT-D, run the [shared scenario](../reference/schematic-integration.md) and the [plant pilot](../reference/schematic-integration.md#plant-pilot) on native and linked copies. All valid cases pass and all seeded faults block. Compare a cold rebuild, cancelled run, save, reopen, undo and repeat. Feed the same workload to EFF and PERF. | open (check) |
| GEN-7 | Verify one conventionally wired plant | With GEN-13, generate protection, switching, rails, I/O, cables, terminals, cross references and principle sheets from a fixed model. Compare origins, named endpoints, assignments and bytes on repeat. No new findings. | open (check) |
| GEN-10 | Compare the generated project with the reference | After GEN-7 generate the whole project from the model alone. Compare cabinet, network, plant sheets, states, terminal, cable, parts, point, EDE and bus exports with the frozen reference. Keep object IDs and unmatched endpoints for GEN-14. | open (check) |
| GEN-12 | Verify takeover against the independently entered model | After GEN-13 and bus recovery compare plants, aggregates, stations, points, channels and buses with the independently entered reference. Regenerate from a copy, list unmatched objects and compare differences for GEN-14. | open (check) |
| SCHEMA-SDK | Compare all supported callers and models offline | Agent 1 runs SCHEMA-22 through SCHEMA-24 and SCHEMA-36 after contract freeze. Each supported operation × caller has a positive example or a declared denial. Exercise invalid, stale, revoked, cancelled, repeated and oversized cases. Compare typed outcomes, revision, audit, rollback and resource ceilings. Replay every listed provider with fixed synthetic transcripts. Report any untested capability explicitly. | open (check) |
| SCHEMA-CLI | Verify the installed SDK on independent projects | After SCHEMA-45, SCHEMA-SDK and SCHEMA-D run the installed package on a clean machine without a checkout, provider or desktop process. Exercise all five CH families under both presets from blank, plus supported standalone and linked retrofit copies. Run valid, incomplete, conflict and changed-input cases. Compare reopened identities, paths, preserved edits, artifacts, losses, denial cases and exit codes. Verify the CLI results against independent answers and authorised editor parity. No skipped case or unsupported success. | open (check) |
| SCHEMA-CHECK | Compare content, drawings and desktop behaviour | Agent 1 runs SCHEMA-25 through SCHEMA-27 and SCHEMA-29 through SCHEMA-35 on SCHEMA-DATA and the [company profile](../reference/schema-norms.md#company-test-standard). Compare all five drawing pairs under both presets, every query, fault, allowed exception and change after reopen. Exercise the packaged UI and image fallback. Count a hidden skip, a wrong automatic match or a silent substitution as failure. Keep this result separate from live model scores. | open (check) |
| SCHEMA-V | Verify the integrated release candidate | After SCHEMA-28, SCHEMA-D, SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-CLI run the extended offline matrix, the [deep local verification](../guides/testing.md#verification) and the existing comparison stages on the release candidate. Reconcile report and source revisions. Every supported valid case passes and each seeded defect is detected for its intended reason. Keep failures and missing results visible. | open (check) |

### Manual acceptance

An authorised reviewer signs each result. Start with the baseline and references. SCHEMA-R comes last.

| Id | Work | Done when | Status |
|---|---|---|---|
| DELIVERY-0 | Review the public baseline with both profiles | Use disposable sample copies and the two public sheet presets. A planner records expected changes, protected edits and exceptions on the reference sheets. An independent reviewer repeats the baseline and records time, corrections and export differences. No affiliation with a customer is required. | open (review) |
| AI-10 | Review benchmark references | An independent engineer checks the expected result, seeded fault, valid counterpart and allowed questions per task, including the three-plant PDF case. Record reviewer and version before setting any review flag. | open (review) |
| INT-6b | Review the blind cases independently | An engineer reviews the starting files, expected endpoints, protected edits, questions and seeded faults for all three families. Freeze the reviewed versions and fingerprints before any provider comparison. | open (review) |
| PLAN-R | Have a planner validate the workflow | After PLAN-V a planner enters a partial brief, defers a choice, imports the room list and verifies the impact of a late change. Record wrong assumptions, repeated questions, time to first useful draft, correction minutes and time to acceptance against the same manual input. Share the report with PLANT-R. | open (review) |
| PLANT-R | Review the first delivered schematic independently | With PLANT-D and PLANT-V, have a planner review both views and the I/O list against the original sources. Record missed requirements, wrong assumptions, layout corrections and actual minutes before approval. Reuse GEN-14 and DELIVERY evidence where the revision and scope match. | open (review) |
| GEN-14 | Review expected wiring and project differences | An electrical planner compares GEN-7, GEN-10 and GEN-12 with independent reference drawings and published device data, including routes between plants, conductor pins and suitability for the specified scenario. Record discrepancies and send defects to implementation. Reserve physical verification for the actual installation. | open (review) |
| NORM-9 | Review the reference project and release findings | After NORM-1a an experienced electrical planner reviews the drawing, valid exceptions and false positives. Record object IDs, corrections and the clean rerun. Route confirmed rule defects to implementation with a failing example before sign-off. | open (review) |
| DELIVERY-2 | Run the profile pilot in the desktop app | After DELIVERY-0 the planner finds a rule and its source, previews exact objects, resolves a locked value, applies, undoes and reopens. Compare the drawing and settings with the approved baseline. | open (review) |
| DELIVERY-3 | Approve workshop output and MacSchema exchange | With an agreed rule set, confirm the faulty case blocks issue and the authorised exception is recorded. A panel builder compares lists, sheets and revision report. Reopen the native project and verify the exchange copy in MacSchema. Record losses. | open (review) |
| DELIVERY-4 | Review the public ventilation typical | With the L01 example and GEN-13, add a sensor, move a terminal and regenerate twice. Check both views, I/O, cables, terminals, the preserved hand edit and deliberate conflict. Repeat gives zero edits. Check the bus variant and workshop release. | open (review) |
| DELIVERY-6 | Verify target import and the as-built revision on a test system | After workshop and plant review, import EDE into an independent test target and trace the reference point through terminals, channel, BACnet, function description, display binding and test. Introduce a correction, retest and reopen both revisions. Identify simulated links. On-site commissioning requires separate field evidence for each actual deployment. | open (review) |
| DELIVERY-7 | Repeat setup with the second office profile | Use a fresh isolated configuration and compact preset. Time setup against the 15-minute limit. Reproduce the reference issue, interrupt a save and reconcile an offline change after reopen. Compare effort and corrections with DELIVERY-0. Report a profile comparison without claiming two real company deployments. | open (review) |
| SCHEMA-UI | Review desktop access and visual evidence independently | After SCHEMA-CHECK a planner and a second accessibility client repeat the tasks on a clean Windows profile. Compare keyboard and pointer work, accessible object identity, redacted crops, actual page and printed result. Check that a desktop agent can stop before acceptance, a changed project cancels pending work and no additional privileges are granted. Record the scope of OS-level access and residual risks. | open (review) |
| SCHEMA-CLI-R | Review one project transfer and the local permission boundary | After SCHEMA-CLI an independent planner reopens the H01 and L01 drafts in Studio. Trace the fault and compare original, generated and protected changes. Review refusal, normal approval, undo and recovery. A separate reviewer examines the installer, worker limits, local storage, permission revocation and original file integrity on a restricted Windows account. Retain findings and reviewed scope. | open (review) |
| SCHEMA-R | Decide schematic release against all evidence | After SCHEMA-V, SCHEMA-L, SCHEMA-AGENT, SCHEMA-CLI-L and SCHEMA-CLI-P reconcile all rows in the [release decision](#release-decision). A planner and the relevant trade reviewers inspect outstanding differences, verify corrections and record the signed scope against the exact candidate. Any missing mandatory evidence or unresolved blocker keeps this row open. | open (review) |

### Live model evaluation

Prepare paired runs and exercise offline references now. For live runs use authorised providers and
reviewed tasks. No company account is required. Keep public development runs, independent blind
comparisons and real field evidence distinct. No subscription automation.

| Id | Work | Done when | Status |
|---|---|---|---|
| AI-10a | Repeat the reviewed baseline and candidate | After AI-10, use matching fixture fingerprints, provider and model with at least two runs per task on each build. Report completions, false accepts and blocks, unnecessary questions, rounds, tool errors, cached and uncached tokens, latency and cost per verified result. Allow zero accepted seeded faults. Reuse the same capture runs for GEN-11. | open (live) |
| GEN-11 | Measure document capture on the three-plant PDF task | Reuse AI-10a. The model extracts the rated power from the attached data sheet, captures exactly three plants and generates their sheets in fewer than ten tool calls. Reopen and compare actual values and origins. Report wrong values and missing sources. | open (live) |
| INT-6 | Compare reviewed blind tasks by family | After INT-6b, run the [paired protocol](#measures) on the blind cases. Publish sample sizes, regressions, verified completions, false accepts and blocks, questions, edits after review, latency, calls, tokens and cost per verified completion. Keep failed runs in the totals. | open (live) |
| PLANT-L | Compare unseen projects with the baseline | After PLANT-V and independent review of the hidden references, reuse AI-10a and INT-6 where comparable. Run only on explicit request. Report results by family with paired trials, review effort and exceptions. A missing review stays unverified. | open (live) |
| SCHEMA-AGENT | Measure products, images and desktop use | After SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-UI use approved models on synthetic copies. Compare structured tools, tools with permitted page crops and an external desktop agent on matched tasks. Include uncertain products, one hidden visual fault and a changed selection. Stop the external agent at the review boundary. Measure correct choices, abstentions, errors, time, calls, bytes, cost and planner intervention by path. No accepted critical faults. Run only with explicit authorisation. | open (live) |
| SCHEMA-CLI-L | Measure an external coding agent from brief to editable project | After SCHEMA-CLI-R and SCHEMA-V use an explicitly authorised coding agent with only the installed SDK, requested brief and approved inputs. The agent writes and repairs its own scripts. Exclude solution scripts, UI automation, repository access and hidden answers. Apply the [paired targets](#measures) to this path separately. Compare first proposals, verified completion, false approvals, questions, retries, commands, tokens, context bytes, elapsed time and cost against the same model with built-in tools where available. Record unsupported comparisons. | open (live) |
| SCHEMA-L | Measure first drafts on additional unseen families | After SCHEMA-V and independent reference review, reuse the [paired protocol](#measures) and prior authorised results where identical. Run only missing comparisons with explicit authorisation and eligible providers. Report per-family evidence for new work and retrofit separately. No automated subscription trials. | open (live) |

### Release measurements

Use the same builds and inputs for the [office measurements](../reference/schematic-integration.md#office-measurements).

| Id | Work | Done when | Status |
|---|---|---|---|
| PERF-1 | Profile the full app and establish the baseline | Record CPU model, cores, RAM, graphics, power mode, build and fixture. Measure at least three quiet runs of cold and warm open, idle, pan, edit, undo, agent replay, cancellation and save. Report median, tail latency with sample count, CPU seconds, peak private memory, bytes read and written and any available GPU or energy counters. Mark unavailable counters. | open (hardware) |
| PERF-2 | Measure idle CPU and repeated open and close | During 60 seconds after settling, a stationary view without active jobs has no repeating render or model rebuild and averages below 1% total machine CPU for the app tree on the reference profile. After ten open and close cycles, worker and cache counts return to their expected bounds. | open (hardware) |
| PERF-3 | Measure the offline agent burst | During a scripted burst of 100 edits with an agent replay, report queue high-water mark, stale jobs dropped and input latency. The queue stays within its declared limit. A cancelled or old job publishes nothing. Save, undo and accepted edits are never dropped. | open (hardware) |
| PERF-4 | Compare memory and CPU with fixed ceilings | Set explicit per-fixture memory and CPU-time ceilings from PERF-1 before evaluating the candidate. Show before and after for the same build profile and data. Editing a label on one sheet leaves unrelated sheet revisions intact. Eviction and a cold rebuild preserve results. A loop of 100 repeated edits and undo stays within the agreed ceiling. | open (hardware) |
| PERF-5 | Compare KXS and linked EWF with and without an agent | Attach the rebuild and queue overflow negative controls. Publish paired native KXS and linked EWF results for the same work, with and without an offline agent. Verify the existing TEMPO latency budgets, report remaining misses and separate initial conversion from everyday work. | open (hardware) |
| PERF-6 | Verify open, save, lists and kit placement on large projects | Report cold and warm time to usable input (under 1 s), responsiveness during save, changed-sheet counts for lists and EWF, kit placement (under 100 ms on the reference) and follow-up against TEMPO targets. | open (hardware) |
| SCHEMA-CLI-P | Measure the whole coding workflow on office hardware | After PERF-1 and SCHEMA-CLI measure cold start, warm inspect, strict checking, batch generation, render, cancellation, resume and repeat on the same machine. Include all child processes, CPU time, peak memory and I/O. Freeze numeric budgets before the candidate run using PERF-4. Require bounded reads on 500 sheets, zero unaffected sheet rewrites and no retained workers. Enforce the [batch and incremental budgets](../reference/engineering-sdk.md#efficiency-acceptance) against per-object calls and a cold rebuild. | open (hardware) |

### Deferred

<details>
<summary>MCP is on hold. Resume only by explicit decision.</summary>

Use the [local server contract](../reference/mcp-contract.md) if work resumes. No client trials,
installation or subscription integration are part of the current schematic release.

| Id | Work | Done when | Status |
|---|---|---|---|
| MCP-1 | Define the external contract and threat tests | Freeze the v1 [tool catalogue](../reference/mcp-contract.md#tool-catalogue), effects, input and output schemas, policy matrix, failure codes and fixtures. Classify every exposed field. A new internal tool, argument or result field cannot become public implicitly. Add a test that fails on unreviewed schema expansion. | idea (code) |
| MCP-2 | Build the local stdio server | After MCP-1 add the standalone `kloxy-mcp.exe`, register its layer and pin reviewed SDK features. Verify `tools/list` and `tools/call` with an independent MCP client and no LLM. Exercise supported MCP lifecycles, list and call, structured results, protocol errors, cancellation, EOF and restart through a real child process with a fake desktop. Test oversized, nested and malformed input before dispatch. No TCP listener, project reader or model client. | idea (code) |
| MCP-3 | Authenticate the connection to the desktop | After MCP-1 implement the [private desktop channel](../reference/mcp-contract.md#private-desktop-channel) and connect MCP-2. Test local logon isolation, false peers, concurrent windows, a second connection, a replayed pairing, revoked access, app restart and version mismatch. No project metadata before approval. | idea (code) |
| MCP-4 | Add local consent and enforce scope | After MCP-3 add the desktop access panel, explicit project and object selection, data preview, read and proposal permissions, expiry, pause and disconnect. Intersect policy with existing [rights](../../kloxy/crates/kxcore/src/ai/rights.rs) on every request. Test scope changes during a queued call, a switch of project and a revoked team role. Never follow the foreground window. | idea (code) |
| MCP-5 | Limit disclosure and record access | After MCP-1 implement allowed output fields, source labels, per-grant handles, redacted errors, safe pagination and local audit retention. Join MCP-4 before real reads. Test forbidden values in nested rows, neighbouring sheets, tool errors, logs, cursors, diagnostics and oversized replies. A malicious document cannot grant rights. | idea (code) |
| MCP-6 | Explain the selected equipment and open decisions | After MCP-4 and MCP-5 expose context and trace using PLAN and PLANT. Trace H01 from either view to the signal and distinguish command from feedback. Show one grouped question for the unresolved signal, keep unknowns open and explain ambiguous matches. Verify an empty project, a standalone drawing, two same-code plants, renamed points and a changed page during pagination. | idea (code) |
| MCP-7 | Compare assemblies and preview a planning change | After MCP-6 and DRAFT-3 expose alternatives and impact. Compare wired and bus choices with actual constraints. Reject the incompatible copy. Report 23 affected classrooms and the protected exception. The pure read path leaves project bytes, revisions, history and proposal state unchanged. Never grant draw access for a mixed internal tool. | idea (code) |
| MCP-8 | Isolate proposed changes from live documents | After MCP-1 build the [isolated proposal path](../reference/mcp-contract.md#proposal-lifecycle) with the existing operations and a private snapshot. Instrument every write sink. Exercise a KXP change that would normally persist immediately, an unsaved drawing, linked EWF, scripts and save triggers. Prove no original file, live state or external effect changes before acceptance, including on failure, cancellation or a crash. | idea (code) |
| MCP-9 | Accept incomplete facts for planner review | After MCP-6, MCP-8 and DRAFT-2 enable planning proposals. Keep citations, contradictory readings and unknowns across the preview. A planner in Kloxy can accept selected inputs, defer or reject. Link the approved requirements to the task. A follow-up answer from chat cannot self-confirm or replace a protected requirement. | idea (code) |
| MCP-10 | Generate a checked draft from approved choices | After MCP-7, MCP-9 and DRAFT-4 and DRAFT-5 expose generation and verification. Use the approved scope and source revision even when the client omits a requirement. Explain affected and skipped work, actual pin paths, medium, channel, layout and missing checks. Compare with the built-in result on identical inputs. | idea (code) |
| MCP-11 | Repair only supported findings | After MCP-10 and DRAFT-6 and DRAFT-7 use a host-issued finding ID for the approved bus, unique feedback endpoint or label repair. Recheck neighbours, original requirements and rendered output. Stop on ambiguity, protected edits, repeated failures and exhausted budgets. Reject arbitrary object replacements and raw coordinates. | idea (code) |
| MCP-12 | Apply an approved revision once from the desktop | Build the shared review step after MCP-8 for MCP-9 inputs, then integrate MCP-10 drafts. Show the local diff, sources, unresolved checks and destination. Recheck rights, dependencies and gate on the single writer. Verify idempotency, concurrent user edits, a lost response, a declined draft, one local undo and redo, save and reopen, recovery after partial failure and EWF loss reporting. No MCP call can accept, force, save or export. | idea (code) |
| MCP-13 | Package and configure the supported clients | After MCP-2 through MCP-6 build the signed distribution path, client-specific setup previews, external account checklist and a provider-free [connection test](../reference/mcp-contract.md#example-requests). Verify a real scoped read and denial after disconnect. Handle paths with spaces, disallowed clients, wrong account, quota, upgrade, rollback and removal without touching unrelated settings. Verify that connecting never selects a Kloxy provider. | idea (code) |
| MCP-14 | Bound resource use and cancellation | After MCP-2 and MCP-6 enforce the [limits](../reference/mcp-contract.md#limits-and-measurement). Add cold and warm read, interrupted generation, ten reconnects and concurrent edit replays to EFF. Assert bounded queues, complete cleanup, stale-result suppression and cold parity. Include the bridge process in resource totals. | idea (code) |
| MCP-15 | Automate security and engineering regression cases | Extend the actual subprocess and desktop tests from MCP-2 onward. Complete after MCP-11 through MCP-14 and DRAFT-8. Run the [acceptance matrix](../reference/mcp-contract.md#acceptance-matrix) through the packaged entry points with synthetic data and no provider. Fail on hidden fallback, over-disclosure, direct mutation or any seeded fault passing as verified. | idea (code) |
| MCP-V | Run the offline release comparison | After the corresponding MCP-15 cases compare the candidate with the same DRAFT-V inputs, release builds and both storage modes. Record protocol and client versions, failures, requests, bytes, cancellation and regressions. Reuse EFF and PERF for office hardware. Keep unavailable evidence explicit. | idea (check) |
| MCP-P | Establish permitted use for each client | Before any real account trial, publishing setup instructions or enabling a client profile, verify current official MCP support, account and plan entitlement, business use, distribution terms, organisation policy and permission to disclose the selected data. Record the evidence and allowed scope under [permitted use](../reference/mcp-contract.md#permitted-use). Missing or changed permission keeps the affected route disabled. Repeat before release. | idea (review) |
| MCP-R | Review the security and installation boundary | Independently review the threat cases, signed package, pairing, disclosure, logs, deletion, upgrade and revocation on a clean restricted Windows account. Repeat for each supported client and capability before enabling it for pilots. Document residual risks and the organisation's approved data classes. | idea (review) |
| MCP-L | Verify subscription operation and useful results | After MCP-P and the relevant MCP-V and MCP-R checks, have the user explicitly initiate an interactive trial in each permitted client with an eligible account, synthetic H01 and no Kloxy provider. Verify billing mode at the client, no automatic API fallback by Kloxy, first draft, repairs and limit handling. Keep automated provider benchmarks separate. Use PLANT-L and INT-6 only under independently authorised evaluation terms. Record unknown spend as unknown. | idea (live) |

</details>

<details>
<summary>Studio follows schematic acceptance.</summary>

Select one controller target from a real pilot before promising compatibility. Split implementation,
verification and field acceptance when scheduled. See the [Studio design](../reference/studio.md).

| Id | Work | Done when | Status |
|---|---|---|---|
| STUDIO-1 | Translate reviewed intent into executable functions | Extend the existing [typed plant functions](../../kloxy/crates/kxproject/src/functions.rs) with a versioned, target-independent representation of inputs, units, operating modes, transitions, priorities, timers, reset behaviour and command versus measured feedback. Show the original requirement and proposed behaviour together. A virtual clock reproduces independent normal, late, missing, invalid and restart traces. Unsupported clauses stay visible. | idea |
| STUDIO-2 | Generate and check one controller target | After STUDIO-1, map a supported subset through the [controller adapter](../reference/studio.md#polymorphism-at-a-real-boundary). Pin toolchain and libraries, preserve authored extensions and map diagnostics back to project IDs. Demonstrate import, compilation and matching observed traces on the selected target. Refuse unsupported semantics explicitly. | idea |
| STUDIO-3 | Generate a web HMI from typed bindings | After STUDIO-1, extend [GA bindings](../../kloxy/crates/kxcore/src/docs/ga.rs) into typed reads and permitted commands. Generate editable equipment views, units, feedback and alarms. Reuse the reference traces. Expose stale or invalid readings, preserve layout on regeneration and reject unauthorised commands at the service. | idea |
| STUDIO-4 | Verify the complete plant workflow | After STUDIO-2 and STUDIO-3, pair controller, process simulation, HMI and commissioning evidence by revision. Run the [end-to-end example](../reference/studio.md#first-end-to-end-example). Test a delay-only change, signal failure, recovery and rollback of local edits. Keep simulation separate from live connections, deployment permission and field sign-off. | idea |

</details>

## Verification handoff

The [public development matrix](../../kloxy/crates/kxcore/tests/it/listen/reference_jobs.json)
pins five families, four scenarios, three storage contexts and two clients. Its
[coverage check](../../kloxy/crates/kxcore/tests/it/listen/reference_jobs.rs) checks the 120
identities before replay. Only a completed replay counts towards acceptance. Keep independent
and blind inputs outside these public fixtures.

Use [process branches](../../kloxy/crates/kxsdk/src/principle/graph/branches.rs) with
`Document::process_network`. Port identity includes the sheet. Supply observed directed
equipment passages and continuation pairs from the reviewed interfaces separately from expected
steps. Replace an edited sheet and rebind affected observations. Without flow evidence or a
known passage the result stays unresolved. A sensor tap checks membership of the specified net.

The [H01 runs](../../kloxy/crates/kxcore/tests/it/listen/feedback.rs) compare the failed proposal,
repair, saved evidence and cold read. The [workshop checks](../../kloxy/crates/kxcore/tests/it/projekt/gates.rs)
cover altered packages, missing and extra outputs, explicit fallback and a recorded exception.
File integrity alone cannot establish independent engineering correctness.

The form check shows current-sheet print warnings. The workshop manifest includes them for
every issued page. The [PDF test](../../kloxy/crates/kxprint/src/pdf.rs) inspects the emitted
page operators for a rotated reference. Typeface metrics are estimates and visual approval
on the target printer remains separate.

The [physical path check](../../kloxy/crates/kxcore/src/ai/evidence/path.rs) reads named pins
from the reopened project. The [two-sheet replay](../../kloxy/crates/kxcore/src/draw/insert/routes.rs)
checks repeated local tags and reciprocal references. The H01 binding also checks the
station and slot while holding module and channel text constant. The H01 comparison emits a single
KLOXY_H01 JSON record with --nocapture and reads the build identifier from
KLOXY_CANDIDATE. Version 6 binds the SVG and PDF evidence to each review and includes [four list previews for each training copy](../../kloxy/crates/kxcore/tests/it/listen/feedback/training.rs),
checks revisions, row counts and CSV contents, keeps the four development runs and adds separate
[checks on both reopened training drawings](../../kloxy/crates/kxcore/tests/it/listen/feedback/views.rs).
The feedback path uses AS1, slot 1 and E0. The checks retain a manual terminal move and inject a
command bridge and missing pin. The list records are previews. No workshop issue is implied.

Repair can insert an explicitly requested, unambiguous symbol at its approved position
or reposition an unwired group. An article correction requires the reviewed type and
the matching equipment, plant and script in the current generation. A cross-sheet correction
can move only the local endpoint of a proposed wire to an unoccupied pin. The [rated pump replay](../../kloxy/crates/kxcore/tests/it/listen/engineering_sheets.rs)
compares the restored article with a clean generation and rejects a manual change. The two-sheet
case saves the corrected conductor and verifies the remote sheet on reopen. The combined
desktop workflow remains a separate acceptance step.
The [registry replay](../../kloxy/crates/kxadapter/tests/it/adapter/registry.rs) round-trips a sheet
renumbering through both adapters and checks the original bytes. Imports stage a complete native
folder before publication. The workshop manifest records the plant scope from format 3. Older
packages remain readable but cannot qualify as verified recovery candidates.

The remaining comparisons require the approved NORM profile and the independent project model.
The H01 record includes input digests, tool sizes, observed sheet reads and the development
identities still unexecuted. Keep the complete release decision open until the five editable
drawings and independent expectations have run through the desktop and agent workflows.

## Catalogue and planning handoff

The [catalogue interface](../../kloxy/crates/kxcatalog/src/equipment.rs) belongs to a plant type's
aggregate. The catalogue editor accepts the interface as JSON and checks it before saving. Leave
it absent for legacy records. A released type, article and typical must resolve at their stated
versions. The project stores the reviewed mapping. A replacement requires review before reuse.
Use the [planning tests](../../kloxy/crates/kxproject/tests/it/project/planning.rs) for a complete
synthetic fan example, version change and repeat promotion. For equipment import, use Pumpe,
Ventil, Ventilator, Klappe, Fühler or Raumgerät. Sensor remains a room property. Power without
a suffix means kW. Explicit W and kW stay with their citations.

The planning panel offers read-only comparisons. The agent can send the same JSON envelope
with `kind` and `data` in the planning tool's `study` string. Supply reviewed inputs on each call.
Review names and source references are declarations supplied by the planner. They do not
authenticate a reviewer. These reports do not commit orders or replace project records.

- [Room profiles](../../kloxy/crates/kxproject/src/planning/rooms.rs) specify equipment quantities,
  point counts, optional minutes and costs in cents per group. Compare one group per assigned
  room with one per unambiguous zone. The school fixture has 24 assigned rooms, one exception,
  23 cooled rooms and 69 individual points at three per group. In one shared zone the same
  profile gives three points. With five minutes per group the difference is minus 110 minutes.
  Prices remain unknown. These numbers are fixture assumptions.
- [Selections](../../kloxy/crates/kxproject/src/planning/selection.rs) use confirmed project power
  and reviewed numeric inputs with explicit units. Each matching row must cover the full input
  set. Both bounds are inclusive. Overlaps require resolution. Pump inputs include flow and
  head, valves need flow and pressure_drop, electrical choices require voltage, and cable
  additionally requires current and length. Compare against generated articles where available.
- [Station profiles](../../kloxy/crates/kxplc/src/capacity.rs) specify installed totals, reserves,
  channel costs, candidate cards by slot and bus nodes by device. Card inputs are article,
  width_mm and supply_ma. Nodes also require address and terminals. The report compares added
  parts and remaining demand for the same candidate station with wired and bus connections.
- [Functional clauses](../../kloxy/crates/kxproject/src/feedback.rs) link source text to project
  signals. A commissioning definition covers the referenced signals and delay. A changed
  definition needs a fresh test. Text and linked signals cannot prove controller behaviour.

## Release calculation

Freeze the supported tasks, model and client profiles, product manifest, rule scope and budgets
before running the candidate. Use an evidence key comprising build, input and expectation digests,
company and catalogue versions, family, variant, storage, caller and attempt. Record the initial
candidate, first displayed proposal, repairs, accepted issue and cold reopen separately. Store
links to observations, deviations, reviewer and measured costs. Keep private material local.

- For each row, report passed / required cases and the missing, failed and stale evidence IDs.
  A row reaches 100% only if its implementation is done, every required deterministic case passes,
  applicable reviews are signed and its predeclared measured targets pass. Empty sets and pending
  approvals remain open. A waiver, duplicate or skipped run earns no pass.
- Overall coverage is accepted rows / 27. Show the numerator and denominator without rounding
  up. All evidence stages also gate final SCHEMA-R, including cross-cutting checks. A failed
  critical case blocks release even if the average improves. A scope change requires review,
  a new baseline and an explicit comparison with the old denominator.
- The [development matrix](#verification-handoff) has 120 identities. The CH suite adds five
  pairs under two sheet configurations. Report these sets separately. A configuration repeat,
  public example, scripted replay or simulated provider never adds a blind task.
- Report the absolute catalogue size, verified variants and missing interfaces separately.
  Complete coverage of the frozen Swiss jobs makes no claim about a manufacturer's entire range.
  Keep the larger 500–1,000 product expansion visible as a separate breadth target. Do not
  prefill it with legacy imports or require it to start verification.

## Measures

- Start the clock at the supplied brief. Stop at independent engineering acceptance. Report elapsed time,
  active review and correction minutes, user interventions, clarification waits, retries, calls, model usage,
  cost per accepted job and desktop resource use separately. Include catalogue preparation for a new family.
- First-pass success means the first proposal shown to the planner needs no substantive correction. Count
  feasible refusals, unresolved feasible tasks and timeouts as misses. Track agent repairs before display
  separately. Report necessary questions and false blocks alongside accepted faults and missing evidence.
- Compare with the same inputs, company standard, reusable parts, model and hardware. Report sample sizes,
  medians, tails and regressions by family. Exclude development examples and near copies from blind inputs.
  Review a matched manual baseline before making productivity or competitor claims.
- For this iteration test at least 20 distinct feasible repeat jobs and 20 distinct feasible unfamiliar
  jobs, balanced over the five families, plus incomplete, conflicting and seeded fault cases. Freeze
  the split and the [reference answers](../reference/schema-norms.md#reproducible-evaluation) before the run.
  Report task and attempt counts plus uncertainty. Repeated attempts are correlated.
- Target at least 95% first-pass on repeat attempts and 90% on feasible unfamiliar attempts on the
  declared primary workflow. Require a median time to independent acceptance of at most 30 minutes
  for repeat attempts, assigning uncompleted attempts infinite time. Require zero accepted seeded
  critical faults on every path. Publish raw rates even when all release criteria are met. Preserve
  [interaction budgets](../archive/tempo.md) and use [release measurements](#release-measurements)
  for hardware acceptance. Apply the paired comparison below as an additional condition.

For the coding path, capture the script and the first draft before correction, the first displayed
result and the accepted result. Count failed script runs and time spent authoring, running and
reviewing. Include at least one feasible verified completion in every family. Measure calls to the
runner separately from the number of engineering operations inside a batch. An offline script replay
cannot substitute for a coding agent authoring that script. A baseline without a CLI has no CLI
rate. Report it as unavailable and use the matched built-in route as a separate comparison.

Use the [blind evaluation protocol](../benchmarks/2026-12-18_int-offline.md#live-acceptance).
Before comparing builds, separate blind families and near copies from development and retrieval.
Use at least two runs per task and build with the same model, inputs and permitted answers.
Require zero accepted seeded faults, at least one verified feasible completion per family and
no drop in the overall verified completion rate against the paired baseline. Keep unavailable
results explicit. Report results for each family separately.

## Release decision

Report the public engineering baseline separately from a client installation. A company pilot
is optional for the product comparison. Source checks, offline regressions, hardware measurements
and authorised model trials can use the public baseline. A named customer, physical field or
commissioning claim needs evidence from that installation and its responsible reviewers.

Require all 27 [release rows](#release-table) to pass. Close the schematic scope only when both implementation sections and every required evidence row
except SCHEMA-R itself are accepted for the same candidate. SCHEMA-R is the final independent decision.
Keep editor, desktop agent, coding agent and built-in tool results separate. A successful offline run establishes only the
tested operations. Record live evaluation, workshop review and actual field checks separately.

- Every supported valid case passes after reopen. Each seeded fault fails for its intended reason.
  No protected edit is lost. Repeating the request adds nothing. Exchange losses are reported.
- Check the workshop package in MacSchema, the corrected test revision and both office profiles.
  Include rule coverage, resource measurements and first-pass results against the agreed targets.
- Identify the build, fixture, catalogue, rule and profile revisions, expected and actual outcomes,
  reviewer and limitations. Reuse matching evidence. Rerun affected checks after a change.
- Give a new implementation gap its own row and failing case. Keep the original check open until
  verified. A skipped case, a forced approval or a missing result cannot count as a pass.
