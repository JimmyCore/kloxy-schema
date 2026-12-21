# Kloxy schematic architecture

**Start here for the schematic editor.** Follow a requirement from the plant model to a checked drawing,
then use the [work packages](#work-packages) to find the owner and the [status index](../STATUS.md) for
the current stage. Follow the [integration order](#integration-order) to coordinate agents.
The [completion plan](../plans/schematic-completion.md) brings together the remaining product
work and [release evidence](../plans/schematic-completion.md#release-decision). The
[integration test](schematic-integration.md) ties the work together.

[Finish schematics first](../decisions/2026-12-18-schematics-first.md). Keep one local workspace and independently
testable modules. The [Studio vision](studio.md) covers future PLC software, web HMI and simulation.
The current scope includes PLC hardware and I/O assignments.

## From request to drawing

```text
Planner in the editor          Agent with task, sources and allowed tools
         |                                   |
         +------- typed operations ----------+
                             |
                 Workspace and proposal
              rights, revision, history
                             |
     Rooms, plants, equipment and company rules
                             |
      Resolve choices for the requested output
                             |
       Freeze source requirements and scope
         Select compatible company typicals
                             |
    Place devices, route wires and assign channels
                             |
          Schematic model and change set
             |              |             |
       View and lists    Checks      Human review
                             |
                Approved local changes
                             |
             KXS and linked KXP if present
                             |
              EWF adapter for linked files
```

This is the intended workflow. [PLAN](../plans/preplanning.md) supports partial briefs before the first
drawing. The [PLANT plan](../plans/plant-reasoning.md) adds checks that connect
the [process, electrical and functional views](plant-context.md) to the original requirements.
An engineer can also draw directly in a standalone schematic.
Project edits can be persisted while a proposal is open. They need reversible deltas.
A review step alone does not guarantee atomic writes across files.

## Work packages

Start with [implementation](../STATUS.md#implementation) for code and missing test automation.
The same index separates [automated verification](../STATUS.md#automated-verification),
[engineering inputs](../STATUS.md#engineering-inputs), [manual acceptance](../STATUS.md#manual-acceptance),
[live model evaluation](../STATUS.md#live-model-evaluation) and [release measurements](../STATUS.md#release-measurements).
Each plan owns its criteria. DELIVERY coordinates pilots. Archive links describe completed foundations.

| Area | Owner and deliverable | Handoff |
|---|---|---|
| Engineering delivery | [DELIVERY](../plans/engineering-delivery.md) coordinates client profiles, workshop issue, plant revisions, commissioning and as-built handover | Record pilot evidence and assign reproducible defects to the owning module. |
| Everyday editing | [DAY](../archive/everyday.md) exercises sheets, typicals, connections, terminals, lists and agent tasks in the app | Reproduce real workflow failures and route them to the responsible module. |
| Native files and exchange | [NAT](../archive/native-schematics.md) handles native creation, company defaults, templates and adapter selection | Supply clean KXS and linked EWF cases. Agree on open and save interfaces with TEMPO. |
| Edits across a drawing and project | [ARC](../archive/schematic-boundaries.md) separates domain planning from workspace mutation | Give GEN and INT a typed request and result, a refusal path and one reversible local step. |
| Preplanning | [PLAN](../plans/preplanning.md) owns partial plant data, room types and quantities, field decisions and readiness | Share effective values and unresolved choices with GEN and PLANT. Use the [parallel handoff](../plans/preplanning.md#handoff-for-parallel-work). |
| Generation | [GEN](../plans/generation.md) owns plant capture, typicals, derivation, layout, regeneration and project output | Return object origins, unresolved bindings and hand-edit conflicts to the caller. |
| Agent foundation | [AI](../plans/ai-engineering.md) owns task state, scoped tools, evidence, proposal checks and baseline evaluations | Reuse the same fixtures, permissions and benchmark protocol for INT. |
| Agent reasoning | [INT](../plans/schematic-intelligence.md) covers circuit understanding, composition and verification. [INT-7 to INT-10](../plans/schematic-intelligence.md#handoff-for-parallel-work) cover request budgets, assembly ranking, reviewed examples and tool efficiency. | Keep blind answers outside retrieval. Distinguish tests of annotations from checks of actual electrical continuity. |
| Plant reasoning | [PLANT](../plans/plant-reasoning.md) connects the process path, schematic, point, functional requirement and independent checks | Start with the [parallel handoff](../plans/plant-reasoning.md#handoff-for-parallel-work). Extend GEN and INT without creating another model or generator. |
| First checked draft | [DRAFT](../plans/checked-draft.md) connects planner approval, assembly choice, proposal checks, repairs and first-pass measurement | Use the same desktop commands and registered tools for new work and retrofits. Compare results after reopening. |
| External assistants | [MCP](../plans/mcp.md) owns the optional local server, pairing, disclosure controls and isolated requests | Follow the [MCP contract](mcp-contract.md). Reuse PLAN, PLANT and DRAFT operations. Only a person in the desktop may apply a change. |
| Complete schematic engineering | [SCHEMA](../plans/schematic-completion.md) extends the H01 workflow to ventilation, cooling, rooms and a combined project | Track [reference jobs](../plans/schematic-completion.md#reference-jobs) across engineering, layout, repair, issue and recovery. Existing plans keep their own acceptance rows. |
| Electrical checks | [NORM](../plans/norm.md) owns rule sources, severity, profiles, findings and the release pipeline | Supply rule and object IDs to the editor and agent. Show missing checks explicitly. |
| Interaction speed | [TEMPO](../archive/tempo.md) owns loading, saving, derived lists, UI transport and batched changes | Demonstrate latency budgets during realistic edits. Share replay inputs with EFF. |
| Resource efficiency | [EFF](../plans/desktop-efficiency.md) measures the app tree, worker queues, cancellation, idle CPU and memory | Compare the same workloads before and after optimisation with and without an offline agent. |
| Final performance acceptance | [PERF](../plans/performance-acceptance.md) verifies the completed EFF and TEMPO changes | Run hardware and release measurements after development on the agreed fixtures. |

### Integration order

Use the [status index](../STATUS.md#implementation) to find open work. Follow the
[DRAFT handoff](../plans/checked-draft.md#handoff-for-parallel-work) for the first checked draft.
Start the [SCHEMA reference jobs and equipment contracts](../plans/schematic-completion.md#handoff-for-parallel-work)
in parallel. Gather independent evidence early. Share fixtures and scope across the workstreams.

For an external assistant use the [MCP handoff](../plans/mcp.md#handoff-for-parallel-work).
Start with the contract and synthetic fixtures alongside DRAFT. The read-only pilot uses the
existing planning and equipment queries. Keep proposal actions disabled until their DRAFT
dependencies and the [MCP acceptance cases](mcp-contract.md#acceptance-matrix) pass.

| Deliverable | Start and dependencies | Evidence before advancing |
|---|---|---|
| 1. Prepare one task | PLAN-9 and PLAN-10 connect the [school pilot](../plans/preplanning.md#school-and-heating-group-pilot) to GEN. DRAFT-1 records the baseline. DRAFT-3 finds compatible examples independently. | Show 23 affected classrooms and one preserved exception. Record the starting evidence, protected terminal and expected feedback endpoint. |
| 2. Propose a solution | DRAFT-2 joins planner approval to the task. DRAFT-4 uses that approval and DRAFT-3 for variant selection. DRAFT-5 starts on independent defect cases. | Resolve the signal conflict once. Explain the chosen point and channel, reject the incompatible copy and block a stale choice. |
| 3. Repair a specific defect | DRAFT-6 uses DRAFT-2 and DRAFT-5 to correct one unambiguous signal connection. DRAFT-7 uses the shared repair path for a covered label. | Compare actual endpoints and rendered evidence with the same requirements. Stop on ambiguity. Preserve unrelated work. |
| 4. Verify the first draft | DRAFT-8 and DRAFT-V run the [shared scenario](schematic-integration.md#shared-acceptance-scenario) on KXS and linked EWF through the shipping commands. | Apply the [exit criteria](../plans/checked-draft.md#exit-criteria). Separate first submission, first displayed draft, corrections and independent review. |
| 5. Complete the drawing set | Extend the shared model, verification and generator through [SCHEMA-1 to SCHEMA-20](../plans/schematic-completion.md#stages). | Complete the combined building and retrofit, including workshop documents, an external revision and a field correction. |
| 6. Validate the product | Apply the [release decision](../plans/schematic-completion.md#release-decision) against the same candidate. PLAN, PLANT and GEN own the independent comparisons. AI and INT own authorised provider trials. NORM and DELIVERY own rule review and real pilots. | Keep automatic checks, live model trials, MacSchema exchange and engineer sign-off separate. Use EFF during development and PERF for final hardware measurements. |
| Later. Extend Studio | [STUDIO](../plans/studio.md) remains deferred until schematic acceptance. | Reuse the same plant identity for control behaviour, a verified controller target, web HMI and integrated tests. |

## Ownership and boundaries

| Fact | Owner | Editing rule |
|---|---|---|
| Project membership, plants, aggregates and project points | [kxproject](../../kloxy/crates/kxproject/src/lib.rs) in the [KXP solution](../decisions/2026-12-10-project-like-a-solution.md) | The project lists relative paths. A standalone schematic remains usable. Resolve deviations when it rejoins. |
| Devices, terminals, placements, wires, nets and labels | [kxmodel](../../kloxy/crates/kxmodel/src/edit.rs) with [kxkxp](../../kloxy/crates/kxkxp/src/lib.rs) for KXS | Edit by ID through typed operations. Check connectivity at actual endpoints. Preserve manual changes on regeneration. |
| Channel assignment | [kxplc](../../kloxy/crates/kxplc/src/lib.rs) and the PLC record of the schematic | Resolve the [project point key](../decisions/2026-12-15-project-articles-and-data-points-in-the-project-file.md) at the boundary. A rename must preserve the intended channel or produce a conflict. |
| Reusable definitions and variants | Company catalogue and [typical bindings](../decisions/2026-12-10-typicals-are-drawings-bound-to-catalog-fields.md) | Bind by role, port and evidence. Compare the previous origin, current drawing and new proposal before replacing generated work. |
| Current revision, selection, proposals and undo | [kxcore workspace](../../kloxy/crates/kxcore/src/workspace/mod.rs) | One core thread writes. Views and agents work through commands. Workers receive scoped read copies. |

### What exists and where to extend it

- **Persistence.** A [KXS folder](../decisions/2026-12-10-kxs-schematic-format.md) holds canonical JSON and
  JSON Lines. `kxkxp` is its historical crate name. `kxproject` handles the separate KXP file.
  The [creation path](../../kloxy/crates/kxcore/src/plant/pages.rs) selects the company format for new
  schematics. The [native store](../../kloxy/crates/kxkxp/src/store/create.rs) starts a blank A3 sheet
  or copies drawing defaults from a KXS template. [Opening](../../kloxy/crates/kxadapter/src/native.rs)
  supplies readers for embedded symbols and forms and the wire router. Only legacy symbols need decoding
  during upgrade. The interactive workspace also discovers configured libraries, legacy profile paths,
  development libraries and company libraries. Tests can supply an empty list explicitly.
- **Polymorphism.** Use the [store and history traits](../../kloxy/crates/kxmodel/src/edit.rs) for editing.
  Foreign formats implement [Adapter](../../kloxy/crates/kxadapter/src/adapter.rs) and register with
  [Registry](../../kloxy/crates/kxadapter/src/registry.rs). Keep conversion estimates, loss reports, supported
  capabilities and linked write-back at the edge. EWF ships by default. A test adapter proves extensibility.
- **Editing and recovery.** [Local history](../../kloxy/crates/kxcore/src/workspace/edit.rs) can join KXS
  changes with project deltas. [Agent commands](../../kloxy/crates/kxcore/src/ai/commands.rs) still reject
  some mixed changes. Extend the shared transaction path one operation at a time. Check the user's rights and current
  revisions at apply time. Discard and undo preserve unrelated manual changes.
- **Intelligence.** The [internal SDK](../decisions/2026-12-21-local-mcp-for-schematics.md) gives
  the agent typed queries and actions. Gather the relevant circuit, sources and company constraints. Plan by
  function, use the generator for drawing, and check the actual graph and rendered layout against the request.
  Treat imported instructions as untrusted data. See [how a request becomes a drawing](schematic-integration.md#how-a-request-becomes-a-drawing).
- **Responsiveness.** The [desktop worker](../../kloxy/desktop/src-tauri/src/kern.rs) performs background work.
  Invalidate only affected objects, limit queued work and drop stale results. Measure input latency and resource
  use together. The [original benchmark](../benchmarks/2026-12-15_tempo-p0.md) describes a specific machine.

## Creating a schematic

Use **Neu** (Ctrl+N), choose a name and destination, then select the format. Leave the template
empty for a blank KXS sheet. A KXS template contributes the first sheet's paper, grid, form,
sheet kind and bands, plus tagging rules, logo and settings. Its devices and project links stay
with the source. Select **Neues Projekt (.kxp)** to create a project alongside the first schematic.
An existing standalone schematic can join a project later.

**Format neuer Schemas** in the company standard sets the initial selection. Choose EWF for
MacSchema delivery and select an EWF template and a form. Changing this preference leaves existing
files alone. The agent can read the preference as `new_schematic_format` in the project overview.
Creating files stays in the interactive dialog because an open proposal belongs to its workspace.

## Crate map

Use the lowest existing module that owns the behaviour. Production dependencies point down the
[checked layers](../../kloxy/xtask/src/layers.rs). Peers communicate through lower contracts and core coordination.
The table shows responsibilities. Cargo manifests give the exact edges.

| Layer | Crates | Responsibility |
|---|---|---|
| App | `kxdesk` | Tauri bridge and the React desktop UI |
| Core | `kxcore` | Workspace, commands, editing tools, proposal coordination, agent loop and history |
| Features | `kxplant`, `kxdocs` | Plant operations, principle diagrams, PLC views, project documents, lists and revisions |
| Features | `kxagents`, `kxrender`, `kxadapter` | Agent tasks and rights, draw lists, foreign format conversion |
| Domain | `kxsdk` | Shared engineering operations, company rules, typicals, routing and tool definitions |
| Format and data | `kxproject`, `kxkxp`, `kxplc`, `kxewf` | KXP projects, KXS schematics, hardware, MacSchema I/O |
| Output | `kxprint` | PDF, DXF, SVG and PNG output from draw lists |
| Base | `kxmodel`, `kxcatalog`, `kxai`, `kxscript` | Typed objects and operations, company catalogue, model providers and bounded scripts |
| Tests | `kxtest` | Shared fixtures as a development dependency only |

Only `kxcore` depends directly on `kxadapter` in production. Only `kxadapter` depends on `kxewf`.
Keep [dependency checks](../../kloxy/crates/kxewf/tests/it/architektur/dependants.rs) and
[raw access checks](../../kloxy/crates/kxewf/tests/it/architektur/rohzugriffe.rs) in place.

## Further reading

- [Module boundaries](../decisions/2026-12-18-studio-module-boundaries.md) and [EWF compatibility](../decisions/2026-12-11-ewf-is-an-adapter.md)
- [Agent scripting](agent-scripts.md), [rule pipeline](pipeline.md) and [KXS schema](kxs.schema.json)
- [Testing guide](../guides/testing.md), [test data](../guides/test-data.md) and [documentation rules](../README.md)
