---
id: NAT
title: Native Kloxy schematics, permanent EWF compatibility and extensible format adapters
status: ready
---

## Goal

On a clean machine, create a standalone [Kloxy schematic](../decisions/2026-12-10-kxs-schematic-format.md)
(`.kxs`) or a [Kloxy project](../decisions/2026-12-10-project-like-a-solution.md) (`.kxp`) with schematics.
Ship [EWF compatibility](../decisions/2026-12-11-ewf-is-an-adapter.md) with every release. Engineers can
create, open, edit and save EWF schematics, including linked write-back and reconciliation of MacSchema edits.
New foreign formats follow the [adapter decision](../decisions/2026-12-11-format-adapters-ewf-first.md).

## Scope

One owner for creation, templates, format selection and the native open boundary. Start at
[the creation dialog](../../kloxy/desktop/src/project/dialogs/NewProject.tsx),
[the command](../../kloxy/desktop/src-tauri/src/app_cmds.rs), [pages](../../kloxy/crates/kxcore/src/plant/pages.rs)
and [the adapter](../../kloxy/crates/kxadapter/src/ewf.rs). Today the dialog and command default to EWF.
The KXS creation path checks for `main.ewm` and uses an EWF helper. Native open also lives in the EWF module.
Check the current branch before moving any code. Keep the existing extensions, project membership and crate names.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| NAT-1 | Establish a small versioned KXS fixture with an embedded symbol, form and wire, plus a KXP referencing it. Trace native and compatibility entry points. | A test opens the fixture with empty company and vendor paths, checks pins and form output, edits, undoes, saves and reopens. It identifies any remaining external reads. A separate compatibility fixture tests the existing EWF path. | open |
| NAT-2 | Build the first sheet directly with existing model operations and native persistence. Support a blank start and a native template. | With no EWF files, forms directory or external symbol libraries, both starts work. Instrumented tests show zero EWF conversions or helper files. Copying a template preserves selected defaults and leaves the source unchanged. A failed creation preserves existing targets. | open |
| NAT-3 | Put native detection and opening behind a native entry point. Supply symbol, form and routing implementations through existing contracts. Keep legacy decoding at the edge. | Current KXS opens, renders and saves with the foreign adapter unavailable. Embedded definitions survive reopening. Legacy and linked EWF fixtures still upgrade or report missing inputs explicitly. No new dependency from domain code to a foreign format. | open |
| NAT-4 | Use one format policy across the UI, backend and agent creation route. Distinguish a new schema from a new project. Follow the [company setting](../decisions/2026-12-10-format-of-a-new-schematic.md). | After the native edit and save smoke test, an unset preference selects Kloxy everywhere. Explicit EWF settings survive. New project produces one KXP and the first KXS by default. A standalone KXS opens alone and can join a project. No implicit overwrite or conversion. | open |
| NAT-5 | Exercise both paths through the released app and refresh creation instructions and format labels. | Create, place, connect, undo, redo, save, restart and validate on a clean profile. A second save changes no untouched sheet bytes. A linked EWF fixture preserves untouched bytes, reports losses and detects conflicting external edits. Record external MacSchema validation separately if unavailable. | open |
| NAT-6 | Route foreign format discovery and exchange through the existing [Adapter](../../kloxy/crates/kxadapter/src/adapter.rs) and [Registry](../../kloxy/crates/kxadapter/src/registry.rs). Extend the existing [Other test adapter](../../kloxy/crates/kxadapter/tests/it/adapter/registry.rs) beyond extension lookup. | One test registration enables import, a typed edit, export and reimport of a supported sheet through the application exchange path. Verify capability and loss reporting, an unknown format and a failed write that leaves the original intact. No format switch in the editor, model, generator or AI tools. EWF remains registered by default. | open |

## Notes

NAT-1 first. NAT-2 and NAT-3 precede NAT-4. Start NAT-6 after NAT-3 and finish with NAT-5 on both paths.
Coordinate the open signature with TEMPO-P6, which owns loading strategy. Keep EWF template requirements,
linked synchronisation and byte preservation behind the EWF boundary. Other adapters need only implement
their supported capabilities. The second adapter is a test double. EWF remains the only shipping foreign format.
Use the [handoff and integration scenario](../reference/schematic-integration.md).
