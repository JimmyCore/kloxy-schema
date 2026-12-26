---
id: SCHEMA
prefixes: DRAFT AI EFF DELIVERY GEN INT NORM PERF PLAN PLANT MCP STUDIO
title: Kloxy Schema work packages
status: active
---

# Kloxy Schema

**Schema work plan for planners, developers and agents.** Turn a brief or an existing installation into
editable principle and electrical drawings, checked lists and a revision the planner can issue.

[Work order](#next-iteration) · [Tasks A](#agent-1) · [Tasks B](#agent-2) · [Consolidation](#consolidation-before-new-work) · [Acceptance](#acceptance-packages) · [Release](#release-table) · [References](#references) · [Update this plan](#updating-the-plan)

**Engineering agent project** · [Implementation](#agent-implementation) · [Independent acceptance](#agent-acceptance) · [Project guide](reference/engineering-agent.md)

## Work summary

These counts cover Schema. The [engineering agent](#engineering-agent) has its own queue and decision.

<!-- summary:start -->
**2 implementation packages** remain · [A](#agent-1) 2 · [B](#agent-2) 0

**46 evidence items** remain · [Automated verification](#automated-verification) 10 · [Engineering inputs](#engineering-inputs) 7 · [Manual acceptance](#manual-acceptance) 15 · [Live model evaluation](#live-model-evaluation) 7 · [Release measurements](#release-measurements) 7

[Deferred work](#deferred) is excluded from these counts.

[Decisions](decisions/) · 117 accepted · 0 open · 22 superseded · 2 rejected
<!-- summary:end -->

### How to start

For EAG work use the [agent register](#engineering-agent). For Schema follow the steps below.

1. Start with the [handover findings](#handover-findings) and the [work order](#implementation-packages).
   Finish the consolidation checks before taking on new capabilities.
2. Follow its ID to the checks. Use the [same H01 project](#first-project) through all six steps.
   Work in the [owning module](reference/architecture.md#ownership-and-boundaries) and follow
   the [testing guide](guides/testing.md). Record the case, result and scope in the merge commit.
3. Update only your [task row](#stages). Keep implementation, independent verification and
   final release separate. Reviewers retain release authority.

## Current capabilities

The [Windows CLI](reference/engineering-sdk.md#available-workflows) can run TypeScript
jobs, query a KXP, stage planning edits and recover a retained revision. A native handover
can be edited after the script directory is removed. Default copies exclude earlier revisions.
The ten training drawings use bundled inputs. The partial H01 job writes five planning objects and leaves the starter sheet empty.
A new [authored H01 manifest](reference/engineering-sdk.md#draw-a-mixed-heating-group) can request
linked principle, field and control sheets. The other four families support [drawing from native proposals](reference/engineering-sdk.md#draw-from-native-proposals)
on a blank project. Exact repeats of these four requests preserve the native revision.
A reviewed regeneration can change generated point descriptions while retaining manual
terminal moves and protecting concurrent text edits. Catalogue verification and changes
to the assembly topology still need separate review.

## Next iteration

**Review the remaining dependencies.** The [development checks](#handover-findings)
cover 120 cases and both Swiss layouts. The Windows and print fixes are integrated.
Use the [task rows](#stages) for status. Reconcile the remaining SCHEMA-54 and SCHEMA-28 inputs.
Only resume a blocked step 6 task when its [dependencies](#implementation-sequence) are available.
Keep new Schema evidence campaigns on hold. The [independent agent project](#engineering-agent) follows its own queue.

### Implementation packages

Numbers link to the full SCHEMA checks. The comparison under [20](#schema-20) and the Windows replay under [27](#schema-27) are integrated. A step is complete only when **all** its rows are done and its demonstration
passes. Finishing the existing work in a step can leave the step itself open.

| Step | Finish existing work in order | Keep on hold | Demonstration for the complete step |
|---|---|---|---|
| [1 · Project integrity](#step-1) | Completed [23](#schema-23), [44](#schema-44), [37](#schema-37), [46](#schema-46) | — | Recover an interrupted save and exchange a linked drawing without losing the original. |
| [2 · Requirements and parts](#step-2) | Completed [38](#schema-38), [24](#schema-24), [30](#schema-30), [31](#schema-31), [48](#schema-48), [47](#schema-47) | — | Resolve a cited choice, leave another open and bind the right pins to a compatible graphic. |
| [3 · Company standard](#step-3) | Completed [32](#schema-32), [21](#schema-21), [26](#schema-26), [18](#schema-18), [49](#schema-49) | — | Customise a pinned profile and reconcile both views and all lists for ten reference sets. |
| [4 · Assisted design](#step-4) | Completed [40](#schema-40), [33](#schema-33), [39](#schema-39), [41](#schema-41), [25](#schema-25), [50](#schema-50) | — | Generate by script and conversation, reject false feedback, repair supported faults and ask about missing facts. |
| [5 · Editing and parity](#step-5) | Completed [34](#schema-34), [27](#schema-27), [20](#schema-20), [35](#schema-35) and [51](#schema-51) | — | Edit a handed-over drawing, compare all authoring paths and run the development matrix. |
| [6 · Installed product](#step-6) | Completed [43](#schema-43), [42](#schema-42), [52](#schema-52), [45](#schema-45), [53](#schema-53). Remaining [54](#schema-54), [28](#schema-28) | — | Upgrade, regenerate a retrofit, measure resources and show which evidence is missing. |
| [7 · Acceptance](#acceptance-packages) | Keep independent evidence separate | Follow the acceptance order after the implementation checks | Reproduce results on the frozen candidate and sign SCHEMA-R last. |

### Implementation sequence

1. **Check each active package in the step.** Compare every linked requirement with a reproducible
   test on the integrated code. Use fresh copies of the [same H01 input](#first-project), base revision
   and expected roles. Keep a changed input separate. Identify the first missing check
   or failing example before editing. Do not rebuild passing features.
2. **Finish the active work in order.** Keep a failing case and a valid counterpart.
   Fix the [owning module](reference/architecture.md#ownership-and-boundaries) and
   cover supported callers, refusal, recovery and cold reopen. Complete the ready
   packages in the step before the joint review, build and full checks.
3. **Review and merge once per step.** Review the combined changes against each
   package, correct findings and run the [checks](guides/testing.md) together.
   Move only passing rows to the completed table with the same ID and `done`.
   [Refresh the summary](#updating-the-plan). Record scope, outcomes and limitations
   per package. Confirm the merge gate passed before moving to another step.
4. **Handle a genuine blocker.** Record the exact missing input, predecessor or check
   in the owning section. Continue only with another ready, already active row. Resume
   the earliest blocked row as soon as its input is available. Never substitute a
   public example for required independent evidence.

**Dependency limits.** The [SDK implementation checks](benchmarks/2026-12-24_sdk-implementation.md)
record both package IDs. The clean standard account run is deferred to [manual acceptance](#manual-acceptance).
[54](#schema-54) still needs independently frozen paired trials.
[28](#schema-28) must reconcile the implementation results and independent evidence.
Do not mark these rows done on the strength of a partial replay. If only blocked
rows remain, report the blocked rows and their exact dependencies. The hold stays
in force until the project owner changes it. The held column lists the eventual
order, without authorising any start. Once a dependency is resolved, recheck the
existing dependent row before considering any further work.

**Review checkpoints for the existing work**

1. **Project integrity.** Compare the [worker tests](../kloxy/crates/kxcore/src/ai/worker/tests.rs)
   with a saved project. For 23 replay one plant and pump batch via typed SDK,
   structured tools, QuickJS and allowed desktop commands. Compare the base revision,
   source digests, audit and IDs on success, second-call failure, cancellation and
   revocation. Prove one approval, undo, redo and cold reopen. Then check isolation
   under 44 and membership, history and crash recovery under 37. The
   [copy interruption test](../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs)
   covers publication of a new copy. Check interrupted updates separately. Pass
   the reopened KXP, standalone KXS and linked retrofit to the CLI tests.
2. **Requirements and parts.** Check the [CLI contract](reference/sdk-contract.md#job-operations)
   offline, including refusal and recovery. Compare cached and fresh reads on 500
   sheets and replay provider errors. Test conflicting order codes in both orders.
   Verify the named pins and signal ranges in both views before testing library
   moves, missing libraries and a motor graphic change.
3. **Company standard.** Separate a pinned article update from a complete offline pack
   upgrade. Check rollback and dependent outputs. Reopen the five families in both
   profiles. Keep the previous profile and local overrides. Compare private crops with printed pages and reconcile each output
   against the same approved revision, including a corrected issue.
4. **Assisted design.** Compare read-only H01 queries across callers under [40](#schema-40). Check each rule and fault independently under 25. Trace the delayed
   alarm to the actual feedback path and test record under 33. Verify authored
   generation across all families under 39 and bounded repairs under 41. Keep
   the initial proposal, first display and repaired result separate. Hand over
   script-free copies with a moved terminal for the editor and regeneration tests.
5. **Editing and parity.** Pair the accessible controls with an external Windows
   replay, including Escape during wire activation and channel selection after
   reopening. For 20 reconcile each [development identity](reference/schema-verification.md#verification-handoff)
   with the actual observation. Keep the ten training copies separate. A missing
   case stays visible even when the comparison runner passes. Compare actual observations with
   each family's requirements. Follow the [case checks](#case-checks).
6. **Installed product.** Compare original, manual edit and regenerated proposal.
   Test conflicts, cancellation and recovery. Verify offline upgrade from a supported
   prior version. Switching between two test builds of the same version covers only
   that switch. Check the dependencies above before taking the installed runner,
   attempt scoring or release calculation. Keep the verified installer identity
   with its results and repeat affected checks after a rebuild.

Use the [CLI guide](reference/engineering-sdk.md) for executable examples. Keep
discovery, types, help, successful calls and refusals together. Recheck compatibility
when an operation reaches the installed build. If a later check exposes a defect,
reopen the owning row and retain the regression and release mapping.

### Coding agent workflow

Keep unknown power and valve control open. Use reviewed choices for the drawing run.
Verify that changing a script input changes the result. Trace `H01.PU001.R01` to E0,
reject a command echo and preserve a moved terminal. Repeat without duplicates, then
[hand over the native project](reference/engineering-sdk.md#script-independent-handover).
See [the complete test](#first-project).

### Acceptance packages

- **7B** · Review [engineering inputs](#engineering-inputs) and [independent baselines](#manual-acceptance)
  for the agreed scope. Check DELIVERY-0, AI-10 and INT-6b first. Freeze the product set, both
  profiles and hidden answers before scoring. Coordinate remaining planner and workshop reviews.
- **7A** · Use the [office baseline](#release-measurements). Run [automated checks](#automated-verification),
  [authorised model trials](#live-model-evaluation) and final measurements on the candidate.
  Keep independent review and live trials separate from offline replay.
- **Order** · Freeze inputs, expected outcomes, supported clients, product list and budgets.
  Run SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-CLI before SCHEMA-V. Reconcile the other offline
  results, planner and trade reviews, authorised trials and office measurements by candidate.
  Fix any miss in its owning step. Keep the failed attempt and recheck the affected scope.
  Require every evidence row except SCHEMA-R before the final decision.

## Consolidation before new work

Limit changes to defects in existing behaviour, tests and documentation. Independent reviews,
live trials and release measurements stay in [acceptance](#acceptance-packages).

### Editor and conversation checks

- **SCHEMA-35.** Run `manual_annotation_survives_failed_save_and_discard_in_every_store`
  with the project, drawing and symbol suites. A pending suggestion blocks direct save,
  save as and desktop save. The planner can still draw next to it. On discard, filter
  the selection against the surviving elements and invalidate only the affected pages
  for text-only suggestions. Verify the note, device list, undo, redo and cold reopen
  on native KXS, a KXP member and linked EWF. The five deep drawing probes also pass.
- **SCHEMA-50.** Run `an_open_plant_request_cannot_start_with_a_drawing_tool`,
  `plant_chat_requires_the_same_scoped_preview_and_rejects_shortcuts`,
  `planner_draws_only_the_previewed_heating_group_without_script_or_auto_accept`
  and `conversation_compares_heating_and_changed_ventilation_on_their_own_revision`.
  The first uses a local provider replay. The others exercise the real tools with
  deterministic user turns. The heating generator works from a project plant without
  a prepared script. The two change cases start from synthetic H01 and L01 projects.
  They reject a stale comparison, preserve a manual annotation and check the reopened
  power values. Preview permissions expire on the next user turn or project change.
  The dispatcher cannot approve a whole-plant proposal. The German request detector
  covers explicit drawing requests, statements of need and requests to implement
  an installation. The editor and CLI share family-specific scope questions. These
  German language cues never grant write authority. Keep independent language and live model trials
  separate from these development checks.

### Handover findings

**Test consolidation and concurrent editing · 2026-12-26**

The [CLI fixture](../kloxy/crates/kxcli/tests/it/fixture.rs) now owns JSON process
requests for discovery, manifests, drawings and parity. Discovery and the manifest
still exercise a copied executable with an empty search path. The heating input and
both layouts share one loader. The interactive approval test retains its duplex pipe.
All seven prior CLI tests remain in the regular suite. A serial run before consolidation
took 382.72 s. The first run with shared setup and both conflict tests took 393.38 s
for nine tests. These are local suite timings under varying compiler load.

The [conflict tests](guides/testing.md#concurrent-studio-and-cli-regression-checks)
protect a Studio save during CLI approval and between native preview and publication.
A new approval publishes a separate editable copy. The original still supports undo.
Public replays reject forged status, acceptance and release fields. Keep independent
sign-off separate from the synthetic cases.

The worker check distinguishes timeout before dispatch from cancellation after one
call. Its repeated launch probe runs in deep verification. The Windows driver
reacquires the sheet buttons and checks system focus after one Tab. The deterministic
test covers node replacement, duplicate numbers and a wrong process. The original
intermittent failures have no confirmed root cause. Repeat actual keyboard delivery
in the [dedicated session](reference/schema-verification.md#external-windows-workflow).

**SCHEMA-20 and SCHEMA-25 · implementation review · 2026-12-24**

The [development comparison](../kloxy/crates/kxcore/tests/it/listen/feedback.rs) requires
120 of 120 outcomes across five families, four variants, three storage contexts and two
callers. Six missing transfers must refuse issue before and after reopen. They report the
withheld connection, revision and outputs. Only the other 18 transfer cases issue and
retest a corrected archive. The public input drawings are controlled test fixtures.
They test preservation and fault detection, without measuring autonomous design quality.

The ten unchanged Swiss sets are scored separately. The 36 local print checks pass.
Of 350 checks, 262 are verified and 88 remain unverified. The checks block the affected
claims. Supply 40 exact product bindings, 28 functional observations, ten ranges and
ten clause reviews under the existing engineering input and acceptance tasks.
[Reopened control cases](../kloxy/crates/kxcore/tests/it/listen/feedback/controls.rs)
and [commissioning tests](../kloxy/crates/kxcore/src/ai/evidence/obligations/tests.rs)
exercise valid and invalid inputs separately. They grant no approval to the originals.
The [native verification report](reference/engineering-sdk.md#check-a-saved-engineering-example)
now lists the required evidence per unresolved check. The [interface controls](../kloxy/crates/kxcore/tests/it/listen/feedback/products.rs)
exercise all 40 product placements and ten missing spans on isolated copies. Both layouts
keep the two TF001 probes separate across H02 and L02. Synthetic catalogue records,
test readings and trial spans do not approve an original or replace independent reviews.

The release remains open. [Editor and conversation checks](#editor-and-conversation-checks)
cover SCHEMA-35 and SCHEMA-50. SCHEMA-51 also compares the reopened PDF and editable native results.

#### Historical consolidation baseline

Both implementation branches are integrated. The offline [comparison](reference/schema-verification.md#verification-handoff)
for `f48a1d19` records 120 case IDs and matching saved and reopened observations.
Its release score is 0/27 without independent evidence. Use these findings to reproduce the gaps.

| Owner | Finding | Required action before closure |
|---|---|---|
| A · [20](#schema-20) | All six normal combined observations equal their heating counterparts. Both use the same [station replay](../kloxy/crates/kxcore/tests/it/listen/feedback/neighbour.rs). | Check the actual two-cabinet path, field correction and outputs. Compare the other families against their declared requirements. Report partial observations separately in the [matrix](../kloxy/crates/kxcore/tests/it/listen/feedback/matrix.rs). |
| B · [27](#schema-27) | Both [Windows runs](../kloxy/tools/desktop-access.ps1) passed 23 planning and selection steps each. They switch sheets and reject an empty proposal. | Compare the proposed changes on both sheets through visible controls. Test a stale selection and blocked approval, and verify that neither changes the saved project. Record effective language and scale. |
| B · Swiss templates | The [ten training sets](../kloxy/crates/kxcore/tests/it/listen/feedback/training.rs) report 22 failed print checks across 36 sheets. | Start with H01 sheets 102 and 103, then 502 and 503. Compare reported text collisions with printed output. Route confirmed layout defects to 12 or 21 and false positives to 13. Rerun all ten sets with a clean and a faulty control. Keep issue blocked while findings remain. |

Keep the 88 unverified checks separate from print failures. Reconcile 40 variant checks with
the product manifest, 28 function checks with reviewed sequences, 10 ranges with source data
and 10 clause checks with the applicable rule profile. These are repeated observations across
profiles. Keep missing evidence visible. A deliberately incomplete example should still block issue.

<details>
<summary>Agent A consolidation review · candidate 1c6d8afa</summary>

The public comparison uses the same implementation as the handover at f48a1d19.
Only this plan changed between those commits. The package built for the review has
SHA-256 `504d3706a5abe0ad3c9950375244e20a836ff67f549af17443478e2a704ab46f`. The earlier UI logs identify their
binaries separately. Do not combine them with this build as one installation test.

The offline run on 2026-12-23 used the public fixtures, both CH presets and no independent
observations. Its comparison SHA-256 is
`cba68d4c062e71ca853acf0b8bfc1ceb9cea57993095271fde6905ddd875bf46`.
All 120 development observations match the handover and their cold reads. The 22 print
failures and 88 missing checks differ only in revision IDs. The filtered run passed four
tests in 1,243 seconds including queueing and compilation. The integration test binary
took 343 seconds. Two targeted runs passed 28 and nine tests respectively, with some
overlap with the comparison. These timings are local diagnostics.

The focused review covers all 18 completed A rows. The table names the production
boundary, a test or recorded observation and the limit of the result. Keep independent
acceptance separate. In the test column, paths below `listen`, `ki` and `projekt` refer
to the kxcore integration suite.

| Row | Production boundary | Test or observation | Disposition |
|---|---|---|---|
| DRAFT-8 | Workspace engineering review and repair | `listen/feedback` school and retrofit, native and linked | Four repaired snapshots match after reopen. First findings stay visible. |
| SCHEMA-1 | Planning inputs and reference case loader | `coverage_is_pinned_before_replay` | The 120 IDs are defined. Track execution coverage under SCHEMA-20. |
| SCHEMA-6 | SDK principle graph | `branches_preserve_open_ports_and_report_the_changed_sheet` | Graph checks retain open ports. Check the actual fan and mixer routes in the matrix. |
| SCHEMA-11 | Evidence path and control inspectors | `public_drawing_reviews_refuse_a_broken_signal` | Broken signals are rejected. A local input cannot demonstrate the combined transfer. |
| SCHEMA-12 | SDK sheet plan and wiring router | Circuit wrapping and dense routing with manual rails | Deterministic layout controls pass. B must attribute the print findings before judging the templates. |
| SCHEMA-13 | Readability checker and `print_warnings` | Rotated labels and process port controls | 22 of 36 sheet checks fail. B compares rendered output and separates layout defects from false positives. |
| SCHEMA-15 | Proposal correction and neighbour checks | `engineering_feedback_repairs_only_the_new_wire_and_discard_restores_the_sheet` | Local repair and discard preserve the original sheet. |
| SCHEMA-19 | Native publication and revision recovery | Process exit at publication and interrupted workshop swap | Original state survives interruption. |
| SCHEMA-22 | SDK registry and AI catalogue | Schema derivation and pinned script inventory | Typed operation definitions match the reviewed inventory. |
| SCHEMA-23 | Worker and native transaction dispatch | Shared calls, per-operation permissions and heating history | Reviewed changes survive reopen. Revoked authority blocks publication. |
| SCHEMA-44 | Restricted script host, channel and compiler | Transfer limits, strict checks and staged job permissions | Offline negative controls pass. Restricted-account acceptance stays separate. |
| SCHEMA-26 | Visual rendering and comparison | Neighbour masking, clipping and H01 visual binding | Reviewed images are scoped to their revision. SCHEMA-42 binds the portable bundle to one disclosed page. |
| SCHEMA-18 | Workshop revision verification | Snapshot, omitted output and damaged second issue controls | Omitted outputs fail and fallback requires an explicit revision. The combined issue still needs a matrix case. |
| SCHEMA-25 | Independent control and function checks | Wrong signal dependencies and ten reopened CH sets | Missing evidence blocks issue. Reopened after cross-review identified missing resolvers. |
| SCHEMA-41 | Assertion freeze, assessment and repair | `automatic_repair_rechecks_neighbours_after_reopen` | Repairs recheck neighbours and preserve first findings. |
| SCHEMA-38 | CLI contracts and project commands | `offline_contract_discovery_in_an_independent_process` | Discovery, refusal controls and 103 packaged CLI steps pass. Installation evidence remains separate. |
| SCHEMA-24 | AI context and provider adapters | Requested sheet at end of project, truncated streams and malformed calls | Offline controls reject malformed batches. The 500-sheet probe loads and rewrites one sheet. |
| SCHEMA-36 | Generated engineering declarations | `installed_contracts_match_the_reviewed_v1_client` | Contract and declarations match the reviewed client. |

**SCHEMA-20 remains open.** Run the [case checks](#case-checks) with the pinned candidate.
Compare `combined/normal/native/agent` with `heating/normal/native/agent`.
The required route crosses both cabinets to A2.station.DI1. The observed channel is
station 1, E2. All six normal pairs have identical observations. The
[expectation builder](../kloxy/crates/kxcore/tests/it/listen/reference_jobs.rs) validates
roles on input but drops them from all 120 expectations. The
[comparison](../kloxy/crates/kxcore/tests/it/listen/feedback/matrix.rs) checks identity
and persistence without proving all expected paths or outputs.

A treats these 120 observations as partial for the complete comparison. Heating lacks
the full alarm and circuit trace. Ventilation and cooling record decisions without
the required physical paths. The room result lists the excluded code without its
stable GUID. Combined lacks both the intermediate links and the corrected issue.
Preserve the valid narrow checks. A must add failing controls for role omission, a
broken intermediate link, stale issue and the other family faults before changing
the comparison. B owns the Windows proposal checks and print triage. See the Phase 2 cross-review below. The release score stays 0/27.

</details>

<details>
<summary>Phase 2 cross-review · 2026-12-24 · candidate 1c6d8afa</summary>

A checked B's integrated handover at `f48a1d19` against the frozen run. A second reviewer
checked the 18 original A rows from B's perspective. The original B session has not
confirmed this review. The 40 focused offline tests passed on `459fe17d` (same product
code). These are 23 engineering and delivery tests, 12 project planning tests and five
exchange, ordering and regeneration tests. No independent acceptance credit.

**Findings on A**

- **SCHEMA-20, report validation.** A local probe ran the unchanged
  [consistency check](../kloxy/crates/kxcore/tests/it/listen/feedback/training.rs)
  on separate copies of H01 CH. For the failed `print.warnings` row on sheet 102,
  deletion, duplication, changing the status to verified and replacing the observation
  with an empty array each passed. A wrong revision and a missing cable table failed
  as expected. The original report stayed unchanged and issue stayed blocked.
  A must reject all four mutations against independent expected identities and values,
  retaining a clean control and the two existing refusals.
- **SCHEMA-25, implementation reopened.** The
  [function verifier](../kloxy/crates/kxcore/src/ai/evidence/functions.rs)
  reads only `pumpRating` and `busAddress` for open function obligations.
  The other 24 of 28 observations have no resolver. All ten clause observations
  receive null. Supplying data alone cannot clear these 34 repeated observations.
  A must distinguish reviewed applicable evidence from missing or conflicting input
  and test each after reopen under both profiles. Never infer a reviewed clause.
  Trace the other 54 separately against the catalogue (40), signal ranges (10)
  and pump or bus inputs (4). Their cause is unconfirmed.
- **SCHEMA-20, cancellation.** The [large case](../kloxy/crates/kxcore/tests/it/listen/feedback/large.rs)
  discards an unsaved edit and reports a constant cancellation flag. A must cancel
  an in-flight operation and compare persistent state after cold reopen. SCHEMA-24 has
  separate [bounded context and cold paging tests](../kloxy/crates/kxcore/tests/it/tempo/equipment.rs).
  Those ignored tests were inspected only. The large case cannot substitute for them.

**Checks on B**

Test names below are searchable fragments. Observations cover the stated paths only.
For remaining gaps B owns product checks and A owns comparison coverage.

| SCHEMA | Production path and check | Expected behaviour and observation |
|---|---|---|
| 2 | Catalogue editor · `engineering_catalog_editor_saves` | Checked versions drove the bus plant. |
| 3 | Brief intake · `five_briefs_preserve` | Unknowns and local exceptions survived. |
| 4 | Room planning · `school_schedule_keeps`, `ifc_renumbering` | 24 rooms, 23 cooled. A must compare the excluded R07 GUID in the report. |
| 5, 33 | Native control verification · `reopened_control_claims`, ten training sets | Wrong dependencies and text alone were rejected. Signal bindings do not resolve the missing evidence in 25. |
| 7 | Pump selection · `hydraulic_screening`, `reviewed_selection_tracks` | Missing rating stayed open and conflicting versions were detected. |
| 8 | PLC capacity · `bus_capacity_preserves` | Installed channels survived and overload was reported. |
| 9 | Company roles and sheet plan · `company_roles_generate`, `the_sheets_come_in_the_order` | Generated without an exact typical. Sheet order held across input orders. Compare full topology separately. |
| 10 | Wiring and issue · `delivery_field_correction_requires` | Correction required retest and kept both issues. A must trace both cabinets and each terminal in 20. |
| 14, 16 | Revision and correction replay · `engineering_rating_changes`, `reviewed_channel_replay` | Manual positions survived and reviewed reuse stayed local. |
| 17 | Planning proposals · `proposals_conflicts_rejection` | Stale changes failed atomically. B must exercise the displayed revision via 27. |
| 29, 30 | Product evidence and search · `product_evidence_requires`, `actuator_queries_agree`, `pump_candidates_match` | Saved source required. Alternatives and refusals agreed across callers without editing H01. |
| 31, 48 | Variant binding and library selection · `only_a_reviewed_exact`, both `motor_graphic` tests | Exact binding, named pins and wiring survived native reopen without the optional library. |
| 37 | Native publication · `membership_is_published`, `native_copy_survives` | Independent membership reopened and interrupted publication recovered. |
| 32 | Pack pinning · `a_pinned_pump_survives` | Copy rejected drift. This run did not repeat a complete pack rollback. |
| 21 | Swiss templates · `each_training_copy`, `both_views_and_workshop` | Both profiles reopened with views and lists. Print failures remain below. |
| 46 | Exchange adapters · `registered_sheet_exchange`, `registered_ewf_exchange`, `planning_preview_cancellation` | Typed edits, refusal to overwrite, source preservation and standalone handoff passed. |
| 47, 49 | Intake and profiles · `matching_reimport`, `reviewed_intake_and_portable_profile` | Citations survived reimport and profile transfer preserved the prior project. |
| 40 | SDK context tools and CLI native reads | Scoped context exposed in source. Full caller equivalence remains with SCHEMA-SDK. |
| 39 | Native assembly · `authored_families_reopen` | Authored families reopened in both profiles. |
| 34 | Inspector selection guard · Windows handover | Changed focus rejected. Approval freshness still needs 27. |
| 43 | Regeneration · `every_combination_of_generator`, `studio_participants_share` | Three-way decisions and atomic publication passed. The label case alone cannot prove arbitrary topology changes. |

**B retests**

- **SCHEMA-27.** Both saved Windows traces contain 23 actions. The
  [driver](../kloxy/tools/desktop-access.ps1) rejects an empty proposal and checks
  stale focus. Compare actual proposal content on both sheets, invalidate selection
  before approval and verify blocked approval leaves the saved project unchanged.
  Record effective application language and scale. OS culture and screen bounds
  cannot establish either. No new Windows run in this review.
- **SCHEMA-12, 13, 21.** All ten sets remain blocked. The same 22 print failures
  recur across 36 sheets. Compare actual prints with the detector, starting with
  H01 102/103 and 502/503, then combined 101/102/201/202 and 501/502/551/552,
  K01 and L01 101/102 and 501/502, R01 102 and 502. Assign layout faults to
  12 or 21 and detector faults to 13 only after that comparison. Repeat with
  clean and faulty controls. Four lists per set do not establish a corrected issue.

</details>

<details>
<summary>Phase 3 · comparison review · 2026-12-24</summary>

A reviewed the [runner](../kloxy/crates/kxcore/tests/it/listen/feedback.rs) against
the frozen product at `1c6d8afa`. Version 10 separates the validity of the report from
the completeness of its evidence. The [development counts](reference/schema-verification.md#verification-handoff)
are **0 passed, 120 partial, 0 failed, 0 unrun**. The 24 public unseen cases are included
in development. No independent evidence was added. The release score remains 0/27.

| Boundary | Reproduction and original result | Control and retest |
|---|---|---|
| SCHEMA-20 · identity | A single-station H01 observation satisfied the combined check. All 120 expectations omitted roles. | Compare caller, request, roles, inputs, first proposal, repair, save and cold reopen. Reject a relabelled H01 observation with a new digest, a swapped caller, missing or duplicated identity, stale candidate and a partial result labelled passed. |
| SCHEMA-20 · transfer | The old destination check had no intermediate links or corrected issue. | Read the KXP cables through A1.X1.1 and A2.X1.1 and the second PLC input E1. Break the middle link with E1 unchanged, duplicate it or redirect to station 1. The finding names the broken path. The 18 resolved runs reject stale issue, retest the changed point and compare the corrected archive protocol after reopen. The six missing destinations remain open without issue. |
| SCHEMA-20 · heating, ventilation, cooling | The first comparison could not distinguish missing physical observations from complete coverage. | Independent scoring controls reject echo, neighbour feedback, premature alarm, return air on supply and K02 on mixer B. The ventilation copies retain a moved terminal. The real planning reads still lack the full process and control traces. A synthetic control cannot fill those gaps. |
| SCHEMA-20 · rooms | A room code alone satisfied the exclusion. | Read the bound IFC space on both sides of save. Reassigning cooling to the renumbered exclusion fails. The 20-room input retains four outstanding assignments. |
| SCHEMA-20 · cancellation | Dropping a dirty reader reported cancellation. | Interrupt the native batch after rename on the 500-sheet copy. The original files and revision match after cold reopen. The separate edit reads and writes one sheet. |
| SCHEMA-20 · Swiss drawings | Deleting, duplicating, clearing or falsely verifying the H01 sheet 102 warning passed on the frozen report. | All four changes fail. Check the complete inventory, source, severity, revision and status. Compare coordinated edits with captured observations. Check both L02 ports on one register. The ten sets contain 350 checks, including 22 print failures and 88 unverified observations. |

**Remaining work.** Keep SCHEMA-20 active. A needs physical traces, reviewed delay and
alarm onset, zone links, open ports and the outstanding workshop outputs for the affected
cases. The combined fixture checks project cables and PLC assignments separately. An
independently drawn installation still needs its own comparison. A owns the SCHEMA-25
evidence resolvers. B owns print triage and Windows approval checks. No product code,
acceptance results or performance limits changed.

**Verification.** Retained the four original feedback tests and added the independent
physical fault controls. The school and branch cases share the planning preview and
approval helper. Both station fixtures share CPU and module setup. No test was removed.
Both filtered runs passed five tests. The integration binary took 343 s before the changes,
433 s on the first run and 486 s on the final run with concurrent work. These local timings
include the new two-station setup and reissues. They do not isolate application performance.
The six test ratchets, four focused fixture, issue and SDK graph tests and the fast check passed.
A separate comparison with the frozen report confirmed all 350 Swiss observations after
excluding revision IDs. Final report SHA-256
`90b389f69c88200eda543a5baecb2cccba16f69798aeefdc8d16a62b061576c2`.
Phase 3 test coverage is reviewed. Keep the combined merge and release checks in phase 5.

</details>

<details>
<summary>Workstream A follow-up on 47cf668d · 2026-12-24</summary>

- **SCHEMA-20** · The two-station case checks the E1 channel on both modules at
  all four stages. Resolved transfers compare the project field schedule, material
  and I/O rows and rendered sheets after cold reopen. A changed A1 assignment or
  stale output fails even with a new observation digest. The spare terminal and
  register content still lack evidence. The other families still need full physical
  paths, protection and output comparisons. Keep partial cases visible.
- **SCHEMA-25** · The [control checks](../kloxy/crates/kxcore/src/ai/evidence/obligations.rs)
  now read bound rooms and current commissioning records. The comparison joins
  reviewed clauses by preset, revision, field and object. A test-only passing
  protocol has no release weight. The public sets still need the 40 reviewed
  product bindings, 28 function observations, ten ranges and ten applicable
  clause reviews. Complete the remaining positive and fault controls against
  approved inputs before closing.
- **SCHEMA-45** · Check SDK correction and upgrade step order, package identity
  and rollback. A packaged replay remains offline evidence. Repeat the pinned upgrade
  and SCHEMA-42 bundle checks on a clean standard account.
- **SCHEMA-54** · Compare separate fixtures, refusals and stopped attempts.
  Compare the scoped built-in path on independently frozen trials.
- **SCHEMA-28** · Incomplete development or Swiss results veto the affected
  areas even if all external observations claim success. Keep release blocked
  pending the final calculation, reference hardware measurements and independent
  acceptance. See the [comparison contract](reference/schema-verification.md#verification-handoff).

</details>

### Consolidation order

| Order | Owner | Required result |
|---|---|---|
| 1. Freeze the starting point | A + B | Pin `KLOXY_CANDIDATE` to the integrated main commit. Record package identity, fixtures, profiles and blockers. Preserve the [comparison](../kloxy/crates/kxcore/tests/it/listen/feedback.rs), failure details and timings before edits. Use a fresh output path in `KLOXY_COMPARISON_REPORT` for each rerun. |
| 2. Audit completed work | A + B | Map each completed promise to a production entry point, test, expected result and observation. A covers tools, checks and delivery. B covers projects, drawings and editor. Cross-review each other's findings. Reopen unsupported claims under their original ID. |
| 3. Repair test coverage | A | Apply the [case checks](#case-checks) below. A owns the comparison runner, fixtures and scoring tests. Show each missed defect failing before the fix and passing afterwards. |
| 4. Check architecture and recovery | B | Trace the [ownership boundaries](reference/architecture.md#ownership-and-boundaries) and replay [H01](#first-project) below. Fix verified regressions in the owning module. B owns product changes and their local tests. Review shared interfaces together. |
| 5. Verify the integrated result | A + B | Merge reviewed fixes, rerun affected callers and perform the [final checks](#consolidation-decision) on one main revision. If a fix changes that revision, repeat the affected comparisons and the final verification. |

After the audit of each affected row, A and B can run 3 and 4 in parallel. Use one owner per shared file. Record findings against existing
[task rows](#stages) and keep dated results in Git. For each failure give the package, smallest
reproduction, expected and actual result, impact, owner and retest. Separate a product defect,
a faulty test, missing evidence and an unavailable dependency. Preserve the original failure.

<details>
<summary>Test cleanup, concrete fault cases and performance checks</summary>

### Case checks

From `kloxy/`, run `cargo xtask check --crate kxcore --filter listen::feedback::`.
Compare the `KLOXY_H01` report with [the independent case definitions](../kloxy/crates/kxcore/tests/it/listen/reference_jobs.json).
For each family × variant × storage mode × caller, verify the actual entry point, inputs,
roles, required and forbidden paths, unresolved facts, protected edits and relevant outputs.
Compare first proposal, repair, saved state and cold reopen. A correct refusal on
incomplete input must leave affected choices open and preserve the original.

| Family | Valid control | Change that must be caught |
|---|---|---|
| Heating | Trace the run contact to the input and check the delayed alarm. | Substitute command echo or feedback from the neighbouring pump. |
| Ventilation | Follow fan, damper and supply sensor to the supply input. | Feed return air into the supply input and retain a moved terminal. |
| Cooling | Check supply at mixer A and the local return at B. | Cross K01 and K02 returns while keeping the shared inlet. |
| Rooms | Reopen 24 assigned rooms with 23 cooled and the same excluded GUID. | Renumber the excluded room and assign it cooling. |
| Combined | Trace pump feedback through A1.X1.1 and A2.X1.1 to A2.station.DI1. Check the corrected issue. | Redirect to A1.station.DI1 or reuse a stale issue. |

Run the normal heating and combined cases side by side. Reject a single-station result relabelled
as a two-cabinet transfer, even with a fresh case ID and digest. Break the intermediate link while
keeping the final channel number. Require a finding at the broken path. Check missing, duplicated,
stale and swapped observations. Count each ID once across passed, failed, partial and unrun (total 120).
A partial observation stays partial even if its individual assertions pass.
Count the ten Swiss drawing sets separately. A public `unseen` variant stays a development case.

Consolidate duplicate setup first. Remove a test only when a retained test catches the same seeded
fault at the same boundary. Keep the mapping and before/after timings. Repeat intermittent failures
in isolation and in the suite. Fix shared state and timing dependencies. Follow the [testing rules](guides/testing.md)
for test data, deep probes and ratchets. Preserve unique failures and existing budgets.

### Integration and performance

Trace one manual, SDK and tool change through the same typed operation, permissions and single
writer. Check that format conversion stays in adapters and views hold no second copy of plant
decisions. Deny a stale approval, cancel a batch and interrupt publication. Verify originals,
linked files and prior revisions. Restore, undo, redo and reopen.

Use an incomplete H01 brief, then a reviewed one. Generate both drawing views, hand over a
disposable native copy outside the job and reopen without scripts. Move a terminal, change a
rating and rerun. Require preservation or an explicit conflict. Repeat unchanged and check IDs,
wiring, I/O, lists and zero duplicate edits. Run the same supported checks on a linked retrofit.

Compare cold and warm runs on the same machine using the [office replay](reference/schematic-integration.md#office-measurements)
and 500-sheet probes. Record idle CPU, peak memory, open/save times, touched sheets, queue depth
and retained workers after the edit burst, undo and repeated reopen. Investigate new regressions
against the frozen baseline. Keep machine-specific results separate from hardware acceptance.

</details>

### Drawing and editor review · 2026-12-24

B reproduced the 22 print failures and traced them to symbol lettering, populated cover copies,
a floating supply rail and the treatment of seated channel rows. All 36 sheets in the ten
reopened examples passed the local print checks. Foreign labels and duplicated text still fail.
The [recovery and desktop report](benchmarks/2026-12-24_schema-recovery.md) records the H01
terminal move, rejected stale proposal and all three installed runs. These checks close the
Windows replay. The 120 partial cases and missing engineering evidence keep [20](#schema-20)
and [25](#schema-25) open.

### Consolidation decision

Reconcile task rows and [refresh the summary](#updating-the-plan) before the final merge.
Use the [normal merge checks](guides/testing.md#into-main), then run `cargo xtask verify` and
`cargo xtask verify --status` on integrated main. Check the recorded revision, deep probes
and timing budgets.

**Ready for the next planning decision** requires a reviewed disposition for every completed row,
a reproducible green verification, no unresolved regression in supported behaviour, no false pass,
lost edit, unauthorised write or unexplained test instability. List every remaining gap with its
blocking dependency. A partial matrix keeps [20](#schema-20) open. Keep [45](#schema-45),
[54](#schema-54) and [28](#schema-28) open while their prerequisites are missing.
Give the project owner one closeout report with the revision, case counts, fixes, remaining
risks and blockers. If a condition fails, name the first failing case and its owner.
This decision grants neither [release approval](#release-decision) nor permission to start held work.

## What counts as complete

**Deliver an editable, checked Schema project from a German brief or an existing installation.**
A planner can start by hand, ask the built-in agent or use the installed TypeScript SDK. A desktop
agent works through visible controls. Each path uses the [same model](reference/architecture.md#native-project-ownership)
and leaves the planner in control of issue. A later engineer can change the plant without the
script, chat, model account or original workstation.

Use the [Swiss jobs](reference/schema-norms.md#five-original-briefs) for heating, ventilation,
cooling, rooms and a combined plant in Standard and Compact. Cover new work and retrofit.
Keep the principle and electrical sheets distinct. Follow one equipment ID from its requirement
through the control sequence, product and named ports to cabinet, PLC hardware, I/O, wiring,
lists and test record. Change a device, keep manual edits and issue a traceable revision.

**100% means all of the following for one frozen release scope.**

1. Every implementation row is done. The six steps deliver working software including
   installation, recovery and the tools to measure it. A working sample closes only its own case.
2. All [27 areas](#release-table) pass on the same candidate. Run the 120 development cases,
   ten Swiss drawing sets and independent tests separately. Verify every required product,
   rule, output and office budget. Each critical fault must block the affected approval.
3. The [blind trials](#measures) meet the first-pass and time targets. Independent reviewers
   accept the drawings, workshop package, exchange and corrected revision. Complete the
   [evidence](#acceptance-packages) and record the [final decision](#release-decision) last.

This covers the declared jobs, variants and rule editions. Publish gaps outside that set.
[Studio](#after-schema) adds executable controls, simulation and web HMI later. Site commissioning,
a complete manufacturer range and universal standards compliance require their own evidence.

## Release table

This table maps the scope in the repository to the next acceptance check. Each row requires
its implementation and evidence from the same candidate. See the [release calculation](#release-calculation)
for scoring. The target is **27 of 27**. A partial implementation earns no release credit.

<details>
<summary>Show the 27 areas, required packages and evidence</summary>

| Area | Current scope | Implementation · SCHEMA IDs | Required result and evidence |
|---|---|---|---|
| Architecture | Shared engineering core and format adapters | 1, 19, 22, 23, 37, 38, 43, 44, 46 | Layer and adapter tests pass, one writer, no format or view dependency in engineering logic. SCHEMA-V, SCHEMA-CLI-R. |
| Native KXP and KXS | Standalone KXS, KXP copies, scripted rename and detach | 14, 19, 23, 35, 37, 43, 51, 52 | Open, change, interrupt, recover, undo and reopen without identity drift. PLANT-V, SCHEMA-V, SCHEMA-CLI. |
| EWF and other adapters | MacSchema adapter and linked-file checks | 19, 23, 35, 46 | Standalone and linked round trips, unchanged bytes, losses explained, test adapter parity and MacSchema reopen. GEN-12, DELIVERY-3. |
| CAD editing | Native tools, routing and layout checks | 12, 13, 35, 43, 51 | Both sheet kinds editable at print scale, routing and manual positions survive changes. DELIVERY-4, PERF-6, SCHEMA-UI. |
| Symbols and libraries | Symbol classes, variants and personal folders | 31, 35, 48 | Same motor across graphics, personal tree, authoring and port checks survive reopen. SCHEMA-CHECK, DELIVERY-2. |
| Catalogue software | Variant records, ranked search and partial bindings | 29–32, 48 | Import, technical search, version pin, replacement and rollback. SCHEMA-CHECK. |
| Verified products | Reviewed pack and coverage counts pending | 29–32 | Every required variant on the frozen list has reviewed evidence and bindings. Publish actual verified / required counts by manufacturer. GEN-13, SCHEMA-DATA, GEN-14, SCHEMA-AGENT. |
| PLC hardware and I/O | Station capacity, channel assignments and tracing | 8, 10, 11, 31, 33, 39 | Reconcile slot, channel, reserve, address, conductor and signal. GEN-7, GEN-10, DELIVERY-6. |
| Project and plant model | Partial briefs, equipment and room exceptions | 2–5, 17, 33, 37, 39, 47 | Preserve partial facts, revisions, room exceptions and regulation clauses. PLAN-D, PLAN-V, PLAN-R, GEN-11. |
| Principle and hydraulics | Process paths and sample principle sheets | 6, 21, 25, 33, 39 | Validate flows, ports, bypass and sensor positions independently across sheets. PLANT-D, PLANT-V, DELIVERY-4, SCHEMA-CHECK. |
| Electrical generation | Built-in generation and training drawings | 7, 9–12, 21, 25, 31, 33, 39 | Correct named terminals, switching and continuations, including combinations without an exact typical. GEN-7, GEN-10, GEN-14, SCHEMA-CHECK. |
| Agent context and planning | H01 and native project queries, staged impact | 16, 24, 30, 40, 47, 50 | Retrieve just the authorised evidence, explain decisions, abstain on missing facts. PLAN-V, INT-6, GEN-11. |
| Checks and repairs | Connectivity, readability and selected repairs | 11, 13, 15, 25, 41, 50 | All required defects detected for the right reason. Valid cases pass, unsupported repairs stop. PLANT-V, SCHEMA-V, SCHEMA-CHECK. |
| Swiss starter drawings | Five training cases in two profiles | 21, 32, 33, 39, 49 | Five paired editable sets × two sheet profiles, protected change and repeat. GEN-13, DELIVERY-0, DELIVERY-4, DELIVERY-7, SCHEMA-CHECK. |
| Standards and rule coverage | Public CH baseline with clause review pending | 18, 25, 33, 49 | Each in-scope claim traced to applicable evidence and tests. NORM-1, NORM-1a, NORM-9, DELIVERY-2. |
| Workshop and handover | Output generation and partial comparisons | 18–20, 42, 43, 46 | Every issued sheet and list reconciled, corrected and independently reopened. DELIVERY-3, DELIVERY-6, SCHEMA-V. |
| End-to-end workflow | Offline examples and a separate H01 planning job | 14, 17, 18, 35, 37, 39, 41–43, 47, 50, 51 | Partial brief to reviewed issue and retrofit with no lost or repeated decisions. PLAN-R, PLANT-R, SCHEMA-CLI-R, SCHEMA-V. |
| Office performance | [Drawing replay](benchmarks/2026-12-19_tempo-office.md) on a proxy machine | 20, 24, 26–28, 35, 38, 40, 43, 53 | Bounded reads, render and edits within frozen budgets on office hardware. EFF-4, PERF-1 through PERF-6, SCHEMA-CLI-P. |
| Real model reliability | [Offline checks](benchmarks/2026-12-18_int-offline.md) available, live trials pending | 20, 24, 28, 30, 39–41, 45, 47, 50, 54 | Meet the [paired targets](#measures) with independent tasks and recorded misses. AI-10, AI-10a, GEN-11, INT-6b, INT-6, PLANT-L, SCHEMA-L, SCHEMA-AGENT, SCHEMA-CLI-L. |
| Internal SDK | Operation inventory and typed declarations | 22, 23, 36, 39–42 | Every supported action has a typed contract, lifecycle, example and denial case. SCHEMA-SDK. |
| Structured tool calls | Shared host transactions for selected calls | 22–24, 39, 40, 50 | Schema, error, scope, dry run and single commit parity. SCHEMA-SDK. |
| TypeScript automation | Isolated Windows entries and multi-file H01 jobs | 22, 23, 36–39, 41, 43, 44, 51 | Same rights, rollback, bounded runtime and generated types. SCHEMA-SDK, SCHEMA-CLI. |
| Model portability | Provider capability checks pending across models | 24, 26, 50, 54 | Each advertised provider passes its declared capability profile. SCHEMA-SDK, SCHEMA-L, SCHEMA-AGENT. |
| Visual and multimodal checks | Layout checks available, revisioned images pending | 26, 41, 42, 50 | Versioned render evidence catches seeded visual faults, with a tested fallback. SCHEMA-CHECK, SCHEMA-UI, SCHEMA-AGENT. |
| Desktop automation tests | Packaged Windows workflow pending | 27, 34, 35, 51, 52 | Shipping application passes the external interaction suite. SCHEMA-CHECK, SCHEMA-UI, SCHEMA-CLI. |
| Common desktop access for agents | Selected accessible controls and inspector commands | 27, 34, 35, 51 | A second client completes the same scoped Kloxy tasks via the visible UI. SCHEMA-UI, SCHEMA-AGENT. |
| Coding agent SDK and local CLI | Manifest, preview, planning draft and native handover | 22–26, 36–47, 51–54 | A coding agent independently produces, tests and revises an editable project through the installed SDK. SCHEMA-CLI, SCHEMA-CLI-R, SCHEMA-CLI-L, SCHEMA-CLI-P, SCHEMA-D. |

</details>

External coding agents use the [local SDK](reference/engineering-sdk.md) for reproducible jobs.
Desktop agents use the visible Windows application and its accessibility tree. Both paths
keep the Rust SDK internal. Report both separately from built-in tools. Neither requires
a remote service, hidden approval command or general-purpose access to the desktop.
Treat a desktop agent as having the rights of the signed-in user. An accessible confirmation
button alone cannot prove human approval. Use disposable copies and stop before approval. Keep
the reviewed issue in a separate planner session outside the driver's control. A general third-party
programming API remains outside this claim.

## Stages

Open a linked task for its full test. Each ID has one status. Keep passing rows intact
when another package depends on them. Record the test and scope in the merge commit.

### Agent 1

**A · SDK, isolation, checks and delivery**

The [installed replay](guides/testing.md#installed-scripted-replay) covers H01, cold Studio
reopen, rollback, offline reinstall and SCHEMA-42 page evidence. The SCHEMA-52
upgrade succeeded in an isolated profile. Clean-account evidence remains open. SCHEMA-54 can score independent paired records offline.
The [live evidence importer](reference/schema-verification.md#independent-evidence-input)
requires a frozen study and paired attempts for each of the seven live packages.
The engineering comparison checks the five named families after normalising aliases.
Use the SCHEMA-50 conversation for the paired trials. SCHEMA-28 ingests frozen cases and reports local replays without review credit.
Reconcile the remaining implementation results, including SCHEMA-53 resource measurements,
before closing that row.

| Id | Work | Done when | Status |
|---|---|---|---|
| SCHEMA-54 | [6A · Capture and compare independent agent attempts](#schema-54) | Score the first proposal, later fixes, elapsed time and failures separately for each path. | active (code) |
| SCHEMA-28 | [6A · Calculate release coverage and prevent false passes](#schema-28) | Ingest real observations, explain all 27 scores and withhold final release until sign-off. | active (code) |

<details>
<summary>Completed work in A</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| SCHEMA-50 | [4A · Run a whole project request in the built-in agent](#schema-50) | The scoped conversation tests cover H01 generation, changed L01 inputs, stale proposals, restricted tools and planner decisions. | done |
| SCHEMA-51 | [5A · Compare native results across authoring paths](#schema-51) | Manual, built-in and SDK handoffs match under both presets, including editable geometry, lists and PDF after reopen. | done |
| SCHEMA-45 | [6A · Automate the installed coding agent workflow](#schema-45) | The installed offline replay passed 103 SDK steps, ten installation steps and a four-page cold Studio reopen. | done |
| SCHEMA-53 | [6A · Keep large projects responsive on office hardware](#schema-53) | Cold and warm 500-sheet results match. Native and linked edit bursts, cancellation, undo and bounded retention pass on the development machine. | done |
| SCHEMA-25 | [4A · Check the company standard and control evidence independently](#schema-25) | Reopen the two profiles and check scoped paths, control, print and list evidence. Missing evidence blocks verification. | done |
| SCHEMA-20 | [5A · Automate the complete release comparison](#schema-20) | Run all 120 development cases and ten CH sets separately. Reject skipped or stale results. | done |
| DRAFT-8 | Join the drawing and persistence cases in one H01 replay | H01 edit, save, reopen and repeat. | done |
| SCHEMA-1 | Define executable coverage for complete plants | Versioned cases and independent fault controls. | done |
| SCHEMA-6 | Verify water and air paths through complete branches | Path and direction checks across sheets. | done |
| SCHEMA-11 | Check physical continuity independently of the generator | Physical endpoints checked separately. | done |
| SCHEMA-12 | Lay out and route complete drawing sets | Deterministic placement and routing. | done |
| SCHEMA-13 | Verify readability in the editor and on issued pages | Display and print geometry checks. | done |
| SCHEMA-15 | Repair related findings without weakening the brief | Scoped repairs respect protected work. | done |
| SCHEMA-19 | Recover interrupted changes and exchange existing projects | Recovery and adapter round trips. | done |
| SCHEMA-22 | Publish the internal SDK operation catalogue | Registry and compatibility checks. | done |
| SCHEMA-23 | [Enforce one transaction across SDK, tools and scripts](#schema-23) | H01 planning and desktop command batches verified through approval, undo, redo and cold reopen. | done |
| SCHEMA-44 | [Isolate external scripts and their effects](#schema-44) | Restricted Windows worker, bounded transfers and input checks exercised on private copies. | done |
| SCHEMA-26 | [3A · Give agents revisioned visual evidence](#schema-26) | Crops match the revision and exclude private neighbours. | done |
| SCHEMA-18 | [3A · Generate and reconcile every workshop output](#schema-18) | Generate the issue from one revision and reconcile each page, list and correction. | done |
| SCHEMA-27 | [Exercise the real Windows application from outside](#schema-27) | [Installed Windows runs](benchmarks/2026-12-24_schema-recovery.md) compare both sheets, reject stale actions and blocked approval, and reopen the saved choice. | done |
| SCHEMA-41 | [4A · Provide engineering assertions and a repair loop](#schema-41) | Freeze task obligations, retain first findings, stop on ambiguity or budget and recheck repaired neighbours after reopening. | done |
| SCHEMA-38 | [Ship a local command line for project jobs](#schema-38) | Installed CLI exercised offline with 17 job contracts, interrupted review, resume and native drawing inspection. | done |
| SCHEMA-24 | [Bound agent context and verify provider compatibility](#schema-24) | Revisioned evidence, bounded context on 500 sheets and offline provider failures checked. | done |
| SCHEMA-36 | Generate the typed engineering SDK | Versioned TypeScript contracts. | done |

</details>

### Agent 2

**B · Projects, catalogue, drawings and editor**

SCHEMA-52 has passed the [upgrade test](guides/testing.md#installed-scripted-replay)
from the [retained 0.1.0 distribution](benchmarks/2026-12-24_schema-recovery.md)
to 0.1.1 in an isolated profile, including rollback and reinstall. Repeat on a clean
standard Windows account during manual acceptance. Preserve both package IDs with each run.

<details>
<summary>Completed work in B</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| SCHEMA-35 | [5B · Close the manual editing and retrofit workflow](#schema-35) | Selection, manual work, blocked writes, failure recovery and reopen pass on KXS, KXP members and linked EWF. Five deep drawing probes pass. | done |
| SCHEMA-42 | [6B · Deliver reviewable visual and engineering artifacts](#schema-42) | The private page bundle binds SVG, print digest, findings and native rows. Pin changes and stale images are covered. | done |
| SCHEMA-52 | [6B · Deliver the Windows installation and upgrade path](#schema-52) | Pinned 0.1.0 to 0.1.1 upgrade, interruption, rollback and offline reinstall pass in isolation. The clean-account run stays in manual acceptance. | done |
| SCHEMA-2 | Describe reusable equipment and its interfaces | Versioned equipment roles, ports and variants. | done |
| SCHEMA-3 | Carry partial briefs through to every pilot equipment type | Unknowns and contradictions preserved. | done |
| SCHEMA-4 | Derive plant alternatives from room requirements | 24 rooms, 23 cooled, one exception. | done |
| SCHEMA-5 | Trace functional requirements to schematic evidence | Functional clauses linked to signals. | done |
| SCHEMA-7 | Explain and validate engineering selections | Selections retain sources and limits. | done |
| SCHEMA-8 | Plan station, cabinet and network capacity | Capacity, reserves and deficits reported. | done |
| SCHEMA-9 | Compose a complete plant without an exact typical | Stable composition across input orders. | done |
| SCHEMA-10 | Generate conductor and terminal detail across boundaries | Cross-cabinet wires and lists agree. | done |
| SCHEMA-14 | Preserve authored work through plant revisions | Manual changes survive proposal replay. | done |
| SCHEMA-16 | Reuse reviewed corrections with explicit consent | Reviewed corrections require consent. | done |
| SCHEMA-17 | Guide a planner through a whole project change | Proposals use the displayed revision. | done |
| SCHEMA-29 | Capture product variants with source evidence | Versioned evidence for variants. | done |
| SCHEMA-30 | [Search the reviewed catalogue in engineering language](#schema-30) | Desktop and agent agree on actuator alternatives and refusals. H01 pump screening preserves the project without a motor rating. | done |
| SCHEMA-31 | [Bind products to compatible graphics and typicals](#schema-31) | Checked exact variants, named pins, ambiguous typicals and linked H01 views after reopen. | done |
| SCHEMA-48 | [Author company and personal symbol libraries](#schema-48) | Source-specific motor graphics, folder shortcuts and native reopen without optional libraries verified. | done |
| SCHEMA-37 | [Manage complete project jobs without a window](#schema-37) | Native project handover, membership history, interrupted publication and restore verified. | done |
| SCHEMA-32 | [3B · Deliver the reviewed product pack and manage updates](#schema-32) | Pin, update and roll back a reviewed pack offline. | done |
| SCHEMA-21 | [3B · Ship editable Swiss starter templates](#schema-21) | Reopen all five drawing pairs in both Swiss profiles. | done |
| SCHEMA-46 | [1B · Exchange standalone and linked projects](#schema-46) | Show losses before export and reconcile external edits without changing the source. | done |
| SCHEMA-47 | [2B · Turn briefs and source documents into project decisions](#schema-47) | Confirm cited facts once and reopen the same room exceptions, unknowns and conflicts. | done |
| SCHEMA-49 | [3B · Edit and version company rules and templates](#schema-49) | Preview an override, migrate one project and restore the previous profile. | done |
| SCHEMA-40 | [4B · Expose the engineering context to scripts and CLI](#schema-40) | Share target-specific coverage, scoped sources, named ports and function references across agent and script reads. | done |
| SCHEMA-33 | [4B · Ship regulation and control examples with both drawing sets](#schema-33) | Bind native function descriptions and commissioning records to plant signals in all ten examples. | done |
| SCHEMA-39 | [4B · Expose high-level plant and drawing operations](#schema-39) | Preflight five native assembly families, compare variants and label points by named port in a reviewed copy. | done |
| SCHEMA-34 | [5B · Expose the planner workflow to desktop agents](#schema-34) | Expose scoped selection, comparison and allowed actions. | done |
| SCHEMA-43 | [6B · Regenerate a project across module boundaries](#schema-43) | Regenerate without overwriting hand edits or unrelated modules. | done |

</details>

### Engineering inputs

Start from the [published sources](reference/schema-norms.md#public-source-register) and original fixtures.
Run available cases immediately. Freeze an independent reference before scoring that case.
Collect only missing evidence. Company-specific inputs are optional for this baseline.

<details>
<summary>Reference data and source checks</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| GEN-13 | Build the public catalogue and reference model | Use the five briefs, public data sheets and two isolated profiles. Hand-author a reference drawing and separate model with device roles, variants, ranges, ports and expected pin groups. Identify unknowns and pin source revisions before comparison. Reuse original template bindings. Keep future customer overlays optional. | open (data) |
| PLANT-D | Freeze independent pilot inputs | Reuse GEN-13 and the H01 replay. Add a conflicting source, protected hand edit, permitted scope and expected point and connection lists authored outside the generator. A second reviewer checks the baseline. Split evaluation families before retrieval. | open (data) |
| PLAN-D | Complete the school schedule and expected decisions | Extend the public R01 schedule and H01 group with 20 matched rooms, four imported rooms, an excluded cooling service, two source revisions and unresolved pump and valve choices. Record expected questions, quantities and blocked outputs independently. Keep unseen variants separate. | open (data) |
| NORM-1 | Confirm applicable editions for the declared scope | Start with the [edition register](reference/schema-norms.md#edition-and-scope-register). Verify the applicable Swiss versions, amendments and contractual scope, including NIV, NIN, cabinet and machinery boundaries. Record access for each normative claim. Continue public checks independently of clause access. | open (data) |
| NORM-1a | Map verified clauses and distinguish Kloxy rules | Extend the [rule evidence](reference/schema-norms.md#rule-evidence) with reviewed edition, exact clause reference, method, scope and severity for each claimed rule. Check DCC to ICC migration and existing designation profiles. Leave unavailable clauses unverified. Keep licensed text outside the repository. | open (data) |
| SCHEMA-D | Complete the independent reference set | Reuse GEN-13, PLAN-D, PLANT-D and DELIVERY-0. Freeze SDK inputs, query scopes, expected error codes, change sets and protected originals independently from scripts. Supply only missing authorised inputs, expected results, acceptance limits and independent variants for the [reference jobs](reference/schematic-integration.md#reference-jobs). Pin versions, reviewers, critical faults, sample sizes and manual baselines before comparison. Keep private files out of the repository. | open (data) |
| SCHEMA-DATA | Freeze the required product and search set | Workstream B derives the variant list from GEN-13 before scoring. Include a pump, valve and actuator, fans, dampers, sensors, room equipment, I/O and bus components across the five jobs. Cover every required role and interface, both wired and bus where specified, a near match and a missing option. Pin required order codes, revisions, sources, redistribution scope, approved mappings and expected results for exact, ambiguous and impossible queries. An independent reviewer validates each entry. Count legacy and unreviewed records separately. | open (data) |

</details>

### Automated verification

Run existing checks on the agreed data. Keep reference answers outside all generation paths.

<details>
<summary>Offline comparisons</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| DRAFT-V | Compare the integrated offline run with the baseline | After DRAFT-8, extend the [matched offline comparison](benchmarks/2026-12-21_checked-draft.md) with the combined task. Preserve the build and input fingerprints, outcomes by case, missing evidence and resource deltas in the existing benchmark reports. Apply the [exit criteria](#release-decision). Reuse the run for diagnostics in PLAN-V and PLANT-V. Both still require independent engineering inputs. | done |
| EFF-4 | Check cache eviction and repeated undo | Run the [desktop replay](reference/schematic-integration.md#office-measurements). On a single-sheet label edit verify unrelated revisions remain intact. Compare cold and evicted results and verify the starting state after 100 edits and undo. Use PERF-4 for CPU and memory ceilings. | open (check) |
| PLAN-V | Replay the planning pilot offline | With PLAN-D, run the [pilot](reference/schematic-integration.md#school-and-heating-group-pilot) from empty and existing projects. Compare expected quantities, unanswered fields, questions, accepted changes and refusals. Use PLANT-V for the connected schematic, EFF and PERF for resource evidence. | open (check) |
| PLANT-V | Replay the integrated change without a provider | With PLANT-D, run the [shared scenario](reference/schematic-integration.md) and the [plant pilot](reference/schematic-integration.md#plant-pilot) on native and linked copies. All valid cases pass and all seeded faults block. Compare a cold rebuild, cancelled run, save, reopen, undo and repeat. Feed the same workload to EFF and PERF. | open (check) |
| GEN-7 | Verify one conventionally wired plant | With GEN-13, generate protection, switching, rails, I/O, cables, terminals, cross references and principle sheets from a fixed model. Compare origins, named endpoints, assignments and bytes on repeat. No new findings. | open (check) |
| GEN-10 | Compare the generated project with the reference | After GEN-7 generate the whole project from the model alone. Compare cabinet, network, plant sheets, states, terminal, cable, parts, point, EDE and bus exports with the frozen reference. Keep object IDs and unmatched endpoints for GEN-14. | open (check) |
| GEN-12 | Verify takeover against the independently entered model | After GEN-13 and bus recovery compare plants, aggregates, stations, points, channels and buses with the independently entered reference. Regenerate from a copy, list unmatched objects and compare differences for GEN-14. | open (check) |
| SCHEMA-SDK | Compare all supported callers and models offline | Workstream A runs SCHEMA-22 through SCHEMA-24, SCHEMA-36 and SCHEMA-38 through SCHEMA-44 after contract freeze. Each supported operation × caller has a positive example or a declared denial. Exercise invalid, stale, revoked, cancelled, repeated and oversized cases. Compare typed outcomes, revision, audit, rollback and resource ceilings. Replay every listed provider with fixed synthetic transcripts. Report any untested capability explicitly. | open (check) |
| SCHEMA-CLI | Verify the installed SDK on independent projects | After SCHEMA-45, SCHEMA-52, SCHEMA-SDK and SCHEMA-D run the installed package on a clean machine without a checkout, provider or desktop process. Exercise all five CH families under both presets from blank, plus supported standalone and linked retrofit copies. Run valid, incomplete, conflict and changed-input cases. Compare reopened identities, paths, preserved edits, artifacts, losses, denial cases and exit codes. Verify the CLI results against independent answers and authorised editor parity. No skipped case or unsupported success. | open (check) |
| SCHEMA-CHECK | Compare content, drawings and desktop behaviour | Workstream A runs SCHEMA-25 through SCHEMA-27 and SCHEMA-29 through SCHEMA-35 on SCHEMA-DATA and the [company profile](reference/schema-norms.md#company-test-standard). Include SCHEMA-46 through SCHEMA-51. Compare all five drawing pairs under both presets, every query, fault, allowed exception and change after reopen. Exercise the packaged UI and image fallback. Count a hidden skip, a wrong automatic match or a silent substitution as failure. Keep this result separate from live model scores. | open (check) |
| SCHEMA-V | Verify the integrated release candidate | After SCHEMA-28, SCHEMA-D, SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-CLI run the extended offline matrix, the [deep local verification](guides/testing.md#verification) and the existing comparison stages on the release candidate. Check SCHEMA-53 and SCHEMA-54 with controlled runs. Reconcile report and source revisions. Every supported valid case passes and each seeded defect is detected for its intended reason. Keep failures and missing results visible. | open (check) |

</details>

### Manual acceptance

An authorised reviewer signs each result. Start with the baseline and references. SCHEMA-R comes last.

<details>
<summary>Planner and trade reviews</summary>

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
| SCHEMA-UI | Review desktop access and visual evidence independently | After SCHEMA-CHECK a planner and a second accessibility client repeat the tasks on a clean Windows profile. On a fresh standard account repeat the [full installation cycle](#schema-52) and retain both package IDs. Compare keyboard and pointer work, accessible object identity, redacted crops, actual page and printed result. Check that a desktop agent can stop before acceptance, a changed project cancels pending work and no additional privileges are granted. Record the scope of OS-level access and residual risks. | open (review) |
| SCHEMA-CLI-R | Review one project transfer and the local permission boundary | After SCHEMA-CLI an independent planner reopens the H01 and L01 drafts in Studio. Trace the fault and compare original, generated and protected changes. Review refusal, normal approval, undo and recovery. A separate reviewer examines the installer, worker limits, local storage, permission revocation and original file integrity on a restricted Windows account. Retain findings and reviewed scope. | open (review) |
| SCHEMA-R | Decide schematic release against all evidence | After SCHEMA-V, SCHEMA-L, SCHEMA-AGENT, SCHEMA-CLI-L and SCHEMA-CLI-P reconcile all rows in the [release decision](#release-decision). A planner and the relevant trade reviewers inspect outstanding differences, verify corrections and record the signed scope against the exact candidate. Any missing mandatory evidence or unresolved blocker keeps this row open. | open (review) |

</details>

### Live model evaluation

Prepare paired runs and exercise offline references now. For live runs use authorised providers and
reviewed tasks. No company account is required. Keep public development runs, independent blind
comparisons and real field evidence distinct. No subscription automation.

<details>
<summary>Authorised model trials</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| AI-10a | Repeat the reviewed baseline and candidate | After AI-10, use matching fixture fingerprints, provider and model with at least two runs per task on each build. Report completions, false accepts and blocks, unnecessary questions, rounds, tool errors, cached and uncached tokens, latency and cost per verified result. Allow zero accepted seeded faults. Reuse the same capture runs for GEN-11. | open (live) |
| GEN-11 | Measure document capture on the three-plant PDF task | Reuse AI-10a. The model extracts the rated power from the attached data sheet, captures exactly three plants and generates their sheets in fewer than ten tool calls. Reopen and compare actual values and origins. Report wrong values and missing sources. | open (live) |
| INT-6 | Compare reviewed blind tasks by family | After INT-6b, run the [paired protocol](#measures) on the blind cases. Publish sample sizes, regressions, verified completions, false accepts and blocks, questions, edits after review, latency, calls, tokens and cost per verified completion. Keep failed runs in the totals. | open (live) |
| PLANT-L | Compare unseen projects with the baseline | After PLANT-V and independent review of the hidden references, reuse AI-10a and INT-6 where comparable. Run only on explicit request. Report results by family with paired trials, review effort and exceptions. A missing review stays unverified. | open (live) |
| SCHEMA-AGENT | Measure products, images and desktop use | After SCHEMA-SDK, SCHEMA-CHECK and SCHEMA-UI use approved models on synthetic copies. Compare structured tools, tools with permitted page crops and an external desktop agent on matched tasks. Include uncertain products, one hidden visual fault and a changed selection. Stop the external agent at the review boundary. Measure correct choices, abstentions, errors, time, calls, bytes, cost and planner intervention by path. No accepted critical faults. Run only with explicit authorisation. | open (live) |
| SCHEMA-CLI-L | Measure an external coding agent from brief to editable project | After SCHEMA-CLI-R and SCHEMA-V use an explicitly authorised coding agent with only the installed SDK, requested brief and approved inputs. The agent writes and repairs its own scripts. Exclude solution scripts, UI automation, repository access and hidden answers. Apply the [paired targets](#measures) to this path separately. Compare first proposals, verified completion, false approvals, questions, retries, commands, tokens, context bytes, elapsed time and cost against the same model with built-in tools where available. Record unsupported comparisons. | open (live) |
| SCHEMA-L | Measure first drafts on additional unseen families | After SCHEMA-V and independent reference review, reuse the [paired protocol](#measures) and prior authorised results where identical. Run only missing comparisons with explicit authorisation and eligible providers. Report per-family evidence for new work and retrofit separately. No automated subscription trials. | open (live) |

</details>

### Release measurements

Use the same builds and inputs for the [office measurements](reference/schematic-integration.md#office-measurements).

<details>
<summary>Office hardware checks</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| PERF-1 | Profile the full app and establish the baseline | Record CPU model, cores, RAM, graphics, power mode, build and fixture. Measure at least three quiet runs of cold and warm open, idle, pan, edit, undo, agent replay, cancellation and save. Report median, tail latency with sample count, CPU seconds, peak private memory, bytes read and written and any available GPU or energy counters. Mark unavailable counters. | open (hardware) |
| PERF-2 | Measure idle CPU and repeated open and close | During 60 seconds after settling, a stationary view without active jobs has no repeating render or model rebuild and averages below 1% total machine CPU for the app tree on the reference profile. After ten open and close cycles, worker and cache counts return to their expected bounds. | open (hardware) |
| PERF-3 | Measure the offline agent burst | During a scripted burst of 100 edits with an agent replay, report queue high-water mark, stale jobs dropped and input latency. The queue stays within its declared limit. A cancelled or old job publishes nothing. Save, undo and accepted edits are never dropped. | open (hardware) |
| PERF-4 | Compare memory and CPU with fixed ceilings | Set explicit per-fixture memory and CPU-time ceilings from PERF-1 before evaluating the candidate. Show before and after for the same build profile and data. Editing a label on one sheet leaves unrelated sheet revisions intact. Eviction and a cold rebuild preserve results. A loop of 100 repeated edits and undo stays within the agreed ceiling. | open (hardware) |
| PERF-5 | Compare KXS and linked EWF with and without an agent | Attach the rebuild and queue overflow negative controls. Publish paired native KXS and linked EWF results for the same work, with and without an offline agent. Verify the existing TEMPO latency budgets, report remaining misses and separate initial conversion from everyday work. | open (hardware) |
| PERF-6 | Verify open, save, lists and kit placement on large projects | Report cold and warm time to usable input (under 1 s), responsiveness during save, changed-sheet counts for lists and EWF, kit placement (under 100 ms on the reference) and follow-up against TEMPO targets. | open (hardware) |
| SCHEMA-CLI-P | Measure the whole coding workflow on office hardware | After PERF-1 and SCHEMA-CLI measure cold start, warm inspect, strict checking, batch generation, render, cancellation, resume and repeat on the same machine. Include all child processes, CPU time, peak memory and I/O. Freeze numeric budgets before the candidate run using PERF-4. Require bounded reads on 500 sheets, zero unaffected sheet rewrites and no retained workers. Enforce the [batch and incremental budgets](reference/engineering-sdk.md#efficiency-acceptance) against per-object calls and a cold rebuild. | open (hardware) |

</details>

### Deferred

MCP needs an explicit decision to resume. Controller code, simulation and web HMI follow
Schema acceptance. The [MCP contract](reference/mcp-contract.md) and
[Studio design](reference/studio.md) define the boundaries. Neither counts towards release.

<details>
<summary>Deferred work</summary>

| Id | Work | Done when | Status |
|---|---|---|---|
| MCP-1 | Define the external contract and threat tests | Review every field and deny undeclared expansion. | idea (code) |
| MCP-2 | Build the local stdio server | Test stdio lifecycle without a provider or listener. | idea (code) |
| MCP-3 | Authenticate the connection to the desktop | Reject wrong peers and sessions before project disclosure. | idea (code) |
| MCP-4 | Add local consent and enforce scope | Enforce explicit scoping, expiry and revocation. | idea (code) |
| MCP-5 | Limit disclosure and record access | Check nested fields, pagination, redaction and retention. | idea (code) |
| MCP-6 | Explain the selected equipment and open decisions | Trace H01 and distinguish command from feedback. | idea (code) |
| MCP-7 | Compare assemblies and preview a planning change | Show impact and conflicts without live changes. | idea (code) |
| MCP-8 | Isolate proposed changes from live documents | Verify every write sink on cancellation and crash. | idea (code) |
| MCP-9 | Accept incomplete facts for planner review | Only local review can confirm facts. | idea (code) |
| MCP-10 | Generate a checked draft from approved choices | Compare scoped results with the built-in path. | idea (code) |
| MCP-11 | Repair only supported findings | Use finding IDs, bounded retries and independent checks. | idea (code) |
| MCP-12 | Apply an approved revision once from the desktop | Only local approval can apply a reviewed diff. | idea (code) |
| MCP-13 | Package and configure the supported clients | Test signed setup without changing providers. | idea (code) |
| MCP-14 | Bound resource use and cancellation | Bound reconnects, resource use and cancellation. | idea (code) |
| MCP-15 | Automate security and engineering regression cases | Exercise the full acceptance matrix. | idea (code) |
| MCP-V | Run the offline release comparison | Compare fixtures, builds, storage modes and failures. | idea (check) |
| MCP-P | Establish permitted use for each client | Unverified access terms keep the client disabled. | idea (review) |
| MCP-R | Review the security and installation boundary | Review installation, rights, privacy and revocation. | idea (review) |
| MCP-L | Verify subscription operation and useful results | Use only explicitly initiated, authorised trials. | idea (live) |
| STUDIO-1 | Translate reviewed intent into executable functions | Preserve source and revision links. | idea |
| STUDIO-2 | Generate and check one controller target | Pin toolchain and verify diagnostics. | idea |
| STUDIO-3 | Generate a web HMI from typed bindings | Test editable bindings, commands and feedback. | idea |
| STUDIO-4 | Verify the complete plant workflow | Verify controller, simulation and HMI on one revision. | idea |

</details>

## Release calculation

Use the [scoring rules](reference/schema-verification.md#release-calculation).
For each area, record passed and required cases, missing evidence and the candidate.
Offline development tests, public examples and blind trials have separate denominators.

## Measures

Apply the [paired evaluation](reference/schema-verification.md#measures). Target 95%
first-pass for repeats, 90% for unfamiliar feasible attempts, a median of at most 30 minutes
to independent acceptance for repeats and zero accepted seeded critical faults. Use at least
20 distinct feasible jobs per group across the five families and two attempts per job per build.
Score the primary and coding paths separately. Keep timeouts and feasible refusals in the denominator.
Require a verified completion in each family and no drop against the paired baseline. See the [offline results](benchmarks/2026-12-22_schema.md) for measured scope.

## Release decision

Require zero pending implementation rows and a complete evidence set for the same candidate.
The [independent decision](reference/schema-verification.md#release-decision) follows
27/27 accepted areas. Sign SCHEMA-R last. A missing or stale result stays open.

## Implementation checks

[H01](#first-project) · [Project integrity](#step-1) · [Requirements](#step-2) · [Company standard](#step-3) · [Assisted design](#step-4) · [Editor](#step-5) · [Delivery](#step-6)

## First project

<details>
<summary>H01 from brief to native handover</summary>

Start the [manifest regression](../kloxy/crates/kxcli/tests/it/manifest.rs) in step 1.
Use the same partial H01 input for both paths. Complete the drawing assertions in step 4.
Run the case again on the installed application in step 6.

1. Start in an empty output root. Discover the installed capabilities. Initialise a native school
   project with the [CH profile](reference/schema-norms.md#company-test-standard). Read the
   German heating brief and write [a small script](reference/sdk-contract.md#script-example).
2. Leave pump power and valve actuation open. Verify the planning run leaves the starter sheet empty.
   Request a preview of both views explicitly. The affected selection is
   incomplete. Show the source and the one decision that unblocks it. No invented product,
   protective device, feedback contact or verified verdict.
3. Supply the reviewed input variant. Change a script input. Verify the affected set and new values while preserving existing IDs.
   Reject a bundled preset substituted for the script. Generate an editable principle and electrical
   drawing on a private revision. Trace the run indication from the contact through terminals
   to the expected I/O point. Compare findings, images, lists and changed IDs after a cold reopen.
4. Inject a command echo in place of feedback. Require a failing test with the right endpoint.
   Correct the script using the approved evidence, rerun and preserve a manual terminal move.
   An unchanged repeat produces no new objects or edits. A lost response causes no duplicate write.
5. Reopen in Studio, review the exact diff and test decline, accept, undo and redo. Repeat on a
   saved retrofit with a concurrent manual change. The original stays intact until review.
6. Hand over a [native copy](reference/engineering-sdk.md#script-independent-handover).
   Reopen it without the job or scripts. Edit the same kinds of objects as in a hand-drawn
   project, save, reopen and let a fresh agent inspect the changed project from its native data.

Build from the [shared project model](reference/architecture.md#native-project-ownership).
Keep independent expectations outside generation. Check the inventory, [script types](reference/kloxy.d.ts)
and [KXS schema](reference/kxs.schema.json) after merging changes to their inputs.
Exercise `the_type_file_follows_the_registers` and `the_schema_file_follows_the_types`
including the `2-10V` choice. Capture the first displayed result before repair.

</details>

## Step 1

<details>
<summary>Project integrity and exchange</summary>

**Recover a project.** Keep the [review pipe](reference/engineering-sdk.md#approve-or-discard-a-running-manifest)
and optional native history. Terminate the test worker during staging and again during publication.
Recover either the old revision or the entire approved new one. Copy outside the job
directory, remove the disposable source, then [edit the copy](../kloxy/crates/kxcli/tests/it/native.rs)
with undo, redo, save and cold reopen.

**First changes in order**

1. Extend the [manifest regression](../kloxy/crates/kxcli/tests/it/manifest.rs) and
   [project membership tests](../kloxy/crates/kxcore/tests/it/ki/public_planning/heating_job.rs).
   Record the source file digests, membership IDs and base revision. Compare a successful
   batch with a second-call failure and revocation after preview on the same inputs.
2. Reuse the [approval check](../kloxy/crates/kxcli/src/control.rs) and the
   [native publication path](../kloxy/crates/kxcore/src/plant/jobs/membership.rs).
   Keep the workspace as the single writer. Validate permission and revision again at
   publication. Test interruption on either side of the write using a child process
   synchronised at known boundaries. Avoid timing-dependent sleeps.
3. Restart in a fresh process. Verify absent or complete output for a new copy and
   old or complete new state for an update. Retry after a lost response and check
   for one applied change. Compare a private archive restore with ordinary handover.
4. Run the same edit through the [format registry](../kloxy/crates/kxadapter/src/registry.rs).
   Keep format-specific loss reporting and relinking in the adapters. Repeat with a
   moved link and a conflicting external edit before accepting the exchange.

### SCHEMA-23

**Enforce one transaction across SDK, tools and scripts.**
Structured heating calls and QuickJS share a host transaction with per-call permission checks and
cancellation. After SCHEMA-22 test typed operations, structured calls, bounded QuickJS scripts and
allowed desktop commands on the same task and revision. Resolve permissions per nested call
including generic dispatch. Preview a batch on a private copy. Reject invalid IDs, stale approval,
revoked rights, out-of-scope reads and file or network effects. Cancel, exhaust limits and inject
failure mid-batch without live changes. Apply once with planner approval, audit, undo, redo and
reopen across adapters.

### SCHEMA-44

**Isolate external scripts and their effects.**
After SCHEMA-23 and SCHEMA-36 implement the [job
boundaries](reference/sdk-contract.md#revision-and-permission-boundaries) in the shared host
and restricted worker. Validate the exact import graph before execution. Bound time, memory,
output, tools and cancellation. Deny undeclared files, escaping links, network, shell, automatic
triggers and privilege expansion. Instrument KXP immediate saves, companion files, linked originals
and caches. Prove no live writes on error, interrupted execution, forged scope, rights revocation
or a hostile project.

### SCHEMA-37

**Manage complete project jobs without a window.**
Start from [workspace creation](../kloxy/crates/kxcore/src/plant/pages.rs) and SCHEMA-19.
Integrate SCHEMA-22 and SCHEMA-23 for the approved operations. Initialise a native project with a
pinned profile. Expose project metadata, history and drawing membership to typed scripts. The
native host stages membership changes by stable ID and publishes a separate KXP/KXS copy. Native
scripts attach a host-selected standalone drawing, rename and detach by ID with session undo and
redo. Only private archives carry recoverable KXP and KXS history.
Verify ordinary copies exclude superseded content and exercise the 1A transaction across both modes. Preserve standalone files. Stage existing projects through adapters. Validate
manifests, relative paths, source revisions, collision handling, move, copy, restore and
interrupted work. Show that a planner can reopen the result without the script.

### SCHEMA-46

**Exchange standalone and linked projects.**
Extend SCHEMA-19 and SCHEMA-37 at the format registry. Offer native open, conversion and explicit
exchange export. Show the supported operations and object-level losses before writing. Preserve
unchanged bytes and unknown content where the adapter promises preservation. Keep originals
untouched on refusal or failure. Detect a moved link and a simultaneous external edit. Compare,
relink or decline without silently replacing a newer file. Exercise standalone and linked EWF,
native KXS and the test adapter with the same edit, interruption and cold reopen. Reserve the
independent MacSchema check for DELIVERY-3.

</details>

## Step 2

<details>
<summary>Requirements, tools and catalogue</summary>

**Run jobs and select products.** Verify the shared order-code search on the integrated build.
Test conflicting codes in both orders. Replay malformed, truncated and duplicate calls through
the [provider adapters](../kloxy/crates/kxai/tests/transport.rs) without dispatching a partial batch.
Use one scope and saved revision for both clients.

### SCHEMA-38

**Ship a local command line for project jobs.**
Use SCHEMA-22 and package the [CLI](reference/engineering-sdk.md#local-workflow), versioned
declarations, examples and offline type checker. Integrate SCHEMA-36 and SCHEMA-37. Native open and
copy with optional drawing rename use ProjectDraft. Enable script execution only through SCHEMA-44.
Support explicit project selection, [manifest builds](reference/engineering-sdk.md#multi-file-windows-heating-jobs), previews, draft
runs, resume, machine-readable output, help, interruption and documented exit codes. Exercise the
installed binary and paths containing spaces or non-ASCII characters with no developer environment.
Register later capabilities as they land. Exercise every [job operation](reference/sdk-contract.md#job-operations)
through discovery, typed input, help and machine errors. Cover preview, test, validate, render,
diff, resume, discard and restore with the owning packages. Check previous-client compatibility
and refuse unsupported versions. SCHEMA-45 runs the complete contract on the installed build.

### SCHEMA-24

**Bound agent context and verify provider compatibility.**
After SCHEMA-22 connect [context](../kloxy/crates/kxcore/src/ai/context.rs) to revisioned
object, connection, source, example and decision queries. Provide a compact overview, paged details
and changed objects only. Compare fresh and cached results on 500 sheets. Declare model
capabilities for structured calls, images and streaming. Replay recorded synthetic replies for each
supported provider, including partial calls, invalid units, retries, cancellation, timeouts,
poisoned source text and unavailable capabilities. No implicit provider switch or duplicate edit.

### SCHEMA-47

**Turn briefs and source documents into project decisions.**
Use SCHEMA-3, SCHEMA-23 and SCHEMA-24. Accept a German request, an authorised PDF and a room
schedule through the same typed proposal as manual entry. Keep source revision, page or row,
original units and edited values. Treat document text as data. Show unsupported pages and
conflicting claims. Group questions by blocked output and let the user defer or exclude a choice.
Preview quantities, alternatives, capacity and affected sheets before promoting a reviewed option.
Persist the decision in KXP. Reimport the school schedule with four matched rooms and one
renumbering. Keep 24 rooms, 23 cooling demands and the protected exception. Verify the three-plant
PDF task, changed rating, unknown pump power and missing valve signal after reopen.
Apply the [decision policy](reference/engineering-agent.md#decision-policy) to an empty project,
two plausible groups and an explicitly selected group. Distinguish a missing required role
from a role with missing fields. Keep independent outputs available when a choice is deferred.

### SCHEMA-30

**Search the reviewed catalogue in engineering language.**
After SCHEMA-29 share one indexed query across desktop and agent. Test order codes, aliases, German
abbreviations, units, typos and the [actuator
request](reference/schema-norms.md#product-selection-case). Explain ranking, conflicts, gaps and
one useful clarification. Return alternatives without binding on ambiguity. Require exact match or
explicit refusal on the frozen queries. Distinguish verified products from legacy guesses. Measure
warm and cold queries offline.
Exercise [delegated pump selection](reference/engineering-agent.md#pump-selection-without-circular-prerequisites)
with a documented duty and unknown motor rating. Compare a reviewed candidate, several feasible
variants and no coverage. Keep preliminary search separate from confirmed equipment binding.

### SCHEMA-48

**Author company and personal symbol libraries.**
Use the shared equipment type and port identities from SCHEMA-2. Ship a default tree and support
creating, naming, moving, copying and removing personal folders. Keep source, licence, version,
equipment class, representation and user grouping distinct. Create a local symbol with named ports
and a preview. Reference it from several folders. Bind one motor to two compatible graphics via
SCHEMA-31 and reject a visually similar incompatible one. Moving a folder or removing a shortcut
must preserve placed devices. Reopen on a second machine with a missing optional library. Preserve
the pinned drawing and explain any unavailable replacements.

### SCHEMA-31

**Bind products to compatible graphics and typicals.**
After SCHEMA-29 extend [article resolution](../kloxy/crates/kxcore/src/docs/articles.rs), symbol
classes and typicals. Match function, view, verified port/pin map, signal span, direction and
supply. Electrical preview resolves named pins on the selected sheet against the exact version and
function. ProjectDraft pins reviewed sources and checks electrical and linked principle placements
after reopening a native copy. Resolve alternatives across source, personal and company views.
Eliminate first-match selection for unresolved groups. Test two motor drawings for one device, a
distinct actuator, swapped Y/U, absent pin, different bus variant, stale source and equal-looking
incompatible symbol. Recheck electrical and principle views after reopen.

</details>

## Step 3

<details>
<summary>Company standard and outputs</summary>

**Bind templates and outputs.** Freeze the reviewed product list before scoring. Deliver H01 first, then all five families in
Standard and Compact. Compare named objects after rollback and reopening offline. Use the
[engineering checks](reference/schema-verification.md#verification-handoff) for independent observations.

### SCHEMA-32

**Deliver the reviewed product pack and manage updates.**
After SCHEMA-30 and SCHEMA-31 import the SCHEMA-DATA manifest incrementally. Supply a versioned
local pack, original symbol and typical links, provenance, customer overrides and offline search.
Pin projects to a revision. Diff a changed data sheet, withdrawn product, substitute and
conflicting company override before migration. Revalidate dependent points, terminals, lists and
drawings. Test rollback, offline reopen, missing files and identical reimport. Report every
uncovered role.

### SCHEMA-21

**Ship editable Swiss starter templates.**
Start from the [public briefs and sheet presets](reference/schema-norms.md#start-a-project).
Load the [company test standard](reference/schema-norms.md#company-test-standard). Use existing
KXS drawings, catalogue bindings and profile selection. Supply exact range handling and the first
H01 pair early to SCHEMA-29 and SCHEMA-20. H01 is available as a private desktop copy with linked
principle and electrical sheets, independent run indication and a manual edit replay test. All five
training copies include process and field views in both presets. Complete the reviewed catalogue
links and conflict comparison. Preserve exact source ranges through planning, including the [2–10 V
case](reference/schema-norms.md#from-brief-to-drawing). Offer a copy for local changes, show
conflicts and keep older projects pinned. Integrate SCHEMA-9, SCHEMA-10 and SCHEMA-12. Verify both
presets, reopen, an unsupported interface and a repeat without duplicate objects.

### SCHEMA-49

**Edit and version company rules and templates.**
Build on SCHEMA-21 and SCHEMA-32. Copy the CH baseline into a company profile. Edit naming,
sheet settings, defaults, typicals and approved rule overrides without changing the distributed
baseline. Show the effective source and version, lock, permitted exception and affected objects.
Compare the same project in Standard and Compact. Preview an upgrade, reject a forbidden override,
apply an allowed change once and restore the previous version. An unrelated project stays pinned.
Test profile export and import in a fresh configuration before DELIVERY-7.

### SCHEMA-26

**Give agents revisioned visual evidence.**
After SCHEMA-24 reuse the editor and print renderers for an overview and bounded crops with page,
object IDs, scale, revision and before/after links. Mask unrelated content before disclosure. Test
clipped labels, wrong junction dots, occlusion, stale crops, adjacent confidential objects and
unavailable images. Reconcile visual observations with geometry and connectivity. Never infer
electrical continuity or approve issue from pixels. Measure render time, bytes and cancellation.

### SCHEMA-18

**Generate and reconcile every workshop output.**
After SCHEMA-11 through SCHEMA-14 generate the supported issue package from one approved revision.
Preview the pages and lists. Block stale or incomplete issue, retain the previous issue and
publish the corrected revision with its change record. Independently compare drawing PDF, cabinet,
materials, cables, terminals, I/O, registers, EDE, function descriptions, test records and revision
changes. Trace each supported row to a source and revision. Flag missing, stale, extra and
unverified outputs. Exercise the approved NORM profile, a legitimate recorded exception and an
invalid forced issue. A bypass never earns a verified result. Reimport the EDE and trace an
as-built correction from the changed point to its terminal, drawing and replacement list.

</details>

## Step 4

<details>
<summary>Assisted design and repair</summary>

**Generate and check both drawings.** Use the [starter placement and wiring](../kloxy/crates/kxcore/src/plant/jobs/starter/examples.rs)
from [jobs](../kloxy/crates/kxcore/src/plant/jobs.rs) with resolved assemblies.
Run the [first project](#first-project) and every [control case](reference/schema-norms.md#control-and-drawing-cases).
Trace `H01.PU001.R01` through the terminal to E0. Verify the returned point, device,
port and sheet IDs. Keep one altered terminal protected. An SDK spelling fix alone cannot
pass the engineering repair test.

The [native verification command](reference/engineering-sdk.md#check-a-saved-engineering-example) reports the saved evidence and remaining obligations. Keep controller commissioning and release acceptance separate.

### SCHEMA-40

**Expose the engineering context to scripts and CLI.**
Private H01 and native KXP scripts share revision-bound planning queries and the desktop channel
tracer. Use SCHEMA-24 and SCHEMA-36 to project the [scoped graph](reference/sdk-contract.md#query-design) into overview, resolve, trace,
search, explain, readiness and impact queries. Include versions, units, provenance, missing edges,
conflicting sources and changed objects. Accept stable references across renames and reject
ambiguous tags. Demonstrate one grouped question, exact versus approximate products, independent
feedback and a 500-sheet incremental query. Prove permission filtering and parity with the built-in
agent on identical scope. Compare [readiness by target](reference/engineering-agent.md#shared-decision-result)
with the legacy electrical query, explicit principle and electrical targets, a partial read
and an unsupported target. Check the same blockers and evidence coverage before pagination.

### SCHEMA-25

**Check the company standard and control evidence independently.**
Use the [CH cases](reference/schema-norms.md#control-and-drawing-cases) and SCHEMA-11, 13 and
18. Resolve rule, applicability, source, revision, severity and observed object or endpoint.
Distinguish company policy, manufacturer limits and reviewed clauses. Compare process, control,
I/O, wiring, printed output and handover after reopen. Exercise each valid case, missing evidence
and a single targeted fault. An unavailable check stays visible and blocks the affected verified
claim. Add the SCHEMA-21 drawings when available.

### SCHEMA-33

**Ship regulation and control examples with both drawing sets.**
After SCHEMA-21 and SCHEMA-31 bind the [control
cases](reference/schema-norms.md#control-and-drawing-cases) to functional descriptions, plant
points, actual paths and test records in both profiles. Expose the company profile, source, locks,
proposal, missing sequence and affected contracts. Demonstrate a changed control clause, device
substitution and wired-to-bus change. Preserve local overrides and keep text-only evidence
unverified. Reuse SCHEMA-25 findings.

### SCHEMA-39

**Expose high-level plant and drawing operations.**
After SCHEMA-36 and SCHEMA-37 compose existing planning and generation APIs behind the [typed
script example](reference/sdk-contract.md#script-example). H01 supports a typed assembly
preview from the bound brief. Native scripts stage planning additions and proposed facts in
batches. Complete with SCHEMA-21, SCHEMA-31 and SCHEMA-33 across all five families. Cover rooms,
equipment, alternatives, exact products, point functions, I/O, principles and electrical sheets in
batches. Support explicit fine edits by scoped ID and named port. Test key reuse, partial input,
missing choices and protected work. No coordinate scripting required for standard assemblies.
Check the [intended process and control paths](reference/engineering-agent.md#engineering-checks)
before placement. Return eligible partial work and name unsupported generation separately.

### SCHEMA-41

**Provide engineering assertions and a repair loop.**
After SCHEMA-25, SCHEMA-36 and SCHEMA-38 run typed local tests for requirements, topology, physical
continuity, I/O, layout and issued data. Compare against frozen expectations outside script
control. Report [actionable failures](reference/sdk-contract.md#machine-results-and-repair)
with field paths, object IDs, revisions and sources. Add bounded repairs for supported findings.
Test a correct refusal, false pass, empty suite, changed requirement, repeated fault, budget stop
and stale repair. Revalidate neighbours and cold results.

### SCHEMA-50

**Run a whole project request in the built-in agent.**
Compose SCHEMA-24, SCHEMA-39 through SCHEMA-41 and SCHEMA-47 into the planner conversation.
Replay the [intake cases](reference/engineering-agent.md#planner-experience) before choosing
a drawing route. Require zero premature writes through typicals, copy, scripts or delegated
drawing. A precise label edit still works. Do not ask again for a delegated decision or known fact.
Resolve scope and revision, retrieve only relevant authorised examples and facts, explain the
proposed sequence and collect blocking choices together. Preview both views, checks and changes on
a private revision. Record the initial result before automatic repair. Bound retries, time and
context. Stop on ambiguity, repeated failures, revoked rights or unavailable tools. Offer decline,
resume or a fresh comparison after a manual edit. Only the planner can approve the exact change.
Run H01 and a changed L01 without a prepared script. Compare against independent expectations.
Prove an unapproved example, another project's data and hidden answers never enter retrieval.

</details>

## Step 5

<details>
<summary>Desktop editing and native parity</summary>

**Edit and test in Windows.** Expose selection ID, revision, allowed actions, focus and comparison controls before
running the [Windows driver](../kloxy/tools/desktop-access.ps1). Cancel a route with
Escape, start another wire and inject a late result from the first route. Neither wire may
change. Choose a channel from the box menu and verify its point and list row after undo,
redo and reopen.

### SCHEMA-34

**Expose the planner workflow to desktop agents.**
After SCHEMA-17 add stable accessible roles, names, automation IDs, focus order and keyboard
commands to the explorer, decisions, catalogue, drawing selection, comparison and findings. Provide
a bounded, synchronised object and connection inspector for the canvas. Announce selection,
revision, busy state, errors and allowed actions. Reuse normal desktop commands and permissions.
Expose no hidden objects or privileged automation endpoints. Test keyboard-only work and changed
zoom with SCHEMA-27.

### SCHEMA-35

**Close the manual editing and retrofit workflow.**
Use SCHEMA-14, SCHEMA-17, SCHEMA-31 and SCHEMA-34. Complete keyboard and pointer journeys for
symbol editing, folder changes, placement, pins, wire routing, cross-sheet references, renumber,
copy, conflict resolution and protected edits. Exercise an unsaved edit during a proposal, save
failure, recovery, undo, redo and reopening through KXS, KXP and EWF. Render only affected sheets.
Verify active selection, no lost work, matching lists and bounded memory on dense projects.

### SCHEMA-27

**Exercise the real Windows application from outside.**
Start after SCHEMA-17 and complete with SCHEMA-34. Drive a packaged build in an isolated user
session through Windows UI Automation and keyboard input. Cover open copy, select, inspect, query
product, propose, compare both sheets, defer, cancel, resume and inspect a reopened result. Record
the accessible tree, focus and redacted evidence on failure. Test DPI, language, wrong window,
stale selection, blocked approval and cancellation. Avoid internal IPC and coordinate-only
assertions.

### SCHEMA-51

**Compare native results across authoring paths.**
After SCHEMA-35, SCHEMA-39 and SCHEMA-50 make the same reviewed change by hand, with the built-in
agent and with a self-contained SDK job. Check the visible desktop path with SCHEMA-27 up to review.
Hand over ordinary KXP/KXS copies outside the job, remove disposable scripts and disconnect the
provider. Reopen each copy, move a terminal, add a wire, undo, redo, save and reopen. Compare native
object types, device roles, named pins, connectivity, editable geometry, lists and printed result.
Match independent creations by engineering role. Require stable IDs within each project. Allow
documented provenance and layout differences only where the profile permits them.

### SCHEMA-20

**Automate the complete release comparison.**
Extend SCHEMA-1 alongside development. Finish after SCHEMA-2 through SCHEMA-19, SCHEMA-21 and
DRAFT-8. Drive the desktop and built-in agent operations on copies through production entry points.
Compare expected, first displayed, repaired, saved and reopened results. Include cancellation,
bounded reads on 500 sheets and injected missing evidence. Emit one report linking independent
findings, costs where available and the original matrix outcomes. Preserve unresolved fields for
SCHEMA-28. Execute each [development identity](reference/schema-verification.md#verification-handoff)
across five families, four scenarios, three storage contexts and two callers. Replace each pending
entry only with its actual observation. Run the ten CH sets separately. Reject a skipped case,
stale report, empty comparison or false success. Keep the authored SDK results separate.

</details>

## Step 6

<details>
<summary>Installation, performance and evaluation</summary>

**Regenerate and verify delivery.** Deliver the review bundle and three-way comparison before testing the installed runner.
Move one terminal, change a specification, decline the change, accept a fresh proposal
and repeat after restart. Check the two Studio substitutes. Ingest [CLI records](../kloxy/crates/kxcli/tests/it/transcript.rs)
and independent evidence. Finish SCHEMA-45 before SCHEMA-28. A clean binary copy alone
does not exercise an installer upgrade.

### SCHEMA-42

**Deliver reviewable visual and engineering artifacts.**
After SCHEMA-18, SCHEMA-26 and SCHEMA-38 expose render, inspect and diff results for an explicit
private revision. Bind page regions, finding IDs, schematic objects, list rows and print evidence.
Test a rotated sheet, missing font, clipped text, stale image, changed pin and unchanged neighbour.
Export bounded previews and a portable draft review bundle. Verify that no final issue, external
transfer or hidden sheet disclosure occurs.

### SCHEMA-43

**Regenerate a project across module boundaries.**
Extend SCHEMA-14, SCHEMA-23, SCHEMA-37 and SCHEMA-39. Native script copies check the reviewed
preview against the executed script and staged KXP. Track script keys, authored overrides,
dependency digests, template versions and generated origins. Compute the three-way diff, publish
recoverable draft revisions and support one reviewed apply, undo and redo. Exercise concurrent
owners, duplicate requests, cancellation, deleted parts, no-op reruns and restart. Run [Studio
contract tests](reference/sdk-contract.md#studio-extension-boundary) with two substitutes.
Preserve unknown module data and reject partial publication across modules.

### SCHEMA-52

**Deliver the Windows installation and upgrade path.**
Prepare a test package for SCHEMA-27. Finish with SCHEMA-38 and SCHEMA-43. Deliver a versioned
Windows distribution containing Studio, CLI, worker, declarations, examples, approved data,
templates and offline help. Check component compatibility and package integrity before activation.
In an isolated profile exercise first launch, paths with spaces, offline use, upgrade from
the previous supported version, migration preview, interruption, rollback and reinstall.
Keep user libraries, projects, settings and history recoverable. Reject a mismatched worker
before running a job. Give the resulting package identity to SCHEMA-45. Repeat this cycle
on a clean Windows standard account during SCHEMA-UI manual acceptance.

### SCHEMA-45

**Automate the installed coding agent workflow.**
Start the [first project](#first-project) with SCHEMA-38 and the H01 operations. Complete after
SCHEMA-36 through SCHEMA-44 and SCHEMA-52. Drive the packaged CLI from an independent process with only
documented commands, generated types and permitted inputs. Test blank start, saved retrofit,
editing a script, failure and correction, cold reopen in Studio, rollback, repeated run, version
upgrade and offline reinstall. Emit machine-readable results for SCHEMA-28. Keep scripted replay,
human review and actual agent trials distinct.

### SCHEMA-53

**Keep large projects responsive on office hardware.**
Profile SCHEMA-24, SCHEMA-26, SCHEMA-35 and SCHEMA-43 from the first H01 run. Use PERF-1 to
set the [office budgets](reference/schematic-integration.md#office-measurements) before tuning.
Instrument sheet reads, dirty regions, rewrites, cache size, queue depth and child processes.
Remove idle redraws, cancel obsolete jobs and bound caches. Batch room work and recompute only
affected dependencies. Compare cold and warm output on 500 sheets with a full rebuild. Include
an edit burst, repeat undo, linked EWF, cancellation and restart. Fix overruns and retain a
regression per cause. Reserve the independent machine run for PERF-2 through PERF-6 and SCHEMA-CLI-P.

### SCHEMA-54

**Capture and compare independent agent attempts.**
Instrument SCHEMA-20, SCHEMA-45 and SCHEMA-50 at the caller boundary. Keep the answer key
outside the agent session. Record task, build, path, model, tool and profile versions, attempt,
initial draft, first displayed result, corrections, final verdict, usage, elapsed time and failures.
Redact private content. Compare paired builds by family with the [scoring rules](reference/schema-verification.md#measures).
Exercise correct abstention, unnecessary refusal, timeout, a repaired first miss and an accepted
critical fault using offline fixtures. Reject duplicate attempts and leakage from retrieval.
Send misses back to the owning feature with a separate public regression. Reserve fresh unseen
cases for the next comparison. A recorded replay never supplies a live result.

### SCHEMA-28

**Calculate release coverage and prevent false passes.**
Extend SCHEMA-20 after SCHEMA-22 through SCHEMA-27 and SCHEMA-29 through SCHEMA-54. Implement the
[release calculation](reference/schema-verification.md#release-calculation) in the existing
comparison report. Record expected and executed identities, evidence links, revision, path,
performance and model metrics. Inject a missing profile, stale render, duplicate run, empty product
role, unreviewed clause and a skipped or failed trial. Verify the affected row stays open. The
calculation runs with incomplete evidence before the first acceptance run.

Connect [the scorer](../kloxy/crates/kxcore/tests/it/listen/release.rs) to actual observations
from the runners and reviewers. Keep an empty run at zero. Match each case to the frozen candidate
and validate evidence links. Reject unknown or duplicate IDs and missing package mappings.
Keep the immutable test definition separate from changing progress and signatures. A status update
alone must neither invalidate matching observations nor prove a pass. Changing a requirement,
input or build must invalidate affected evidence. Demonstrate the transition from a missing result
to 27 accepted areas with sign-off pending, then a separately recorded SCHEMA-R. Use synthetic
records for this test only. Never let an agent or the reporter sign its own results.

</details>

## After Schema

[Studio](reference/studio.md#first-end-to-end-example) reuses the approved plant IDs, points,
versions and change transaction. Step 6 tests these boundaries using substitute modules.
After Schema acceptance, carry the same pump and a missing-feedback fault through four separate deliveries.

1. **STUDIO-1** · Convert reviewed language into typed functions with units, timing, interlocks,
   alarms, source links and expected traces. Block generation when the delay or signal is unknown.
2. **STUDIO-2** · Map that behaviour and I/O to one declared controller target. Build and test
   with the pinned toolchain, show diagnostics at the source and preserve reviewed local changes.
3. **STUDIO-3** · Bind an editable web HMI to the same points. Check command rights, measured
   state, stale data and alarm acknowledgement. Steps 2 and 3 can share recorded inputs.
4. **STUDIO-4** · Simulate normal, delayed and missing feedback, compare traces across modules,
   repeat without duplicates and change only the delay. Verify on the target before a site claim.
   Measure the one-day software goal independently of Schema time.

MCP remains deferred by decision. Expanding the catalogue beyond the agreed manifest requires a
new coverage count. Qualify each new format against the adapter tests before advertising support.

## Engineering agent

**Independent project.** The [project guide](reference/engineering-agent.md) defines the
behaviour and the [implementation order](reference/engineering-agent.md#implementation-iterations).
Use these tables for EAG status. The Schema queue, holds, evidence and 27-area score
apply only to Schema. Neither project waits for the other's sign-off or earns credit
from its status. Reuse tested host operations and verify them on the agent candidate.

### Agent implementation

Finish each iteration with code review, tests and a single gated merge before starting the next.
Follow the prerequisites in each linked package. Mark a code row
`done` after review, passing tests and merge. This leaves independent acceptance open.

| Id | Work | Done when | Status |
|---|---|---|---|
| EAG-01 | [Build an isolated replay](reference/engineering-agent.md#eag-01) | Run a synthetic brief from a clean checkout and record the first result, failures and unchanged source revision. | done |
| EAG-02 | [Resolve scope and access](reference/engineering-agent.md#eag-02) | Identify new work, selected equipment and ambiguous scope without a write or disclosure. | done |
| EAG-03 | [Reconcile cited inputs](reference/engineering-agent.md#eag-03) | A brief, data sheet, room list and correction produce traceable decisions that survive reopen. | done |
| EAG-04 | [Evaluate requested outputs](reference/engineering-agent.md#eag-04) | Distinguish missing roles, missing facts, incomplete reads and unavailable generation for each output. | done |
| EAG-05 | [Guide the next decision](reference/engineering-agent.md#eag-05) | Ask only a consequential question, remember delegated and deferred choices and continue independent work. | done |
| EAG-06 | [Recommend equipment](reference/engineering-agent.md#eag-06) | Reuse installed variants or propose compatible candidates with evidence, alternatives and remaining limits. | done |
| EAG-07 | [Check the design before placement](reference/engineering-agent.md#eag-07) | Catch a missing function or invalid path before placing anything in the affected branch. | done |
| EAG-08 | [Generate a private proposal](reference/engineering-agent.md#eag-08) | Return editable linked views or an explicit partial result. Every agent drawing route enforces the same prerequisites. | done |
| EAG-09 | [Verify, repair and resume](reference/engineering-agent.md#eag-09) | Detect physical and layout faults, bound repairs and preserve a manual edit through revalidation and reopen. | done |
| EAG-10 | [Deliver the built-in conversation](reference/engineering-agent.md#eag-10) | A planner can take an unscripted request from a blank or existing project to comparison and resume in the editor. | done |
| EAG-11 | [Deliver the coding-agent workflow](reference/engineering-agent.md#eag-11) | A coding agent can discover the contract and produce the same decisions and editable proposal using the local SDK. | done |
| EAG-12 | [Assemble the agent candidate](reference/engineering-agent.md#eag-12) | Produce a reproducible candidate, replay matrix and evidence export for both callers across all five families. | done |

### Agent acceptance

Start EAG-A01 separately from development. Keep reviewers independent of the implementation.
Use the [acceptance procedure](reference/engineering-agent.md#evaluation) and attach evidence
to the corresponding row. Only EAG-R records the final agent decision.

| Id | Work | Done when | Status |
|---|---|---|---|
| EAG-A01 | [Freeze independent cases](reference/engineering-agent.md#eag-a01) | Freeze inputs, answer keys, fault severity, allowed questions and budgets before scoring. | open (data) |
| EAG-A02 | [Verify decisions offline](reference/engineering-agent.md#eag-a02) | All expected scopes, decisions, blockers and allowed questions match. No invented fact or premature edit. | open (check) |
| EAG-A03 | [Review engineering correctness](reference/engineering-agent.md#eag-a03) | Every valid control passes and every seeded fault is caught at its intended stage and object. | open (review) |
| EAG-A04 | [Verify change control](reference/engineering-agent.md#eag-a04) | No unauthorised change, lost manual edit or duplicate write on either caller. | open (check) |
| EAG-A05 | [Accept both workflows](reference/engineering-agent.md#eag-a05) | Both callers deliver equivalent decisions, checked editable drafts and reviewable differences for every agreed case. | open (review) |
| EAG-A06 | [Measure unseen attempts](reference/engineering-agent.md#eag-a06) | Meet the frozen quality and time targets separately on both callers. Keep failed attempts in the count. | open (live) |
| EAG-R | [Decide agent acceptance](reference/engineering-agent.md#eag-r) | Record a signed decision for one candidate. Any missing or failed prerequisite keeps acceptance open. | open (review) |

## References

Use these for technical details. Assignments, status and acceptance live on this page.

| I want to… | Start here |
|---|---|
| Design the engineering agent | [Project guide](reference/engineering-agent.md) · [Skill prototype](guides/kloxy-schematic-planning/SKILL.md) · [Implementation handoffs](reference/engineering-agent.md#implementation-iterations) |
| Understand the data model | [Architecture](reference/architecture.md) · [Plant context](reference/plant-context.md) · [KXS](reference/kxs.schema.json) · [EWF](reference/ewf-format.md) |
| Run a script | [CLI commands](reference/engineering-sdk.md) · [Handover without scripts](reference/engineering-sdk.md#script-independent-handover) · [Editor scripts](reference/agent-scripts.md) |
| Extend the SDK | [Contract and planned API](reference/sdk-contract.md) · [Studio](reference/studio.md) |
| Check a drawing | [Swiss cases and sources](reference/schema-norms.md) · [Integration cases](reference/schematic-integration.md) |
| Run checks | [Testing](guides/testing.md) · [Test data](guides/test-data.md) · [Measurement reports](benchmarks/) |
| Assess a release | [27 criteria](#release-table) · [Evidence and scoring](reference/schema-verification.md) |

## Updating the plan

Update EAG rows only in the [agent register](#engineering-agent). Keep implementation,
acceptance and final decision distinct. Link each ID to its checks in the [project guide](reference/engineering-agent.md).
Keep EAG IDs out of the Schema stages, generated counts and release table.

The [stage tables](#stages) hold the only Schema status rows. Keep IDs stable. For new Schema work add a unique `SCHEMA-…` row with four fields
(`Id | Work | Done when | Status`), its dependencies and a testable outcome. Put long
implementation checks under [implementation checks](#implementation-checks). Assign each new code ID to a step and each affected
[release area](#release-table). Keep evidence separate.

Use `open`, `active` or `unclear` with the section tag in parentheses, e.g. `active (code)`.
Tags are `code`, `data`, `check`, `review`, `live` and `hardware`. Use `done` after acceptance,
`dropped` for cancelled work and `idea` for [deferred work](#deferred).

Reconcile changes with `main`. From the repository root, refresh the summary above and check the document.

```sh
node kloxy/tools/docs.mjs --write
node kloxy/tools/docs.mjs
```

## Decisions and history

Keep [guides](guides/) and [references](reference/) current. Git records completed work and
earlier plans. Keep archived sources needed by [decisions](decisions/) or guides out of the work queue.
Archived files retain their original language and carry `status: archived` and a one-line English
`summary`. Keep dates and progress reports in Git. Code comments describe behaviour.

Record a decision in `decisions/YYYY-MM-DD-<slug>.md` with a title and status
(`open`, `accepted`, `superseded` or `rejected`). Include context, decision and consequences.
For open questions give options and a recommendation. To replace an accepted decision,
add a new one with `supersedes` and mark its predecessor with `superseded-by` and
`status: superseded`. Regenerate the summary after decision changes.
