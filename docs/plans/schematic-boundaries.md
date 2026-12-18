---
id: ARC
title: Separate schematic use cases from workspace state and unify proposals
status: ready
---

## Goal

Change a plant and its drawing as one reviewed local operation. Keep the existing single-document workspace.
Give the editor and the built-in agent the same domain behaviour, including refusal, recovery and undo.

## Scope

One owner for the project and schematic edit boundary in `kxcore`. Trace [solution](../../kloxy/crates/kxcore/src/docs/solution.rs),
[AI commands](../../kloxy/crates/kxcore/src/ai/commands.rs), [history](../../kloxy/crates/kxcore/src/workspace/history.rs)
and [proposal handling](../../kloxy/crates/kxcore/src/ai/proposal.rs). Some typed tools already carry project
deltas. A generic command that also edits project data can be rolled back by `fold_kloxy_steps_since`.
Preserve that protection until the operation has a complete replacement. Reuse existing domain owners and layers.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| ARC-1 | Trace one H01 point addition and one reassignment through editor, agent, script, proposal and history. Identify ownership and current refusal paths. | Characterisation tests record changed IDs, permissions, revisions, deltas and rollback for a successful and a rejected call. The same fixture works on a standalone schematic with project-only actions explicitly unavailable. | open |
| ARC-2 | Separate planning from mutation for that operation. Put the typed request, scoped inputs, validation and result in the existing owning domain module. Keep coordination in the core. | A headless test computes the intended change or a typed finding with no UI, file I/O or workspace. UI and agent calls resolve to the same operation. No duplicate model, peer dependency or unrestricted workspace handle enters the module. | open |
| ARC-3 | Resolve stable project IDs and schematic references at the boundary. Check point keys, channel assignments, tag changes and standalone reconciliation. | Rename PU001 with an assigned point, reopen and verify the original identity and destination. A collision or ambiguous external code causes a finding before any write. Undo restores the old key and mapping. Closed drawings follow existing reconciliation rules. | open |
| ARC-4 | Extend the existing proposal and history path to group the authorised local edits. Revalidate relevant revisions and permissions at apply time. | Accepted point and drawing changes undo and redo together exactly once. Inject failure after the first edit, revoke permission and change a touched field mid-proposal. No partial change survives. Discard preserves an unrelated manual note. Direct, delegated and scripted calls obey the same scope. | open |
| ARC-5 | Route a second operation through the verified boundary. Remove the duplicated implementation for covered paths and guard the boundary in existing architecture checks. | A second use case needs no new special case in command folding. Existing fallback still rejects unsupported mixed edits. Layer checks, old proposal tests and save/reopen tests pass. A core-only domain rule moved down is covered at its owning layer. | open |

## Notes

Work in order. Agree the fixture IDs and result fields with INT after ARC-1. Keep code-based references for
standalone files and the [existing channel owner](../decisions/2026-12-15-project-articles-and-data-points-in-the-project-file.md).
Do not introduce an on-disk migration, global event bus, generic plugin system or a second mutable project.
Use the [integration scenario](../reference/schematic-integration.md) for the joint check.
