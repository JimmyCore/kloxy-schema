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
| [Agent 1](#agent-1) | Use the DRAFT-8 H01 replay. Share the valid circuit and its faulty counterpart for SCHEMA-1. | Verify real connections, repairs, page quality, exchange and delivery. |
| [Agent 2](#agent-2) | Publish equipment interfaces and expected quantities with SCHEMA-2. Use the H01 pair for integration. | Build the catalogue, plant variants, generator and desktop workflow. |

Start now with the [Swiss public baseline](../reference/schema-norms.md). No customer files,
external partner or live installation are needed to develop, run offline tests or prepare
model comparisons. Use the two synthetic office profiles and independently authored variants.

## Handoff for parallel work

Take the first unfinished row in your section whose inputs are available. Keep ongoing work with
its owner. Check `main` before editing. Change only your row and refresh the generated summary with
`node kloxy/tools/docs.mjs --write`. Coordinate changes to shared files before touching them.

DRAFT-1 through DRAFT-7 provide the baseline, planner approval, variant selection, findings
and targeted repairs. The [offline comparison](../benchmarks/2026-12-21_checked-draft.md)
includes the [H01 replay](../../kloxy/crates/kxcore/tests/it/listen/feedback.rs) for DRAFT-8.
It checks the principle connection, PLC assignment and relay contacts as separate requirements.

- Agent 1 owns independent expected paths, fault mutations and comparisons. Agent 2 owns
  editable drawings and template bindings for the [five briefs](../reference/schema-norms.md#five-original-briefs).
  Keep expected answers outside the generator. Never import public test cases as blind inputs.
- Agent 1 owns proposal checks, repair and replay. Agent 2 owns planning and generation.
  Update the command registry and generated declarations with the operation that changes them.
- Agree on object IDs, expected endpoints and evidence for the H01 pair. Agent 1 uses the
  SCHEMA-2 interfaces for process checks. Agent 2 waits for SCHEMA-6 before composing the whole plant.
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

**Verification, drawing quality and delivery.** Use the same plant and endpoint identities for
the replay and the coverage matrix. Derive expected results independently of the generator.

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
| SCHEMA-20 | Automate the complete release comparison | Extend SCHEMA-1 alongside development. Finish after SCHEMA-2 through SCHEMA-19, SCHEMA-21 and DRAFT-8. Drive the desktop and built-in agent operations on copies through production entry points. Compare expected, first displayed, repaired, saved and reopened results. Include cancellation, bounded reads on 500 sheets and injected missing evidence. Emit one report linking independent findings, costs where available and each [release decision](#release-decision). Test that a skipped case, stale report or false success prevents closure. | active (code) |

### Agent 2

**Planning, catalogue and generation.** Start the catalogue and room inputs in parallel with
the H01 replay. Give Agent 1 a usable output fixture early.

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
| SCHEMA-21 | Ship editable Swiss starter templates | Start from the [public briefs and sheet presets](../reference/schema-norms.md#start-a-project). Use existing KXS drawings, catalogue bindings and profile selection. Build original principle and electrical examples for the five jobs. Preserve exact source ranges through planning, including the [2–10 V case](../reference/schema-norms.md#from-brief-to-drawing). Offer a copy for local changes, show conflicts and keep older projects pinned. Integrate SCHEMA-9, SCHEMA-10 and SCHEMA-12. Verify both presets, reopen, an unsupported interface and a repeat without duplicate objects. | open (code) |
| SCHEMA-14 | Preserve authored work through plant revisions | After SCHEMA-9 and SCHEMA-10 extend [regeneration](../../kloxy/crates/kxsdk/src/plant/regenerate.rs) across device substitutions, wired-to-bus changes, deleted branches, readdressing and revised company templates. Preview old, proposed and protected values. Retain moved terminals, deleted parts and unaffected overrides. Reject stale inputs. Verify cancellation, one local undo, redo, reopen and zero additional changes on repeat. | done |
| SCHEMA-16 | Reuse reviewed corrections with explicit consent | After SCHEMA-1 and DRAFT-1 connect [corrections](../../kloxy/crates/kxagents/src/corrections.rs) to desktop review. Preview a redacted before and after example, save it locally on request, match by compatible roles and versions, explain reuse and support deletion after restart. Promotion to a company library needs separate approval. Test revoked rights, obsolete templates, cross-client isolation, exclusion of blind tasks and no implicit model training. | done |
| SCHEMA-17 | Guide a planner through a whole project change | After DRAFT-8 and SCHEMA-14 through SCHEMA-16 connect the existing project explorer, planning table, both drawings, I/O, checks and issue preview by stable selection. Show one prioritised decision list with affected objects and evidence. Allow keyboard navigation, defer, resume, compare, accept or discard by valid scope. Test a partial failure, manual edit during agent work and reopening without repeated questions. Keep native actions available offline. [Desktop navigation](../reference/plant-context.md#inspect-one-change-in-studio) is implemented. Verify the combined flow with bounded repairs once SCHEMA-15 lands. | active (code) |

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
| SCHEMA-D | Complete the independent reference set | Reuse GEN-13, PLAN-D, PLANT-D and DELIVERY-0. Supply only missing authorised inputs, expected results, acceptance limits and independent variants for the [reference jobs](../reference/schematic-integration.md#reference-jobs). Pin versions, reviewers, critical faults, sample sizes and manual baselines before comparison. Keep private files out of the repository. | open (data) |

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
| SCHEMA-V | Verify the integrated release candidate | After SCHEMA-20 and SCHEMA-D run the extended offline matrix, the [deep local verification](../guides/testing.md#verification) and the existing comparison stages on the release candidate. Reconcile report and source revisions. Every supported valid case passes and each seeded defect is detected for its intended reason. Keep failures and missing results visible. | open (check) |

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
| SCHEMA-R | Decide schematic release against all evidence | After SCHEMA-V and SCHEMA-L reconcile all rows in the [release decision](#release-decision). A planner and the relevant trade reviewers inspect outstanding differences, verify corrections and record the signed scope against the exact candidate. Any missing mandatory evidence or unresolved blocker keeps this row open. | open (review) |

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
KLOXY_CANDIDATE. Its scope remains four development runs.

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

Report the public engineering baseline separately from a client installation. A company pilot
is optional for the product comparison. Source checks, offline regressions, hardware measurements
and authorised model trials can use the public baseline. A named customer, physical field or
commissioning claim needs evidence from that installation and its responsible reviewers.

Close the schematic scope only when both implementation sections and every required evidence row
except SCHEMA-R itself are accepted for the same candidate. SCHEMA-R is the final independent decision.
Keep editor and built-in agent results separate. A successful offline run establishes only the
tested operations. Record live evaluation, workshop review and actual field checks separately.

- Every supported valid case passes after reopen. Each seeded fault fails for its intended reason.
  No protected edit is lost. Repeating the request adds nothing. Exchange losses are reported.
- Check the workshop package in MacSchema, the corrected test revision and both office profiles.
  Include rule coverage, resource measurements and first-pass results against the agreed targets.
- Identify the build, fixture, catalogue, rule and profile revisions, expected and actual outcomes,
  reviewer and limitations. Reuse matching evidence. Rerun affected checks after a change.
- Give a new implementation gap its own row and failing case. Keep the original check open until
  verified. A skipped case, a forced approval or a missing result cannot count as a pass.
