---
id: PLANT
title: From plant requirements to independently checked schematics
status: active
---

## Goal

A planner describes a change once. Kloxy identifies the equipment, reconciles the process and electrical
views, asks about unresolved choices and produces a verifiable proposal. Minimise the time from the
original request to a drawing the planner can use, including review and rework.

## Scope

Extend [GEN](generation.md), [AI](ai-engineering.md) and [INT](schematic-intelligence.md#handoff-for-parallel-work)
through the [plant context](../reference/plant-context.md). Keep their existing stages and evidence.
[Finish schematics first](../decisions/2026-12-18-schematics-first.md). Stay in the current workspace,
use the existing generator and keep EWF behind the adapter. No new project format or controller runtime.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| PLANT-1 | Establish a test that detects the wrong circuit | Extend the existing [chain benchmark](../../kloxy/crates/kxcore/examples/messlatte/aufgaben.rs). Require the specified device roles and actual path through all required contacts to the intended coil. Reject a bypass, wrong destination or missing role with identical counts and layout. Keep a passing counterpart and version the changed protocol. | done |
| PLANT-2 | Trace one equipment instance across disciplines | Join existing principle ports and media, electrical endpoints, equipment, points and I/O by scoped ID. Follow H01 in both directions. Test two same-code plants, a renamed point, several appearances, an unbound port and a missing external sheet. Return candidates or gaps instead of guessing. | done |
| PLANT-3 | Supply a compact JSON context on demand | After PLANT-2 extend typed read results with a versioned projection, revision-bound continuation and evidence locations. Test schema, permissions, changed sources, resume, explicit truncation and a cold rebuild. On the 500-sheet fixture, report sheets read and outgoing bytes for initial and incremental reads. Reuse the index for a single pump. Required facts must survive context limits. | done |
| PLANT-4 | Freeze independently sourced requirements before drawing | Map the request, source clauses, company rules and protected hand edits to obligations before GEN preview. Require coverage or an explicit unresolved item. Test that dropping an expected link from the tool call, supplying a conflicting source or editing a referenced fact cannot silently clear a requirement. Preserve explicit placement-only tasks. | done |
| PLANT-5 | Represent one function with multiple typed point roles | After PLANT-2 and PLANT-4 extend the existing plant function for command, observed feedback and missing-feedback indication. Include the source, timing units, condition and unresolved choices. Validate compatible points, rename, copy, undo, save and reopen. A legacy text-only description stays editable. | done |
| PLANT-6 | Verify generated drawings against the original intent | After PLANT-1, PLANT-4 and PLANT-5 compare the actual medium path, required and forbidden electrical paths, point and channel or bus binding with the frozen requirements. Report expected and observed IDs. Exercise supported switching states with the existing simulator. Missing checks and unsupported behaviour stay unverified. Repeat on a reopened working copy. | done |
| PLANT-7 | Plan a change using compatible assemblies | After PLANT-3 and PLANT-5 rank authorised project examples and company typicals by required roles, ports, signal type and effects on manual work. Compare a wired and a bus variant. Reject the visually closest incompatible one. Return reasons, unresolved inputs and the affected objects in one preview. | done |
| PLANT-8 | Repair only the failed part of a proposal | After PLANT-6 and PLANT-7 route a finding back to its source and propose the smallest permitted change. Recheck original obligations and neighbours. Detect repeated failure and stop at the task budget. Preserve the moved terminal and unrelated edits, reject stale or denied changes, test discard and one undo. A repeat adds nothing. | done |
| PLANT-9 | Check readability across both sheet types | Extend existing label checks to detect a covered process port, unreadable terminal reference and overlapping labels on the rendered output. Include rotated and dense examples, valid near misses and missing render data. Link findings to objects. Preserve manual placement during repair. | done |
| PLANT-10 | Measure first-pass quality and total effort | Extend the [paired evaluation](../benchmarks/2026-12-18_int-offline.md#live-acceptance) after INT-6a. Distinguish the first submitted proposal from repaired and reviewed results. Record the measures below, failures and unavailable readings. Synthetic data tests must detect skipped tasks, mismatched inputs and accepted faults. | done |
| PLANT-D | Supply reviewed pilot inputs | Reuse GEN-13. Supply an authorised reference plant, equipment variants, sources with one contradiction, owner decisions, an independent expected point and connection list, protected edits and the allowed scope. Separate development and blind projects before retrieval. | open (data) |
| PLANT-V | Replay the integrated change without a provider | After PLANT-1 through PLANT-10 and PLANT-D, run the [shared scenario](../reference/schematic-integration.md) and the pilot below on native and linked copies. All valid cases pass and all seeded faults block. Compare a cold rebuild, cancelled run, save, reopen, undo and repeat. Feed the same workload to EFF and PERF. | open (check) |
| PLANT-R | Review the first delivered schematic independently | With PLANT-D and PLANT-V, have a planner review both views and the I/O list against the original sources. Record missed requirements, wrong assumptions, layout corrections and actual minutes before approval. Reuse GEN-14 and DELIVERY evidence where the revision and scope match. | open (review) |
| PLANT-L | Compare unseen projects with the baseline | After PLANT-V and independent review of the hidden references, reuse AI-10a and INT-6 where comparable. Run only on explicit request. Report results by family with paired trials, review effort and exceptions. A missing review stays unverified. | open (live) |

## Developer interface

- Use `read_project` with `what: "equipment"` and an aggregate or data-point object code in `of`.
  The answer carries the project and evidence sheet revisions. Pass `next` as `cursor` with the same
  object. Restart after a stale response. The compact pump projection on the generated 500-sheet
  project referenced sheets 100 and 105 and measured 699 JSON bytes both initially and after a name
  change. These figures cover the projection before the agent envelope, not transport overhead.
- The reviewing host calls `Workspace::freeze_requirements` with explicit source clauses. GEN includes
  the clauses in preview and retains them across task reload. Recheck a reopened drawing with
  `verify_requirements`. Unresolved choices and unsupported simulation cases require review.
  A legacy task without reviewed clauses does not prove independent coverage.
- `assembly_sources` scopes project and company examples. The host supplies reviewed interfaces and
  affected objects to `assembly_preview`. A protected object or incompatible signal blocks a choice.
  `repair_binding` only proposes an unambiguous bus point address through the existing cell editor.
  Other findings require a new proposal. Three distinct sources per task are the repair limit.
- Feedback monitoring is a versioned optional part of the native function description. Store it with
  the project or standalone objects. EWF alone cannot represent the roles, condition and timing.
  Documented timing does not prove controller behaviour.
- The paired report accepts optional effort readings on each outcome. An omitted reading is unavailable.
  The first submitted draft, first displayed draft and independent review are separate observations.
  Automatic gate success does not imply engineering acceptance.

## Handoff for parallel work

| Sequence | Owner and boundary | First deliverable |
|---|---|---|
| A. Calibrate | Evaluation owns PLANT-1 and PLANT-10. Coordinate changes in `messlatte` with INT-6a. | A plausible incorrect drawing fails for the right reason. Freeze protocol and inputs before comparing builds. |
| B. Understand | Model and context own PLANT-2 and PLANT-3. GEN retains plant capture, bus takeover and drawing generation. | A read-only H01 trace works with local data and a fresh profile. |
| C. Specify | Proposal and function owners start PLANT-4 alongside A and B, then PLANT-5. | The reviewed requirement survives a tool omission and a reopened task. |
| D. Integrate | Use the same fixture for PLANT-6 and PLANT-7. Develop PLANT-9 on independent render fixtures. Join in PLANT-8 after the checks exist. | The corrected drawing passes without weakening an obligation. Recheck readability after each repair. |

One plan owner updates these rows. Coordinate edits to the same files in sequence. Use the [existing
layer boundaries](../reference/architecture.md#crate-map). Make the first read path additive. Keep old
projects readable and preserve standalone `objects.kxp`. Test migration and rejection of unsupported
versions before storing any new fields. Preserve native data and report EWF export limitations explicitly.

## Pilot

Extend [H01](../reference/schematic-integration.md#shared-acceptance-scenario) to a mixed heating group
with pump, mixing valve and temperature sensors. Use two separate starts.

1. **New design.** Start with a blank KXS in a KXP, approved company data, a plant list, a short functional
   brief and a data sheet. Use GEN capture and preview to reconcile the sources. Generate the principle
   and electrical sheets, I/O and terminal lists. Compare with the signed reference by role and endpoint.
2. **Retrofit.** Start with an independent hand-drawn copy and a moved terminal. Ask for pump feedback
   and documentation of a missing-feedback alarm. The timeout comes from an approved source or stays
   unresolved. Check what can be derived before asking the planner.

Use separate working copies for the following checks.

- Show the correct branch, actual pump device, feedback point and binding. A similarly named neighbour
  cannot supply the observation. A command alone cannot prove feedback.
- Change the feedback source. Update affected connections, point lists and documentation. Preserve the
  hydraulic path. Change only the documented delay and verify electrical and hydraulic geometry stay intact.
- Put a sensor on the wrong branch, exchange two equal-type returns and omit a required point in separate
  variants. Each case fails independently. Preserve intended open ends and unrelated hand edits.
- Distinguish verified wiring, documented control intent and tests still due on a future controller.
  Keep field verification and release with the responsible engineer.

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
- Treat 95% first-pass on repeat work, 90% on feasible unfamiliar cases and an accepted repeat schematic
  within 30 minutes as product hypotheses. Require zero accepted seeded critical faults in the test set.
  A passing sample establishes only the measured scope. Preserve [TEMPO](../archive/tempo.md) limits and use
  [PERF](performance-acceptance.md) for hardware acceptance.

[Studio](../reference/studio.md#after-schematic-acceptance) owns future controller, HMI and plant simulation
work. Specialist models and persistent learning from customer projects require separate evidence and scope.
