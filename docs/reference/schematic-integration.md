# Finishing the Kloxy schematic editor

The immediate goal is a complete native workflow for electrical drawings. The
[Studio architecture](studio.md) guides the boundaries. The current workspace, crate layers and internal SDK
stay in place. PLC software, web HMI, a public SDK and a multi-document workspace remain outside this work.

## Work that can start together

Pick one plan per owner. Check [the current stages](../STATUS.md) before claiming work. Each first stage can
start independently. Keep shared fixtures read-only and run mutations on private copies. Record any already
implemented behaviour with a regression case before changing it.

| Plan | First deliverable | Owns | Coordinate with |
|---|---|---|---|
| [NAT](../plans/native-schematics.md) | Native and linked EWF fixtures | Native creation, permanent EWF compatibility and format adapter contracts | TEMPO-P6 for loading and saving |
| [ARC](../plans/schematic-boundaries.md) | One traced point edit with success and failure tests | Shared operation, revision checks, local history and proposal integration | GEN for the existing model, INT for typed results |
| [INT](../plans/schematic-intelligence.md) | Unseen cases and an independent answer key | Agent context, reasoning, evidence and new evaluations | AI-10 for scoring, GEN for generation, NORM for rule checks |
| [EFF](../plans/desktop-efficiency.md) | Office laptop resource baseline with offline replay | Measurement, queue limits, cancellation and cache budgets | TEMPO-P6 to P8 for specific performance fixes |

NAT supplies the native fixture for integration. ARC defines the typed request and result for the shared edit.
INT can exercise those inputs with fixtures until the operation is available. EFF captures a baseline before
optimisations and repeats the same workload after integration. Preserve the old fixture for paired comparisons.
For the shared run, ARC owns the integration test, NAT the clean-profile setup, INT the independent checks
and EFF the measurements. Keep individual branch changes focused on the owning plan.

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
