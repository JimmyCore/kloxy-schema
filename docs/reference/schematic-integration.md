# Schematic integration and acceptance

The [schematic blueprint](architecture.md#work-packages) maps all work packages and their handoffs.
Use this H01 case as the first job in the [complete schematic matrix](../plans/schematic-completion.md#reference-jobs).
The [release decision](../plans/schematic-completion.md#release-decision) identifies the owners of the remaining evidence.
Use [STATUS](../STATUS.md) to find the current stages. This page describes the shared test.

## Who provides the evidence

| Test input or result | Responsible plans |
|---|---|
| Clean KXP and KXS, standalone file, linked EWF and adapter scenarios | NAT |
| Shared point edit, command history and recovery after conflict | ARC |
| Initial room quantities, source decisions and deferred inputs | [PLAN pilot](../plans/preplanning.md#school-and-heating-group-pilot) |
| Plant capture, fixture bindings, generated drawing and regeneration | GEN |
| Task scope, proposal checks and benchmark protocol | AI |
| Independent circuit expectations and blind cases outside H01 | INT |
| Process path, frozen functional requirements and independent checks across views | [PLANT pilot](../plans/plant-reasoning.md#pilot) |
| Desktop approval, variant choice, bounded repairs and evidence for the first displayed draft | [DRAFT acceptance cases](../plans/checked-draft.md#acceptance-cases) |
| External assistant access, filtered evidence and isolation before local approval | [MCP acceptance matrix](mcp-contract.md#acceptance-matrix) on the same inputs |
| Applicable rule profile and findings tied to specific objects | NORM |
| Interactive latency, resource baseline and repeatable workload | TEMPO and EFF |
| Release measurements on the reference machine | PERF |
| Desktop, MacSchema and field acceptance using the DAY workflow | DELIVERY |

Use the existing ARC point-edit test as the common starting point. NAT, ARC and DAY are archived.
Keep implementation tests in the owning module. Record [manual acceptance](../STATUS.md#manual-acceptance) separately.
Use private working copies of a shared fixture and preserve the original for repeatable comparisons.

## How a request becomes a drawing

1. Accept natural language, a selection or a source document. Resolve the plant, device role and relevant
   company rules. Keep a citation or a user decision for each material assumption.
2. Query typed objects and their electrical connections. A small rendered region can clarify overlapping labels.
   The source of connectivity is the model. The agent never edits EWF records or KXS JSON lines directly.
3. Before generating anything, record what must exist, which connections are required or forbidden, what may
   stay open, which manual edits must survive and which facts remain unknown. Resolve blocking conflicts.
4. Use existing engineering operations to select or compose compatible assemblies. The generator handles
   placement, routing and numbering. Return an inspectable proposal with affected objects and reasons.
5. Compare the result to the original expectations and applicable rules. A generator reporting success cannot
   certify its own output. Repair within the approved scope or show the outstanding issue. Keep the engineer
   in charge of acceptance.

## Shared acceptance scenario

For a new design, first use the [PLAN pilot](../plans/preplanning.md#school-and-heating-group-pilot)
to prepare the approved H01 inputs. For a retrofit, start directly from the existing drawing.
Use a small synthetic H01 fixture for integration. Keep blind evaluation families separate. No live provider
is needed for the deterministic run.

> Add run feedback to pump PU001 in H01 like the neighbouring group. Keep the terminal I moved by hand.

| Step | Evidence to keep |
|---|---|
| Create | With an empty profile and no EWF installation, create a KXP and KXS. Also open the KXS alone. Record accessed source files and format choice. |
| Understand | Supply two similar pumps and a conflicting signal in a source document. Show the candidate IDs, relevant circuit path, conflicting evidence and one focused question. No edit before resolution. |
| Propose | Resolve the signal from a reviewed fixture. Show the new point, physical endpoints, channel, affected sheets and retained terminal position. Reject a plausible but incompatible copy. |
| Interrupt | Edit an unrelated label, then change a proposed channel while the agent works. Reject the stale binding, keep the manual changes and test cancellation. |
| Verify | Recompute a fresh proposal. Inject a swapped destination with unchanged counts and separately hide a label. Each faulty variant fails the appropriate independent check. A valid variant passes. |
| Persist | Accept as one local step, undo and redo. Save and reopen. Resolve the same object identities and endpoints. Repeating the request produces zero additional changes. |
| EWF compatibility | With the shipping registry, create and reopen EWF, edit a linked sheet, save back and re-read an external change. Verify untouched bytes, conflict handling and loss reports. A native-only pass cannot clear this check. |
| Adapter extension | Register the test adapter alongside EWF. Exercise the same application import and export entry points for both. Verify that each reports its own capabilities and that native KXS still works with an empty test registry. |
| Measure | Repeat editing on the large fixtures during offline agent replay. Report input latency, CPU time, memory and queue bounds. Separate deterministic checks, real model trials and human review. |

The integration evidence belongs in the existing test and benchmark reports. Record unavailable checks as
unverified. Offline replay proves the tool path. A judgement about model quality requires separate unseen
tasks, reviewed answers and repeated runs with the same model.
