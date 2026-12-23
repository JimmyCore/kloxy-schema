# Kloxy schematic architecture

Use the [work plan](../README.md) for assignments and acceptance. The
[shared scenario](schematic-integration.md) defines the test inputs. [Schematics come first](../decisions/2026-12-18-schematics-first.md).
Keep one local workspace with independently testable modules. Include PLC hardware and I/O assignments.
Controller generation, web HMI and simulation belong to [Studio](studio.md).

## From request to drawing

The [Engineering agent project](engineering-agent.md) describes how to interpret an open
request, reuse evidence and choose the next question. Its [shared decision result](engineering-agent.md#shared-decision-result)
separates readiness for each output from support for drawing it. Both agent paths should
use the same workspace checks before proposing drawing changes.

```text
Planner in the editor     Built-in agent     Coding agent via local SDK
         |                       |                           |
         +------- typed operations and capability checks -----+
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

The diagram shows the full authoring path. Each caller exposes a subset of the shared
operations. A [private H01 job](engineering-sdk.md#multi-file-windows-heating-jobs) writes the plant plan.
A fresh [drawing request](engineering-sdk.md#draw-a-mixed-heating-group) can add the H01 views. [Native project scripts](engineering-sdk.md#native-project-scripts)
work on a selected KXP and publish changes to a separate copy. [Bundled examples](engineering-sdk.md#offline-contract-discovery)
provide drawings for testing the later steps.

A project can contain partial requirements before its first drawing. The
[process, electrical and functional views](plant-context.md) refer to the same equipment.
An engineer can draw directly in a standalone schematic. Project edits can persist while a proposal
is open. They need reversible deltas. Review alone does not guarantee atomic writes across files.

### Native project ownership

The editor and generators use the same native device, placement, port and connection
types. KXP holds the project facts and membership. KXS stores the drawing objects used
by the editor and renderer. The project must remain editable after handover without a
script, model account or conversation. A later agent reads the current saved project,
including manual changes, before proposing another revision.

A script is optional authoring input. A CLI job can also hold the only draft inside its
own directory. Use the [native handover](engineering-sdk.md#script-independent-handover)
to put the project outside that directory. Keep job inputs and reports separately when
they are needed to reproduce a run.

## Work packages

For the engineering agent use its [implementation packages](../README.md#agent-implementation)
and [independent acceptance](../README.md#agent-acceptance). For Schema follow the
[current iteration](../README.md#next-iteration) and [checks by step](../README.md#implementation-checks).
Both projects use the module boundaries below and test the same
[reference jobs](schematic-integration.md#reference-jobs) through each supported caller.
The [CLI guide](engineering-sdk.md) covers available commands. The [SDK contract](sdk-contract.md)
describes the target drawing API and module boundaries. Windows accessibility exposes the
visible planner workflow separately.

### Integration order

For Schema begin with a [partial heating brief](../README.md#first-project).
Verify the generated result against the [CH test standard](schema-norms.md#company-test-standard)
and [release criteria](../README.md#release-table). Deferred transports stay
outside the [release decision](../README.md#release-decision).

## Ownership and boundaries

| Fact | Owner | Editing rule |
|---|---|---|
| Project membership, plants, aggregates and project points | [kxproject](../../kloxy/crates/kxproject/src/lib.rs) in the [KXP solution](../decisions/2026-12-10-project-like-a-solution.md) | The project lists relative paths. A standalone schematic remains usable. Resolve deviations when it rejoins. |
| Devices, terminals, placements, wires, nets and labels | [kxmodel](../../kloxy/crates/kxmodel/src/edit.rs) with [kxkxp](../../kloxy/crates/kxkxp/src/lib.rs) for KXS | Edit by ID through typed operations. Check connectivity at actual endpoints. Preserve manual changes on regeneration. |
| Channel assignment | [kxplc](../../kloxy/crates/kxplc/src/lib.rs) and the PLC record of the schematic | Resolve the [project point key](../decisions/2026-12-15-project-articles-and-data-points-in-the-project-file.md) at the boundary. A rename must preserve the intended channel or produce a conflict. |
| [Symbol classes and library views](../decisions/2026-12-21-symbol-classes-and-library-views.md) | [kxmodel](../../kloxy/crates/kxmodel/src/kind.rs) owns class and role. [kxsdk](../../kloxy/crates/kxsdk/src/symbols/meaning.rs) projects them for the explorer and agent search. | Group graphics across sources by class. Keep variants within one source, kind and view. [Personal folders](../../kloxy/desktop/src/symbols/personalLibraries.ts) reference individual source symbols. Link placements by device ID and verify ports separately. |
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
- **Intelligence.** The [internal SDK and exported contract](../decisions/2026-12-22-local-engineering-sdk.md) gives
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
| App | `kxdesk`, `kxcli` | Tauri bridge and React desktop UI, plus local CLI discovery, planning jobs and native copies above `kxcore`. |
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
