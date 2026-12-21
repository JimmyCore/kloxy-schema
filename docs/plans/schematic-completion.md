---
id: SCHEMA
title: Complete schematic engineering from a partial brief to a reviewed workshop issue
status: ready
---

## Goal

A planner starts with incomplete information or an existing drawing. Kloxy proposes a plant,
explains the remaining decisions, produces coordinated principle and electrical drawings and
delivers a checked revision that another engineer can maintain. A second company can repeat the
workflow with its own standards. The [release decision](#release-decision) covers both the editor
and the supported agent workflows.

## Scope

Use [one engineering model and generator](../decisions/2026-12-09-generation-scope.md).
[PLAN](preplanning.md) owns partial inputs. [PLANT](plant-reasoning.md) owns evidence and checks.
[DRAFT](checked-draft.md) connects the first H01 task to the desktop. Finish its open work in place.
[MCP](mcp.md) is on hold and is outside schematic release. These packages extend the built-in path to other
equipment, complete plants, changes, printed documents and reproducible acceptance.

Keep [schematics first](../decisions/2026-12-18-schematics-first.md). Include PLC hardware, point
bindings, control intent needed for the drawings and commissioning records. Executable PLC logic,
the web HMI and controller simulation stay with [Studio](studio.md). Retain direct manual drawing
and standalone projects. An engineer can complete an issue without a model account.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| SCHEMA-1 | Define executable coverage for complete plants | Extend the existing [integration cases](../reference/schematic-integration.md) with a versioned test matrix for the [reference jobs](#reference-jobs). Record each required role, connection, permissible open end, protected edit, output and expected refusal independently of generation. Fail the test on a missing case, hidden skip or duplicate identity. Keep the development and blind inputs separate. | open (code) |
| SCHEMA-2 | Describe reusable equipment and its interfaces | Extend [catalogue plant types](../../kloxy/crates/kxcatalog/src/plant_type.rs) and [typicals](../../kloxy/crates/kxcatalog/src/typical.rs) with the missing versioned links between equipment roles, technical ranges, media ports, pins, variants, point roles, articles and approved examples. Cover pumps, valves, fans, dampers, sensors and room devices. In the catalogue editor show missing or incompatible links before publication. Test migration, replacement and pinned project versions. | done |
| SCHEMA-3 | Carry partial briefs through to every pilot equipment type | After SCHEMA-2 extend [planning](../../kloxy/crates/kxproject/src/planning/mod.rs), [promotion](../../kloxy/crates/kxproject/src/planning/requirements.rs), tables and capture beyond the pump and mixing valve. Resolve equipment by stable role and profile. Preserve original units, cited alternatives, deferred decisions and exclusions through paste, import, correction and reopen. Test a renamed type, contradictory document revision, missing rating and repeated promotion with no duplicates. | done |
| SCHEMA-4 | Derive plant alternatives from room requirements | After SCHEMA-3 extend the school case from room counts to served zones, equipment, point demand and quantities. Compare an individual and a shared solution using approved profiles. Show assumptions, missing design inputs, effort and cost differences where supplied. Ask once for a common choice. Verify 24 assigned rooms, 23 cooled, one preserved exception and no invented devices or firm order quantities. | done |
| SCHEMA-5 | Trace functional requirements to schematic evidence | After SCHEMA-2 extend [feedback roles](../../kloxy/crates/kxproject/src/feedback.rs) to documented enable conditions, interlocks, operating states, setpoints, alarms and dependent signals for the reference jobs. Retain text-only descriptions. Show missing, conflicting and unsupported clauses. Changing only a documented delay updates affected records and test obligations without moving wires. Never report controller behaviour as tested from text. | done |
| SCHEMA-6 | Verify water and air paths through complete branches | After SCHEMA-1 and SCHEMA-2 extend the [principle graph](../../kloxy/crates/kxsdk/src/principle/graph.rs) across equipment and sheet continuations. Follow ports, branches, flow evidence, mixing and isolation states where defined. Identify the affected branch and source on wrong-side sensors, reversed ports, crossed media, disconnected sections and ambiguous direction. Preserve intentional open ends. Compare fresh and incremental traces after a change. | open (code) |
| SCHEMA-7 | Explain and validate engineering selections | After SCHEMA-2 and SCHEMA-3 extend [GEN selections](generation.md#existing-implementation) with reviewed project inputs, units and bounded calculation or lookup methods for the supported pump, valve, feeder, protection, switching and cable choices. Show inputs, source version, applicable range, alternatives and uncovered checks. Exercise boundary values, conflicting tables, missing load or cable data and a changed rating against independent results. No extrapolation or automatic safety approval. | done |
| SCHEMA-8 | Plan station, cabinet and network capacity | After SCHEMA-2 extend [assignment](../../kloxy/crates/kxplc/src/assign.rs) from individual demands to a provisional station, module, cabinet, terminal, supply and bus plan. Use explicit profile limits and reserves. Compare wired and bus variants. Preserve locked assignments, detect overload, duplicate addresses, incompatible channels and unavailable capacity. Report remaining demand and show the changed parts list. | done |
| SCHEMA-9 | Compose a complete plant without an exact typical | After SCHEMA-4 through SCHEMA-8 and DRAFT-4 extend the [generator](../../kloxy/crates/kxsdk/src/plant/generate.rs) to connect compatible reviewed subassemblies by role and interface across plants and sheets. Test an unseen combination with no exact match. Reject a visually similar incompatible group. Missing evidence stops only dependent work and is visible in coverage. Reordered inputs yield the same identities, connections and origin records. | open (code) |
| SCHEMA-10 | Generate conductor and terminal detail across boundaries | After SCHEMA-8 and SCHEMA-9 complete supported panel, field and bus paths from device pin through conductor, terminal, jumper and continuation to the specified destination. Bind cores, reserves, shields, references and ports where documented. Keep an unverified bundled link distinct from known individual pin assignments. Compare drawings, terminal and cable lists for a shared return, repeated local tag and cross-cabinet connection. | open (code) |
| SCHEMA-11 | Check physical continuity independently of the generator | Start with SCHEMA-1 and PLANT-6. After SCHEMA-10 compare actual named pins, required and forbidden paths, point identities and channel or bus assignments in a reopened copy against independent expectations. Link findings to sheet, object and source. Reject a bypass, swapped equal-type destinations, missing conductor, wrong station and a label-only connection despite matching counts. Preserve the supported switching checks. | open (code) |
| SCHEMA-12 | Lay out and route complete drawing sets | After SCHEMA-1 extend [sheet planning](../../kloxy/crates/kxsdk/src/plant/sheet_plan.rs) and [routing](../../kloxy/crates/kxsdk/src/wiring/autolayout.rs) for grouped equipment, page breaks, spare areas, potential rails, continuation references, labels and company layouts. Integrate SCHEMA-9 and SCHEMA-10. Test dense and rotated examples on both sheet kinds. Compare deterministic routes, crossings and page use. Preserve manual anchors and report unsatisfied constraints. | open (code) |
| SCHEMA-13 | Verify readability in the editor and on issued pages | After DRAFT-7 and SCHEMA-12 extend [readability checks](../../kloxy/crates/kxcore/src/ai/readability.rs) to printed PDF scale, clipping, text and symbol collisions, ambiguous line crossings, terminal labels, references and title blocks. Test intentional junctions, valid near misses, long names and missing fonts. Compare object geometry and rendered pages. Preserve the [warning policy](../decisions/2026-12-08-layout-rules-warn.md) for manual drawing. | open (code) |
| SCHEMA-14 | Preserve authored work through plant revisions | After SCHEMA-9 and SCHEMA-10 extend [regeneration](../../kloxy/crates/kxsdk/src/plant/regenerate.rs) across device substitutions, wired-to-bus changes, deleted branches, readdressing and revised company templates. Preview old, proposed and protected values. Retain moved terminals, deleted parts and unaffected overrides. Reject stale inputs. Verify cancellation, one local undo, redo, reopen and zero additional changes on repeat. | open (code) |
| SCHEMA-15 | Repair related findings without weakening the brief | After DRAFT-6, DRAFT-7 and SCHEMA-11 through SCHEMA-14 add bounded proposals for a missing required component, incompatible article, cross-sheet endpoint and displaced group. Reuse the existing repair budget and the original obligations. Recheck electrical, process, layout and neighbouring work after every step. Stop on ambiguity, protected work, uncertain sizing, repeated failure or loss of permission. Compare a cold rebuild. | open (code) |
| SCHEMA-16 | Reuse reviewed corrections with explicit consent | After SCHEMA-1 and DRAFT-1 connect [corrections](../../kloxy/crates/kxagents/src/corrections.rs) to desktop review. Preview a redacted before and after example, save it locally on request, match by compatible roles and versions, explain reuse and support deletion after restart. Promotion to a company library needs separate approval. Test revoked rights, obsolete templates, cross-client isolation, exclusion of blind tasks and no implicit model training. | open (code) |
| SCHEMA-17 | Guide a planner through a whole project change | After DRAFT-8 and SCHEMA-14 through SCHEMA-16 connect the existing project explorer, planning table, both drawings, I/O, checks and issue preview by stable selection. Show one prioritised decision list with affected objects and evidence. Allow keyboard navigation, defer, resume, compare, accept or discard by valid scope. Test a partial failure, manual edit during agent work and reopening without repeated questions. Keep native actions available offline. | open (code) |
| SCHEMA-18 | Reconcile every workshop and handover output | After SCHEMA-11 through SCHEMA-14 extend existing release comparisons across drawing PDF, cabinet, materials, cables, terminals, I/O, registers, EDE, function descriptions, test records and revision changes. Trace each supported row to a source and revision. Flag missing, stale, extra and unverified outputs. Exercise the approved NORM profile, a legitimate recorded exception and an invalid forced issue. A bypass never earns a verified result. | open (code) |
| SCHEMA-19 | Recover interrupted changes and exchange existing projects | After SCHEMA-14 and SCHEMA-18 exercise native, standalone and linked EWF copies through the shipping registry. Cover takeover, a missing symbol, conflicting external edits, interrupted writes, recovery, version upgrade, unrepresentable data and fallback to the previous issue. Verify unrelated bytes, hand edits, identity mapping and loss reports. Run the same supported operations through the test adapter. Fix uncovered recovery paths without a second writer. | open (code) |
| SCHEMA-20 | Automate the complete release comparison | Extend SCHEMA-1 alongside development. Finish after SCHEMA-2 through SCHEMA-19 and DRAFT-8. Drive the desktop and built-in agent operations on copies through production entry points. Compare expected, first displayed, repaired, saved and reopened results. Include cancellation, bounded reads on 500 sheets and injected missing evidence. Emit one report linking independent findings, costs where available and each [release decision](#release-decision). Test that a skipped case, stale report or false success prevents closure. | open (code) |
| SCHEMA-D | Complete the independent reference set | Reuse GEN-13, PLAN-D, PLANT-D and DELIVERY-0. Supply only missing authorised inputs, expected results, acceptance limits and independent variants for the [reference jobs](#reference-jobs). Pin versions, reviewers, critical faults, sample sizes and manual baselines before comparison. Keep private files out of the repository. | open (data) |
| SCHEMA-V | Verify the integrated release candidate | After SCHEMA-20 and SCHEMA-D run the extended offline matrix, the [deep local verification](../guides/testing.md#verification) and the existing comparison stages on the release candidate. Reconcile report and source revisions. Every supported valid case passes and each seeded defect is detected for its intended reason. Keep failures and missing results visible. | open (check) |
| SCHEMA-L | Measure first drafts on additional unseen families | After SCHEMA-V and independent reference review, reuse the [paired protocol](plant-reasoning.md#measures) and prior authorised results where identical. Run only missing comparisons with explicit authorisation and eligible providers. Report per-family evidence for new work and retrofit separately. No automated subscription trials. | open (live) |
| SCHEMA-R | Decide schematic release against all evidence | After SCHEMA-V and SCHEMA-L reconcile all rows in the [release decision](#release-decision). A planner and the relevant trade reviewers inspect outstanding differences, verify corrections and record the signed scope against the exact candidate. Any missing mandatory evidence or unresolved blocker keeps this row open. | open (review) |

## Reference jobs

Use synthetic fixtures for implementation. Treat the following as the initial release matrix.
Extend it for every additional advertised family or supported output. Pin required cases before
the run. A missing assembly must remain visible. It cannot be reclassified after a failed test.

| Job | Required change | Independent counterexample |
|---|---|---|
| Heating | Extend the [H01 retrofit](../reference/schematic-integration.md#shared-acceptance-scenario) with feedback and a documented alarm. Repeat the H30 rating change and H31 bus variant from [DELIVERY](engineering-delivery.md). | Same-code neighbour, bypassed contact or changed rating with a manually substituted article. |
| Ventilation | Extend the existing L30 company example with a fan, damper and measured air temperature. Add the second sensor while preserving a moved terminal. | The sensor sits on the wrong air branch or uses the command as feedback. |
| Cooling | Add a mixed water circuit with a separate return sensor and a shared upstream connection. Change a valve variant and confirm the affected branch, points and lists. | Cross two equal-type returns or provide conflicting ratings. Equipment counts remain plausible. |
| Rooms | Extend the [school pilot](preplanning.md#school-and-heating-group-pilot) from 20 named rooms and four IFC matches to heating, cooling, ventilation and CO₂ measurement. Renumber one room and retain its exclusion. | Duplicate IFC membership, one excess assignment or a cooling demand on the excluded room. |
| Combined project | Connect the families across sheets, cabinets and stations. Start once from a partial brief and once from an independently drawn installation. Reissue after a field correction. | A valid-looking cross-plant link uses the wrong destination, a stale export or a changed client profile. |

For every family include a normal case, an incomplete but usable brief, one contradiction and an
unfamiliar feasible combination without a matching whole template. Verify the manual editor and
the same supported operations through agent tools. Run native KXP with KXS, standalone KXS where
applicable and linked EWF. Specify the expected export loss for unsupported foreign fields. A loss
report is useful evidence of refusal. It never proves successful interchange of those fields.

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

## Handoff for parallel work

Coordinate with the [DRAFT owners](checked-draft.md#handoff-for-parallel-work).
Start SCHEMA-1, SCHEMA-2 and independent reference preparation together.
The first SCHEMA-1 delivery is one H01 pair with a valid and an invalid endpoint. Use it to agree
on object identity, evidence location and the expected result before extending the other jobs.

| Workstream | First independent work | Subsequent ownership |
|---|---|---|
| Catalogue and plant planning | SCHEMA-2 and the room and equipment input cases | SCHEMA-3, SCHEMA-4, SCHEMA-5, SCHEMA-7 and SCHEMA-8. Publish typed interfaces and expected quantities before generation integration. |
| Drawing and generation | After the first SCHEMA-1 fixtures start SCHEMA-12 on existing drawings. | SCHEMA-9, SCHEMA-10, finish SCHEMA-12, then SCHEMA-13, SCHEMA-14 and SCHEMA-19. Coordinate issue changes with SCHEMA-18. |
| Independent checks and agent workflow | SCHEMA-1, then SCHEMA-6 and the independent expectations for SCHEMA-11 | SCHEMA-11, SCHEMA-15 through SCHEMA-18 and SCHEMA-20. Use independent references for checks. Do not derive expected results from the generator. |

Work against fixtures while dependencies are in flight. Sequence edits to shared model types,
the command registry and generated bindings through their owner. Complete a package with its
negative controls, migration where required and focused tests in the same change. One plan
owner updates these rows and regenerates the [status index](../STATUS.md#implementation).

## Release decision

The [status index](../STATUS.md) is the single stage tracker. Each owner closes its own rows.
This table connects the evidence without copying live status. Compare current release scope,
candidate revision, input and profile versions, expected and observed results, reviewer, limitations
and a reproducible report. Reuse results only when the inputs and relevant implementation match.
After a change invalidate affected evidence and rerun the dependent checks.

| Evidence | Owning packages | Completion criterion |
|---|---|---|
| Product implementation | SCHEMA-1 through SCHEMA-20, [DRAFT-1 through DRAFT-8](checked-draft.md#stages) | Every supported path runs through the published desktop or built-in agent entry point. No unreviewed test shortcut, missing operation or undocumented limitation remains. |
| Source material | SCHEMA-D, [GEN-13](generation.md#stages), [PLAN-D](preplanning.md#stages), [PLANT-D](plant-reasoning.md#stages), [NORM-1 and NORM-1a](norm.md#stages) | Versions, equipment ranges, approved templates, applicable rules and independent answers are traceable. An uncovered rule remains unverified. |
| Automated comparison | SCHEMA-V, [PLAN-V](preplanning.md#stages), [PLANT-V](plant-reasoning.md#stages), [GEN-7, GEN-10 and GEN-12](generation.md#stages), [EFF-4](desktop-efficiency.md#stages), [DRAFT-V](checked-draft.md#stages) | No accepted seeded critical fault, protected edit lost, duplicate on repeat, unreported loss or stale output. Verify actual paths and rendered pages after reopening. |
| Model quality | SCHEMA-L, [AI-10 and AI-10a](ai-engineering.md#stages), [INT-6b and INT-6](schematic-intelligence.md#stages), [GEN-11](generation.md#stages), [PLANT-L](plant-reasoning.md#stages) | Record the independent reviews first. Compare matched unseen jobs including missed feasible work, refusals, interventions, corrections, time and cost. Apply the targets below. |
| Workshop and field acceptance | [PLAN-R](preplanning.md#stages), [PLANT-R](plant-reasoning.md#stages), [GEN-14](generation.md#stages), [NORM-9](norm.md#stages), [DELIVERY-0, DELIVERY-2, DELIVERY-3, DELIVERY-4, DELIVERY-6 and DELIVERY-7](engineering-delivery.md#stages) | Two company profiles, workshop documents, actual MacSchema exchange, target import, commissioning and the corrected as-built issue are independently accepted. |
| Office hardware | [PERF-1 through PERF-6](performance-acceptance.md#stages) | Measure the agreed machine, native and linked cases, cold and warm paths, idle, sustained edits, memory, latency and agent activity against the existing budgets. Keep proxy measurements separate. |

Use the [PLANT first-pass definition](plant-reasoning.md#measures). Test the proposed targets of
95% on repeat work, 90% on feasible unfamiliar work and an accepted repeat schematic within
30 minutes including review. Report sample sizes and distributions by family. Mark insufficient
evidence and missed targets explicitly. No tested critical defect may pass as verified.
A synthetic pass cannot establish a live success rate.

Report editor and built-in agent results separately. Manual drawing remains independent of any
provider. Only close SCHEMA-R once all required evidence above is accepted. Record any newly discovered implementation gap as a separate code row with a failing
example in its owning plan. Keep the affected check open until the fix has been verified.
Do not close work by dropping a failing case, counting an override as a pass or moving it to Studio.
