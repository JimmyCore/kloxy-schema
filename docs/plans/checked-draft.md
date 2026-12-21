---
id: DRAFT
title: Deliver a checked first schematic draft through the desktop and agent tools
status: active
---

## Goal

A planner asks for run feedback on pump PU001 in heating group H01. The agent finds the right pump,
clarifies a conflicting signal once, proposes a compatible solution and shows why the result meets
the approved brief. The terminal moved by hand stays put. The planner can inspect the first draft,
accept or discard it, reopen the drawing and repeat the request without another edit.

## Scope

Use the [school and heating group](preplanning.md#school-and-heating-group-pilot) and the
[shared retrofit](../reference/schematic-integration.md#shared-acceptance-scenario) as two starts for
the same task. [PLAN-9 and PLAN-10](preplanning.md#stages) own impact, readiness and the transfer of
approved planning facts to generation. DRAFT connects those results and the
[PLANT operations](plant-reasoning.md#developer-interface) to the normal desktop and agent workflow.
Reuse the existing project, task, generator, proposal and adapter boundaries.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| DRAFT-1 | Capture the first draft and a reproducible baseline | Extend the [offline agent tests](../../kloxy/crates/kxcore/tests/it/ki/messlatte.rs) and [effort report](../../kloxy/crates/kxagents/src/effort.rs). Pin the starting build, inputs, scripted replies, permitted scope and independent expected endpoints before changing behaviour. Capture the first submission, pre-display repairs and first displayed proposal at the actual task events. Record an independent review only when supplied. Keep refusals, timeouts and unavailable readings. Tests catch a hidden retry, a skipped task and a missing review counted as success. | done |
| DRAFT-2 | Connect planner approval to the actual drawing task | After PLAN-9 and PLAN-10, use the existing handoff from the desktop for new work and an existing drawing. Show sources, scope, blockers and protected edits. The authorised host retains [reviewed requirements](../../kloxy/crates/kxcore/src/ai/requirements.rs) before generation. Omit the agent's optional expectations, resume the task and still reject an omitted link. Changed evidence requires renewed review. A document or agent cannot approve its own facts. Preserve standalone placement tasks. | done |
| DRAFT-3 | Find compatible examples from the current project and company | Extend [assembly selection](../../kloxy/crates/kxcore/src/ai/assemblies.rs) through the existing comparable query. Derive candidates, interfaces, permissions and affected objects in the host. Return scoped IDs, source revisions, reasons and missing choices. Test a lookalike command output, a valid feedback input, a bus alternative, a protected edit and no match. Exclude unrelated clients and blind fixtures. Compare a paged read and a cold rebuild on the 500-sheet fixture. | done |
| DRAFT-4 | Use the selected variant in generation | After DRAFT-2 and DRAFT-3, show wired and bus alternatives with actual point, channel, sheet and manual edit impacts. Carry the chosen source and revision through [GEN preview](../../kloxy/crates/kxcore/src/ai/tools/engineering.rs) and apply. Reject a stale or substituted choice. Resolve the single contradictory signal once, resume without asking again and leave unrelated open work untouched. Explain unsupported variants before any edit. | done |
| DRAFT-5 | Show the evidence behind each proposal finding | Extend the [proposal checks](../../kloxy/crates/kxcore/src/ai/proposal.rs) so the planner and agent can trace a finding to its source, object IDs, expected and observed values and permitted next action. Distinguish failed, verified and unverified obligations. Test a swapped return with equal counts, wrong hydraulic branch, missing point, covered reference and missing render data. A manual override remains visible and cannot count as verified success. | done |
| DRAFT-6 | Correct one unambiguous feedback connection | After DRAFT-2 and DRAFT-5, expose the [existing bus repair](../../kloxy/crates/kxcore/src/ai/repair.rs) and support one wrong signal endpoint in the proposed wiring. Require a unique authorised destination from the approved requirement. Verify actual pin continuity, channel and neighbours after correction. A second possible endpoint, changed permission, protected wire or repeated failure stops the repair. Test discard, undo and a no-op retry. | done |
| DRAFT-7 | Correct a covered reference without changing connectivity | After DRAFT-5 and the DRAFT-6 interface, use [rendered evidence](../../kloxy/crates/kxcore/src/ai/readability.rs) to reposition one generated label within the proposal. Cover rotated and crowded examples. Verify the new rendering, unchanged nets, manual coordinates and neighbouring labels. If no position is safe or render data is missing, report the object for review. Use the same per-task repair budget and stop on a repeated finding. | done |
| DRAFT-8 | Join the drawing and persistence cases in one H01 replay | Extend the [school and retrofit runs](../../kloxy/crates/kxcore/tests/it/listen/engineering_sheets.rs) for both starts on native KXS and linked EWF copies. Drive approval via the desktop command and the agent via registered tools. Exercise the [acceptance cases](#acceptance-cases), including interrupted work, save, reopen and a repeat. Fail the test if a helper supplies the reviewed intent, candidate list, repair or passing verdict in place of the production path. | active (code) |
| DRAFT-V | Compare the integrated offline run with the baseline | After DRAFT-8, extend the [matched offline comparison](../benchmarks/2026-12-21_checked-draft.md) with the combined task. Preserve the build and input fingerprints, outcomes by case, missing evidence and resource deltas in the existing benchmark reports. Apply the [exit criteria](#exit-criteria). Reuse the run for diagnostics in PLAN-V and PLANT-V. Both still require independent engineering inputs. | open (check) |

## Handoff for parallel work

| Owner | Start now | Join next |
|---|---|---|
| Planning and desktop | Finish PLAN-9 and PLAN-10 in their existing workstream. Prepare the two desktop entry cases. | DRAFT-2 owns the review command and task handoff. Pass its scope and revisions to DRAFT-4. |
| Selection and generation | DRAFT-3 can use the existing H01 trace and company fixtures. Own the comparable query. | DRAFT-4 owns variant selection and generation after the PLAN handoff. Then prepare DRAFT-7 against the shared repair interface. |
| Verification and replay | Start DRAFT-1 and pin the baseline first. DRAFT-5 can use isolated fault cases. | Own proposal checks and the DRAFT-6 repair path. Publish the shared interface before DRAFT-7. Coordinate DRAFT-8 and DRAFT-V with the other owners. |

Use the main revision before the first DRAFT feature merge as the common baseline. Replay older
builds through their supported entry points and mark absent capabilities explicitly. Share the fixture identity,
source references, protected IDs and expected failure reasons. Keep expected answers outside the model
request. Sequence changes to the tool registry and generated declarations with their owning operation.
One coordinator updates this plan and regenerates the [index](../STATUS.md#implementation).

## Acceptance cases

- **New work.** Start with 24 classrooms and one cooling exclusion. A change affects 23. A conflicting
  pump signal holds the dependent work. After clarification, trace the observed feedback separately from
  the command through the principle view, actual electrical endpoints and point assignment.
- **Existing drawing.** Distinguish two similar pumps by scoped identity. Keep the moved terminal and
  an unrelated label edit. A concurrent channel change invalidates the proposal. Cancel and retry from
  current evidence. Preserve the hydraulic path. Report any missing alarm delay as unresolved.
- **Faults.** Inject each defect independently alongside a valid counterpart. Inspect the first result
  before repairing it. Check the original obligations again afterwards. Keep repairs within the proposal and authorised scope.
  An ambiguous fault must stay visible. Prove that replaying an accepted result yields zero additional changes.
- **Persistence.** Verify one local undo and redo, discard and recovery after interruption. Check linked
  write-back on private copies, untouched sheets, external conflicts and explicit EWF losses. Keep native
  requirements in Kloxy. Never count an unsupported export or a deferred field check as verified.

## Exit criteria

All supported valid cases pass after reopen. Every seeded fault is detected for its intended reason.
Zero faulty proposals pass as verified. No protected edits change. Report first-pass misses even when
a repair succeeds. Compare tool calls, bytes sent, sheets read, retries and correction effort where
available. Use [EFF](desktop-efficiency.md) and [PERF](performance-acceptance.md) for resource limits.

The [PLANT targets](plant-reasoning.md#measures) require independent review and authorised live trials.
Keep reference data, manual sign-off and provider runs under PLAN-D, PLANT-D, GEN-13, PLAN-R, PLANT-R,
AI-10, INT-6b, AI-10a, INT-6 and PLANT-L. The synthetic run needs no provider. Broader rewiring,
equipment substitution, model training and [Studio](studio.md) stay outside this iteration.
