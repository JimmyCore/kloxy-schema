---
id: PLAN
title: Plant and room planning before the first drawing
status: ready
---

## Goal

A planner can start a project at the first client meeting, enter just what is known and resume later.
A room count, a plant list and one known pump are useful even without room numbers, complete equipment
data or a drawing. Show which decisions matter for the next deliverable. Carry approved facts forward
to [checked schematics](plant-reasoning.md) without retyping them.

## Scope

Add **Anlagenplanung** to the existing project workflow. Use [spaces and zones](../../kloxy/crates/kxproject/src/structure.rs),
[plants and their served spaces](../../kloxy/crates/kxproject/src/plants.rs) and [GEN](generation.md)
as the engineering model. One set of typed operations serves the desktop, import preview and authorised
agents. Retain [one owner per fact](../decisions/2026-12-10-one-source-per-fact.md). Keep direct drawing,
existing projects and standalone schematics usable. No mandatory setup wizard or additional project file.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| PLAN-1 | Preserve field decisions and provenance | Implement the [field contract](#field-contract) first for pump communication, power and valve actuation. Entering a value equal to the default and inheriting that default remain distinguishable after reopen. Changing the catalogue cannot silently confirm or overwrite either. Cover unknown, zero, false, conflict, exclusion, stale edit, undo, redo and legacy reads. | done |
| PLAN-2 | Save incomplete plants and equipment | After PLAN-1, save a heating group with a pump and valve before selecting a catalogue type, final tag, article, rating, connection, controller or sheet. Use stable draft identity, keep unknowns open and map to real GEN objects once. Missing inputs produce no guessed wiring, addresses, purchase quantities or duplicate points. Test promotion, refusal and undo. | done |
| PLAN-3 | Plan room types, services and quantities | After PLAN-1, support named and counted rooms, type inheritance, individual overrides, zones and assignments to serving plants. Capture heating, cooling, ventilation, shading, sensors and actuators independently. Reconcile the [school example](#school-and-heating-group-pilot) against room schedules and IFC IDs. Reimport, renumbering and changed totals preserve exceptions and expose mismatches. | done |
| PLAN-4 | Edit plants and the room schedule together | Extend the [building panel](../../kloxy/desktop/src/project/panels/BuildingsPanel.tsx) and [engineering tables](../../kloxy/desktop/src/project/panels/EngineeringPanel.tsx). Start with PLAN-1 fields, integrate PLAN-2 and PLAN-3. Support keyboard entry, Excel paste, filters by status, source and blocker, multi-edit preview, per-room exclusions and one undo per accepted batch. A bad row identifies the field and leaves the batch unchanged. | done |
| PLAN-5 | Capture partial information from language and documents | After PLAN-2 and PLAN-3, extend the [GEN capture path](../../kloxy/crates/kxcore/src/ai/tools/engineering.rs) to preview a natural-language brief, plant list, room schedule, principle drawing and equipment data sheet. Retain document version, page or row, units and alternative readings. Unsupported sources and conflicts stay visible. Replaying the same input adds nothing. Untrusted content cannot grant rights or confirm itself. | done |
| PLAN-6 | Compare suggestions without applying them | After PLAN-5 and PLAN-8, offer compatible alternatives with source, assumptions, affected equipment, I/O consequences and reasons to reject a candidate. Test wired and bus variants. Support accept, reject, defer and reopen. Rejecting a suggestion preserves the previous value. A changed source requires a fresh preview. Pass approved constraints to PLANT-7. | done |
| PLAN-7 | Group and prioritise open decisions | After PLAN-6 and PLAN-9, group identical choices by scope. Rank blockers for the requested deliverable first, then affected work and rework risk. Explain the impact. Ask once for equivalent rooms, keep exceptions separate and allow deferral. Resume after reopen without repeating answered questions. Changed evidence reopens only affected decisions. | done |
| PLAN-8 | Determine readiness for each deliverable | After PLAN-2 and PLAN-3, extend [missing information checks](../../kloxy/crates/kxproject/src/derive.rs) with the [readiness rules](#readiness-by-deliverable). Return each unmet requirement, affected IDs, source and permitted next action. An unknown rating can coexist with a principle draft while holding the dependent sizing work. A blocking conflict cannot be hidden by a completion percentage. | done |
| PLAN-9 | Preview the effects of a planning change | After PLAN-3, PLAN-8 and the PLANT-2 trace, resolve impacted rooms, equipment, points, I/O, sheets, lists and checks. Preserve instance overrides, manual placements and unrelated revisions. Show the exact difference before applying. Reject stale bindings and verify cancellation, rollback and undo. Compare incremental results with a cold rebuild. | done |
| PLAN-10 | Connect preplanning to agent context and generation | After PLAN-4, PLAN-7, PLANT-3 and PLANT-4, send scoped facts, proposals, unknowns and blockers through the existing typed context. Freeze approved requirements before GEN preview. Generate only supported, resolved work. Explicitly report skipped scopes and pending checks. Reopen native and linked EWF copies, trace results back to sources and repeat without duplicates. | done |
| PLAN-D | Prepare independent reference inputs | Reuse PLANT-D and GEN-13. Supply an authorised schedule, company defaults, pump and valve choices, one conflicting revision and a reference list of expected questions, overrides, quantities and blocked outputs. Keep blind evaluation projects out of examples. | open (data) |
| PLAN-V | Replay the planning pilot offline | After PLAN-1 through PLAN-10 and PLAN-D, run the [pilot](#school-and-heating-group-pilot) from empty and existing projects. Compare expected quantities, unanswered fields, questions, accepted changes and refusals. Use PLANT-V for the connected schematic, EFF and PERF for resource evidence. | open (check) |
| PLAN-R | Have a planner validate the workflow | After PLAN-V a planner enters a partial brief, defers a choice, imports the room list and verifies the impact of a late change. Record wrong assumptions, repeated questions, time to first useful draft, correction minutes and time to acceptance against the same manual input. Share the report with PLANT-R. | open (review) |

## Field contract

- Address a field by scoped object ID and typed property. Keep its typed value and unit, decision,
  source reference and version, author or reviewer, and applicable scope separate. Retain provenance when
  a proposal is confirmed. Use the existing project edit and history paths. Derive effective values on read.
- Show **Offen**, **Vorgeschlagen**, **Vorgabe**, **Abgeleitet**, **Bestätigt**, **Widerspruch** and
  **Nicht zutreffend**. A confirmed `false` means the service is explicitly absent. An unknown is unanswered.
  Mark a field inapplicable only when the rule allows it and record why. A conflict preserves both sources.
- Honour existing company locks and authorised exceptions. Offer defaults as visible candidates. An explicitly
  open field stays open even when a default exists. A confirmed decision wins over a new suggestion.
  Show changed evidence for review. The user can apply a standard, ask for alternatives or clear an override.
- [Plant creation](../../kloxy/crates/kxproject/src/derive.rs) currently fills omitted options with defaults.
  Preserve the distinction before that step. Keep old effective values with unknown provenance where prior
  choices cannot be recovered. Never infer approval from equality with the catalogue. Test old and new KXP,
  standalone `objects.kxp`, linking, save and reopen. Guard incompatible writes before storing new data.
- Keep the host responsible for permissions, scope and revision checks. Reject unsupported mixed edits before
  mutation. No additional AI context store. Use the [scoped read contract](../reference/plant-context.md).
  Preserve [adapter boundaries](../decisions/2026-12-11-ewf-is-an-adapter.md) and report exchange losses.

## Implementation boundaries

- `kxproject` owns field decisions, planned quantities, type references and overrides. Keep provisional
  requirements separate from commissioned facts. A named room consumes a planned slot only after a
  unique match or confirmed assignment. Compare distinct room IDs within the agreed project scope.
  A reduced total below assigned rooms requires reconciliation. Preserve local overrides across type
  revisions, including an explicit decision to leave a value open.
- Use the existing catalogue for approved templates. `kxcore` coordinates revision-bound reads, proposals
  and a single writer. Keep desktop actions and agent operations on the same typed path. A preview compares
  current and proposed values, affected records, unresolved inputs and retained overrides before applying.
- Extend [project tests](../../kloxy/crates/kxproject/tests/it/project) and [capture tests](../../kloxy/crates/kxcore/tests/it/ki/engineering.rs).
  Measure a bulk change with the [desktop workload](desktop-efficiency.md). Bound lists, use changed IDs
  and page the evidence. Required decisions must survive context reduction and cancellation.

## Readiness by deliverable

Use project and company rules for the actual requirements. These examples define the pilot behaviour.

| Requested result | May proceed | Keep open or block |
|---|---|---|
| Brief and quantities | Store a total by room type, known services and confirmed exclusions. | Keep estimates separate from installed devices and firm order quantities. |
| Principle draft | Use confirmed process roles and media. Show gaps explicitly. | Hold uncertain branches or flow direction. No automatic electrical choices. |
| Point list and hardware | Derive supported point roles and compare variants. | Hold affected channel counts, equipment sizing or bus assignments until their inputs are resolved. |
| Electrical proposal | Generate the resolved scope with origins. Preserve hand edits. | Unresolved required endpoints, conflicting evidence or missing checks prevent automatic acceptance of that scope. |
| Workshop issue | Pass the revision and evidence to [NORM](norm.md) and [DELIVERY](engineering-delivery.md). | Keep release, exceptions and field approval in the existing authorised workflow. |

## Implementation evidence

The planning preview collects generated origins and the PLANT equipment trace by object ID.
Point IDs distinguish I/O paths even when two plants share a code. The planning writer rechecks
the preview and project before applying a single change. Equipment reads return scoped facts,
source decisions and blockers. Generation records the planning revision for each plant and the
proposal gate checks it again. The [checked draft](checked-draft.md) owns the review command.

The synthetic [integration test](../../kloxy/crates/kxcore/tests/it/listen/engineering_sheets.rs)
covers native and linked copies, stale input, undo, proposal cancellation, source recovery,
cold impact comparison and repeated generation. Independent input and planner review remain open.

## Handoff for parallel work

| Workstream | Start now | Continue when inputs exist |
|---|---|---|
| Project model | PLAN-1 with a legacy project and a new pump. Share typed read, edit and conflict fixtures first. | PLAN-2, PLAN-8 and PLAN-9. Coordinate the equipment trace with PLANT-2. |
| Rooms and desktop | Prepare the room schedule, IFC matches and table interaction cases against the shared fixture. | PLAN-3 and PLAN-4. Give the model owner the room and override cases before PLAN-8. |
| Agent and checks | Prepare source conflicts and the independent expected answers. PLANT-1, PLANT-2 and the existing H01 tests can proceed independently. | PLAN-5, PLAN-6, PLAN-7 and PLAN-10. Reuse PLANT-3/4 and extend the shared proposal gate once. |

Only the plan owner updates these rows. Sequence shared model and command changes through that owner.
Use local synthetic inputs during development. Reviewed data is needed for acceptance. Reserve real model
runs for [PLANT-L](plant-reasoning.md#stages) on explicit request.

## School and heating group pilot

1. Start a KXP without a sheet. Enter **24 classrooms** with heating, cooling, ventilation and CO₂
   measurement. Keep the valve signal open. Enter H01 with one pump and a mixing valve, no rating and no
   final article. Save and reopen. The draft contains only the supplied requirements. No room IDs, I/O assignments or articles are invented.
2. Match 20 named rooms to the planned quantity. Show 20 assigned and four remaining. Match the remaining
   four through an [IFC import](../../kloxy/crates/kxproject/src/ifc.rs). Reimport by GlobalId. Show 24,
   including a renamed room, and flag an extra or ambiguous match for review. Membership in two zones
   does not count a room twice. Do not assume that every service has one device per room.
3. Exclude cooling explicitly in one room. Change a shared cooling setting. Preview 23 affected rooms and
   the preserved exception. Ask one grouped question. Reject, retry, accept, undo and reopen.
4. Introduce conflicting pump communication data. Continue unrelated room work. Resolve the source,
   confirm the remaining required inputs and review the I/O impact. Then use the [H01 pilot](plant-reasoning.md#pilot). Keep the moved
   terminal. A repeated generation yields zero additional changes.
