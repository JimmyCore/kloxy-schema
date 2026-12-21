---
id: SCHEMA
prefixes: DRAFT AI EFF DELIVERY GEN INT NORM PERF PLAN PLANT MCP STUDIO
title: Kloxy Schema work packages
status: active
---

# Kloxy Schema work packages

**One project, two agents.** Deliver a checked schematic from a partial brief or an existing
installation. Keep manual work intact and prove that another planner can reopen and change the issue.
Use this file on `main` for ownership, prerequisites, acceptance criteria and status.

| Owner | First handoff | In parallel |
|---|---|---|
| [Agent 1](#agent-1) | DRAFT-1 pins the baseline, then SCHEMA-1 publishes a valid H01 circuit and a faulty counterpart. | Verify real connections, repairs, page quality, exchange and delivery. |
| [Agent 2](#agent-2) | DRAFT-2 connects planner approval to the task. DRAFT-3 supplies candidate interfaces. | Build the catalogue, plant variants, generator and desktop workflow. |

## Handoff for parallel work

Take the first unfinished row in your section whose inputs are available. Keep ongoing work with
its owner. Check `main` before editing. Change only your row and refresh the generated summary with
`node kloxy/tools/docs.mjs --write`. Coordinate changes to shared files before touching them.

- Pin the baseline before merging behaviour changes. Agent 2 owns the planning and generation
  commands. Agent 1 owns proposal checks, repair and replay. Sequence registry and generated
  declarations with the operation that changes them.
- Agent 1 uses DRAFT-2 for repairs and DRAFT-4 for the combined replay. Agent 2 supplies
  SCHEMA-2 interfaces for process checks and waits for SCHEMA-6 before composing the whole plant.
- Use existing drawings for early layout tests. Agent 2 hands off SCHEMA-9 and SCHEMA-10 for
  wiring and layout verification, then SCHEMA-14 for repairs. Agent 1 runs the integrated comparison
  after Agent 2 finishes the project workflow.

[Inputs](#engineering-inputs) · [Automated checks](#automated-verification) · [Human review](#manual-acceptance) ·
[Model trials](#live-model-evaluation) · [Hardware](#release-measurements) · [Release](#release-decision)

The [blueprint](../reference/architecture.md) defines module boundaries. Use the
[shared test cases](../reference/schematic-integration.md) for both workstreams.
[MCP is on hold](#deferred). PLC software, web HMI and controller simulation remain in
[Studio](../reference/studio.md#after-schematic-acceptance). They do not gate schematic delivery.

## Stages

### Agent 1

**Verification, drawing quality and delivery.** Pin the first draft before other changes affect the
measured path. Use SCHEMA-1 fixtures for checks while the planning handoff is being integrated.

| Id | Work | Done when | Status |
|---|---|---|---|
| DRAFT-1 | Capture the first draft and a reproducible baseline | Extend the [offline agent tests](../../kloxy/crates/kxcore/tests/it/ki/messlatte.rs) and [effort report](../../kloxy/crates/kxagents/src/effort.rs). Pin the starting build, inputs, scripted replies, permitted scope and independent expected endpoints before changing behaviour. Capture the first submission, pre-display repairs and first displayed proposal at the actual task events. Record an independent review only when supplied. Keep refusals, timeouts and unavailable readings. Tests catch a hidden retry, a skipped task and a missing review counted as success. | open (code) |
| SCHEMA-1 | Define executable coverage for complete plants | Extend the existing [integration cases](../reference/schematic-integration.md) with a versioned test matrix for the [reference jobs](../reference/schematic-integration.md#reference-jobs). Record each required role, connection, permissible open end, protected edit, output and expected refusal independently of generation. Fail the test on a missing case, hidden skip or duplicate identity. Keep the development and blind inputs separate. | open (code) |
| DRAFT-5 | Show the evidence behind each proposal finding | Extend the [proposal checks](../../kloxy/crates/kxcore/src/ai/proposal.rs) so the planner and agent can trace a finding to its source, object IDs, expected and observed values and permitted next action. Distinguish failed, verified and unverified obligations. Test a swapped return with equal counts, wrong hydraulic branch, missing point, covered reference and missing render data. A manual override remains visible and cannot count as verified success. | open (code) |
| DRAFT-6 | Correct one unambiguous feedback connection | After DRAFT-2 and DRAFT-5, expose the [existing bus repair](../../kloxy/crates/kxcore/src/ai/repair.rs) and support one wrong signal endpoint in the proposed wiring. Require a unique authorised destination from the approved requirement. Verify actual pin continuity, channel and neighbours after correction. A second possible endpoint, changed permission, protected wire or repeated failure stops the repair. Test discard, undo and a no-op retry. | open (code) |
| DRAFT-7 | Correct a covered reference without changing connectivity | After DRAFT-5 and the DRAFT-6 interface, use [rendered evidence](../../kloxy/crates/kxcore/src/ai/readability.rs) to reposition one generated label within the proposal. Cover rotated and crowded examples. Verify the new rendering, unchanged nets, manual coordinates and neighbouring labels. If no position is safe or render data is missing, report the object for review. Use the same per-task repair budget and stop on a repeated finding. | open (code) |
| DRAFT-8 | Automate the complete task through production entry points | After DRAFT-1 through DRAFT-7, extend the shared replay for both starts on native KXS and linked EWF copies. Drive approval via the desktop command and the agent via registered tools. Exercise the [acceptance cases](../reference/schematic-integration.md#acceptance-cases), including interrupted work, save, reopen and a repeat. Fail the test if a helper supplies the reviewed intent, candidate list, repair or passing verdict in place of the production path. | open (code) |
| SCHEMA-6 | Verify water and air paths through complete branches | After SCHEMA-1 and SCHEMA-2 extend the [principle graph](../../kloxy/crates/kxsdk/src/principle/graph.rs) across equipment and sheet continuations. Follow ports, branches, flow evidence, mixing and isolation states where defined. Identify the affected branch and source on wrong-side sensors, reversed ports, crossed media, disconnected sections and ambiguous direction. Preserve intentional open ends. Compare fresh and incremental traces after a change. | open (code) |
| SCHEMA-12 | Lay out and route complete drawing sets | After SCHEMA-1 extend [sheet planning](../../kloxy/crates/kxsdk/src/plant/sheet_plan.rs) and [routing](../../kloxy/crates/kxsdk/src/wiring/autolayout.rs) for grouped equipment, page breaks, spare areas, potential rails, continuation references, labels and company layouts. Integrate SCHEMA-9 and SCHEMA-10. Test dense and rotated examples on both sheet kinds. Compare deterministic routes, crossings and page use. Preserve manual anchors and report unsatisfied constraints. | open (code) |
| SCHEMA-11 | Check physical continuity independently of the generator | Start with SCHEMA-1 and the existing requirement checks. After SCHEMA-10 compare actual named pins, required and forbidden paths, point identities and channel or bus assignments in a reopened copy against independent expectations. Link findings to sheet, object and source. Reject a bypass, swapped equal-type destinations, missing conductor, wrong station and a label-only connection despite matching counts. Preserve the supported switching checks. | open (code) |
| SCHEMA-13 | Verify readability in the editor and on issued pages | After DRAFT-7 and SCHEMA-12 extend [readability checks](../../kloxy/crates/kxcore/src/ai/readability.rs) to printed PDF scale, clipping, text and symbol collisions, ambiguous line crossings, terminal labels, references and title blocks. Test intentional junctions, valid near misses, long names and missing fonts. Compare object geometry and rendered pages. Preserve the [warning policy](../decisions/2026-12-08-layout-rules-warn.md) for manual drawing. | open (code) |
| SCHEMA-15 | Repair related findings without weakening the brief | After DRAFT-6, DRAFT-7 and SCHEMA-11 through SCHEMA-14 add bounded proposals for a missing required component, incompatible article, cross-sheet endpoint and displaced group. Reuse the existing repair budget and the original obligations. Recheck electrical, process, layout and neighbouring work after every step. Stop on ambiguity, protected work, uncertain sizing, repeated failure or loss of permission. Compare a cold rebuild. | open (code) |
| SCHEMA-18 | Reconcile every workshop and handover output | After SCHEMA-11 through SCHEMA-14 extend existing release comparisons across drawing PDF, cabinet, materials, cables, terminals, I/O, registers, EDE, function descriptions, test records and revision changes. Trace each supported row to a source and revision. Flag missing, stale, extra and unverified outputs. Exercise the approved NORM profile, a legitimate recorded exception and an invalid forced issue. A bypass never earns a verified result. | open (code) |
| SCHEMA-19 | Recover interrupted changes and exchange existing projects | After SCHEMA-14 and SCHEMA-18 exercise native, standalone and linked EWF copies through the shipping registry. Cover takeover, a missing symbol, conflicting external edits, interrupted writes, recovery, version upgrade, unrepresentable data and fallback to the previous issue. Verify unrelated bytes, hand edits, identity mapping and loss reports. Run the same supported operations through the test adapter. Fix uncovered recovery paths without a second writer. | open (code) |
| SCHEMA-20 | Automate the complete release comparison | Extend SCHEMA-1 alongside development. Finish after SCHEMA-2 through SCHEMA-19 and DRAFT-8. Drive the desktop and built-in agent operations on copies through production entry points. Compare expected, first displayed, repaired, saved and reopened results. Include cancellation, bounded reads on 500 sheets and injected missing evidence. Emit one report linking independent findings, costs where available and each [release decision](#release-decision). Test that a skipped case, stale report or false success prevents closure. | open (code) |

### Agent 2

**Planning, catalogue and generation.** Connect the existing planning preview to the task review.
Start catalogue work while the baseline is prepared. Give Agent 1 a usable output fixture early.

| Id | Work | Done when | Status |
|---|---|---|---|
| DRAFT-2 | Connect planner approval to the actual drawing task | Use the existing planning handoff from the desktop for new work and an existing drawing. Show sources, scope, blockers and protected edits. The authorised host retains [reviewed requirements](../../kloxy/crates/kxcore/src/ai/requirements.rs) before generation. Omit the agent's optional expectations, resume the task and still reject an omitted link. Changed evidence requires renewed review. A document or agent cannot approve its own facts. Preserve standalone placement tasks. | open (code) |
| DRAFT-3 | Find compatible examples from the current project and company | Extend [assembly selection](../../kloxy/crates/kxcore/src/ai/assemblies.rs) through the existing comparable query. Derive candidates, interfaces, permissions and affected objects in the host. Return scoped IDs, source revisions, reasons and missing choices. Test a lookalike command output, a valid feedback input, a bus alternative, a protected edit and no match. Exclude unrelated clients and blind fixtures. Compare a paged read and a cold rebuild on the 500-sheet fixture. | open (code) |
| DRAFT-4 | Use the selected variant in generation | After DRAFT-2 and DRAFT-3, show wired and bus alternatives with actual point, channel, sheet and manual edit impacts. Carry the chosen source and revision through [GEN preview](../../kloxy/crates/kxcore/src/ai/tools/engineering.rs) and apply. Reject a stale or substituted choice. Resolve the single contradictory signal once, resume without asking again and leave unrelated open work untouched. Explain unsupported variants before any edit. | open (code) |
| SCHEMA-2 | Describe reusable equipment and its interfaces | Extend [catalogue plant types](../../kloxy/crates/kxcatalog/src/plant_type.rs) and [typicals](../../kloxy/crates/kxcatalog/src/typical.rs) with the missing versioned links between equipment roles, technical ranges, media ports, pins, variants, point roles, articles and approved examples. Cover pumps, valves, fans, dampers, sensors and room devices. In the catalogue editor show missing or incompatible links before publication. Test migration, replacement and pinned project versions. | open (code) |
| SCHEMA-3 | Carry partial briefs through to every pilot equipment type | After SCHEMA-2 extend [planning](../../kloxy/crates/kxproject/src/planning/mod.rs), [promotion](../../kloxy/crates/kxproject/src/planning/requirements.rs), tables and capture beyond the pump and mixing valve. Resolve equipment by stable role and profile. Preserve original units, cited alternatives, deferred decisions and exclusions through paste, import, correction and reopen. Test a renamed type, contradictory document revision, missing rating and repeated promotion with no duplicates. | open (code) |
| SCHEMA-4 | Derive plant alternatives from room requirements | After SCHEMA-3 extend the school case from room counts to served zones, equipment, point demand and quantities. Compare an individual and a shared solution using approved profiles. Show assumptions, missing design inputs, effort and cost differences where supplied. Ask once for a common choice. Verify 24 assigned rooms, 23 cooled, one preserved exception and no invented devices or firm order quantities. | open (code) |
| SCHEMA-5 | Trace functional requirements to schematic evidence | After SCHEMA-2 extend [feedback roles](../../kloxy/crates/kxproject/src/feedback.rs) to documented enable conditions, interlocks, operating states, setpoints, alarms and dependent signals for the reference jobs. Retain text-only descriptions. Show missing, conflicting and unsupported clauses. Changing only a documented delay updates affected records and test obligations without moving wires. Never report controller behaviour as tested from text. | open (code) |
| SCHEMA-7 | Explain and validate engineering selections | After SCHEMA-2 and SCHEMA-3 extend [equipment selection](../reference/plant-context.md#equipment-selection) with reviewed project inputs, units and bounded calculation or lookup methods for the supported pump, valve, feeder, protection, switching and cable choices. Show inputs, source version, applicable range, alternatives and uncovered checks. Exercise boundary values, conflicting tables, missing load or cable data and a changed rating against independent results. No extrapolation or automatic safety approval. | open (code) |
| SCHEMA-8 | Plan station, cabinet and network capacity | After SCHEMA-2 extend [assignment](../../kloxy/crates/kxplc/src/assign.rs) from individual demands to a provisional station, module, cabinet, terminal, supply and bus plan. Use explicit profile limits and reserves. Compare wired and bus variants. Preserve locked assignments, detect overload, duplicate addresses, incompatible channels and unavailable capacity. Report remaining demand and show the changed parts list. | open (code) |
| SCHEMA-9 | Compose a complete plant without an exact typical | After SCHEMA-4 through SCHEMA-8 and DRAFT-4 extend the [generator](../../kloxy/crates/kxsdk/src/plant/generate.rs) to connect compatible reviewed subassemblies by role and interface across plants and sheets. Test an unseen combination with no exact match. Reject a visually similar incompatible group. Missing evidence stops only dependent work and is visible in coverage. Reordered inputs yield the same identities, connections and origin records. | open (code) |
| SCHEMA-10 | Generate conductor and terminal detail across boundaries | After SCHEMA-8 and SCHEMA-9 complete supported panel, field and bus paths from device pin through conductor, terminal, jumper and continuation to the specified destination. Bind cores, reserves, shields, references and ports where documented. Keep an unverified bundled link distinct from known individual pin assignments. Compare drawings, terminal and cable lists for a shared return, repeated local tag and cross-cabinet connection. | open (code) |
| SCHEMA-14 | Preserve authored work through plant revisions | After SCHEMA-9 and SCHEMA-10 extend [regeneration](../../kloxy/crates/kxsdk/src/plant/regenerate.rs) across device substitutions, wired-to-bus changes, deleted branches, readdressing and revised company templates. Preview old, proposed and protected values. Retain moved terminals, deleted parts and unaffected overrides. Reject stale inputs. Verify cancellation, one local undo, redo, reopen and zero additional changes on repeat. | open (code) |
| SCHEMA-16 | Reuse reviewed corrections with explicit consent | After SCHEMA-1 and DRAFT-1 connect [corrections](../../kloxy/crates/kxagents/src/corrections.rs) to desktop review. Preview a redacted before and after example, save it locally on request, match by compatible roles and versions, explain reuse and support deletion after restart. Promotion to a company library needs separate approval. Test revoked rights, obsolete templates, cross-client isolation, exclusion of blind tasks and no implicit model training. | open (code) |
| SCHEMA-17 | Guide a planner through a whole project change | After DRAFT-8 and SCHEMA-14 through SCHEMA-16 connect the existing project explorer, planning table, both drawings, I/O, checks and issue preview by stable selection. Show one prioritised decision list with affected objects and evidence. Allow keyboard navigation, defer, resume, compare, accept or discard by valid scope. Test a partial failure, manual edit during agent work and reopening without repeated questions. Keep native actions available offline. | open (code) |

### Engineering inputs

Arrange these inputs with the project and trade owners early. Use synthetic cases for development.

| Id | Work | Done when | Status |
|---|---|---|---|
| GEN-13 | Supply the company catalogue and reference model | Provide the approved hand-drawn sample, independent model, company typicals, device profiles, equipment ranges and expected pin groups. Pin versions and list uncovered variants before comparing generated results. | open (data) |
| PLANT-D | Supply reviewed pilot inputs | Reuse GEN-13. Supply an authorised reference plant, equipment variants, sources with one contradiction, owner decisions, an independent expected point and connection list, protected edits and the allowed scope. Separate development and blind projects before retrieval. | open (data) |
| PLAN-D | Prepare independent reference inputs | Reuse PLANT-D and GEN-13. Supply an authorised schedule, company defaults, pump and valve choices, one conflicting revision and a reference list of expected questions, overrides, quantities and blocked outputs. Keep blind evaluation projects out of examples. | open (data) |
| NORM-1 | Provide licensed sources and applicable editions | The trade owner confirms access, scope and editions for IEC 81346-1 and -2, IEC 61082-1, IEC 61355-1, IEC 60617, EN 60204-1, IEC 60445, NIV/SN 411000 and VDI 3814 where applicable. Record the agreed document classification, including the DCC to ICC transition. | open (data) |
| NORM-1a | Map rule IDs to verified clauses | After NORM-1, prepare `docs/reference/norm-rules.md` with edition, clause, method, scope and default severity per rule. Resolve discrepancies with secondary sources and mark unverified coverage explicitly. Keep licensed text outside the repository. | open (data) |
| SCHEMA-D | Complete the independent reference set | Reuse GEN-13, PLAN-D, PLANT-D and DELIVERY-0. Supply only missing authorised inputs, expected results, acceptance limits and independent variants for the [reference jobs](../reference/schematic-integration.md#reference-jobs). Pin versions, reviewers, critical faults, sample sizes and manual baselines before comparison. Keep private files out of the repository. | open (data) |

### Automated verification

Run existing checks on the agreed data. Keep reference answers outside all generation paths.

| Id | Work | Done when | Status |
|---|---|---|---|
| DRAFT-V | Compare the integrated offline run with the baseline | After DRAFT-8, run the matched synthetic cases on the pinned baseline and candidate. Preserve the build and input fingerprints, outcomes by case, missing evidence and resource deltas in the existing benchmark reports. Apply the [exit criteria](#release-decision). Reuse the run for diagnostics in PLAN-V and PLANT-V. Both still require independent engineering inputs. | open (check) |
| EFF-4 | Check cache eviction and repeated undo | Run the [desktop replay](../reference/schematic-integration.md#office-measurements). On a single-sheet label edit verify unrelated revisions remain intact. Compare cold and evicted results and verify the starting state after 100 edits and undo. Use PERF-4 for CPU and memory ceilings. | open (check) |
| PLAN-V | Replay the planning pilot offline | With PLAN-D, run the [pilot](../reference/schematic-integration.md#school-and-heating-group-pilot) from empty and existing projects. Compare expected quantities, unanswered fields, questions, accepted changes and refusals. Use PLANT-V for the connected schematic, EFF and PERF for resource evidence. | open (check) |
| PLANT-V | Replay the integrated change without a provider | With PLANT-D, run the [shared scenario](../reference/schematic-integration.md) and the [plant pilot](../reference/schematic-integration.md#plant-pilot) on native and linked copies. All valid cases pass and all seeded faults block. Compare a cold rebuild, cancelled run, save, reopen, undo and repeat. Feed the same workload to EFF and PERF. | open (check) |
| GEN-7 | Verify one conventionally wired plant | With GEN-13, generate protection, switching, rails, I/O, cables, terminals, cross references and principle sheets from a fixed model. Compare origins, named endpoints, assignments and bytes on repeat. No new findings. | open (check) |
| GEN-10 | Compare the generated project with the reference | After GEN-7 generate the whole project from the model alone. Compare cabinet, network, plant sheets, states, terminal, cable, parts, point, EDE and bus exports with the frozen reference. Keep object IDs and unmatched endpoints for GEN-14. | open (check) |
| GEN-12 | Verify takeover against the independently entered model | After GEN-13 and bus recovery compare plants, aggregates, stations, points, channels and buses with the independently entered reference. Regenerate from a copy, list unmatched objects and compare differences for GEN-14. | open (check) |
| SCHEMA-V | Verify the integrated release candidate | After SCHEMA-20 and SCHEMA-D run the extended offline matrix, the [deep local verification](../guides/testing.md#verification) and the existing comparison stages on the release candidate. Reconcile report and source revisions. Every supported valid case passes and each seeded defect is detected for its intended reason. Keep failures and missing results visible. | open (check) |

### Manual acceptance

An authorised reviewer signs each result. Start with the baseline and references. SCHEMA-R comes last.

| Id | Work | Done when | Status |
|---|---|---|---|
| DELIVERY-0 | Approve the pilot baseline | A planner signs the expected changes on sheets 100, 102 and 104, protected edits and exceptions for Mehrzweckhalle Nord, a legacy copy and two contrasting profiles. A second planner repeats the baseline and records time, corrections and export differences. | open (review) |
| AI-10 | Review benchmark references | An independent engineer checks the expected result, seeded fault, valid counterpart and allowed questions per task, including the three-plant PDF case. Record reviewer and version before setting any review flag. | open (review) |
| INT-6b | Review the blind cases independently | An engineer reviews the starting files, expected endpoints, protected edits, questions and seeded faults for all three families. Freeze the reviewed versions and fingerprints before any provider comparison. | open (review) |
| PLAN-R | Have a planner validate the workflow | After PLAN-V a planner enters a partial brief, defers a choice, imports the room list and verifies the impact of a late change. Record wrong assumptions, repeated questions, time to first useful draft, correction minutes and time to acceptance against the same manual input. Share the report with PLANT-R. | open (review) |
| PLANT-R | Review the first delivered schematic independently | With PLANT-D and PLANT-V, have a planner review both views and the I/O list against the original sources. Record missed requirements, wrong assumptions, layout corrections and actual minutes before approval. Reuse GEN-14 and DELIVERY evidence where the revision and scope match. | open (review) |
| GEN-14 | Review physical wiring and project differences | An electrical planner reviews GEN-7, GEN-10 and GEN-12 differences against the original installation, including routes between plants, conductor pin assignments and equipment suitability. Record accepted exceptions and send reproducible defects to the owner. | open (review) |
| NORM-9 | Review the reference project and release findings | After NORM-1a an experienced electrical planner reviews the drawing, valid exceptions and false positives. Record object IDs, corrections and the clean rerun. Route confirmed rule defects to implementation with a failing example before sign-off. | open (review) |
| DELIVERY-2 | Run the profile pilot in the desktop app | After DELIVERY-0 the planner finds a rule and its source, previews exact objects, resolves a locked value, applies, undoes and reopens. Compare the drawing and settings with the approved baseline. | open (review) |
| DELIVERY-3 | Approve workshop output and MacSchema exchange | With an agreed rule set, confirm the faulty case blocks issue and the authorised exception is recorded. A panel builder compares lists, sheets and revision report. Reopen the native project and verify the exchange copy in MacSchema. Record losses. | open (review) |
| DELIVERY-4 | Accept the company ventilation typical | With GEN-13, add a sensor, move a terminal and regenerate twice. Check both views, I/O, cables, terminals, the preserved hand edit and deliberate conflict. Repeat gives zero edits. Check the bus variant and workshop release. | open (review) |
| DELIVERY-6 | Verify target import, commissioning and as-built revision | After workshop and plant review, the integrator imports EDE and follows a field point through terminals, channel, BACnet, function description, HMI binding and test. Correct and retest on site. Approve the new issue and reopen both revisions. | open (review) |
| DELIVERY-7 | Repeat setup with a second company | Time setup against the 15-minute limit. Reproduce the reference issue, interrupt a save and reconcile an offline change after reopen. Compare effort and corrections with DELIVERY-0. | open (review) |
| SCHEMA-R | Decide schematic release against all evidence | After SCHEMA-V and SCHEMA-L reconcile all rows in the [release decision](#release-decision). A planner and the relevant trade reviewers inspect outstanding differences, verify corrections and record the signed scope against the exact candidate. Any missing mandatory evidence or unresolved blocker keeps this row open. | open (review) |

### Live model evaluation

Run only with explicit authorisation, reviewed fixtures and permitted accounts. No subscription automation.

| Id | Work | Done when | Status |
|---|---|---|---|
| AI-10a | Repeat the reviewed baseline and candidate | After AI-10, use matching fixture fingerprints, provider and model with at least two runs per task on each build. Report completions, false accepts and blocks, unnecessary questions, rounds, tool errors, cached and uncached tokens, latency and cost per verified result. Allow zero accepted seeded faults. Reuse the same capture runs for GEN-11. | open (live) |
| GEN-11 | Measure document capture on the three-plant PDF task | Reuse AI-10a. The model extracts the rated power from the attached data sheet, captures exactly three plants and generates their sheets in fewer than ten tool calls. Reopen and compare actual values and origins. Report wrong values and missing sources. | open (live) |
| INT-6 | Compare reviewed blind tasks by family | After INT-6b, run the [paired protocol](#measures) on the blind cases. Publish sample sizes, regressions, verified completions, false accepts and blocks, questions, edits after review, latency, calls, tokens and cost per verified completion. Keep failed runs in the totals. | open (live) |
| PLANT-L | Compare unseen projects with the baseline | After PLANT-V and independent review of the hidden references, reuse AI-10a and INT-6 where comparable. Run only on explicit request. Report results by family with paired trials, review effort and exceptions. A missing review stays unverified. | open (live) |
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
  A passing sample establishes only the measured scope. Preserve [interaction budgets](../archive/tempo.md) and use
  [release measurements](#release-measurements) for hardware acceptance.

Use the [blind evaluation protocol](../benchmarks/2026-12-18_int-offline.md#live-acceptance).
Before comparing builds, separate blind families and near copies from development and retrieval.
Use at least two runs per task and build with the same model, inputs and permitted answers.
Require zero accepted seeded faults, at least one verified feasible completion per family and
no drop in the overall verified completion rate against the paired baseline. Keep unavailable
results explicit. Report results for each family separately.

## Release decision

Close the schematic scope only when both implementation sections and every required evidence row
except SCHEMA-R itself are accepted for the same candidate. SCHEMA-R is the final independent decision.
Keep editor and built-in agent results separate. A successful offline run establishes only the
tested operations. It cannot replace live evaluation, workshop approval or field checks.

- Every supported valid case passes after reopen. Each seeded fault fails for its intended reason.
  No protected edit is lost. Repeating the request adds nothing. Exchange losses are reported.
- Check the workshop package in MacSchema, the corrected field revision and both company profiles.
  Include rule coverage, resource measurements and first-pass results against the agreed targets.
- Identify the build, fixture, catalogue, rule and profile revisions, expected and actual outcomes,
  reviewer and limitations. Reuse matching evidence. Rerun affected checks after a change.
- Give a new implementation gap its own row and failing case. Keep the original check open until
  verified. A skipped case, a forced approval or a missing result cannot count as a pass.
