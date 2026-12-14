---
id: ADP
title: EWF as an adapter, kloxy as the working format
status: active
branch: adp4
---

## Goal

The app works on the kloxy model only. An EWF project is read into it and written back sheet by sheet, so MacSchema
can go on editing it at any time; the company library is kept in the kloxy format. See the decision
[EWF is an adapter](../decisions/2026-12-11-ewf-is-an-adapter.md).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| ADP-1a | The adapter crate: one interface (read a file into a kloxy project with what was estimated, write a project with what the format cannot keep, what the format can hold) and the EWF adapter behind it; the conversion leaves `kxsdk`; a ratchet counts the crates that depend on `kxewf` | the conversion tests pass from the adapter crate; the layers check knows it; the ratchet holds today's count | done |
| ADP-1b | The link of an EWF project to its kloxy twin (`<Name>.kxs` beside the `.ewf`, see [sync by model diff](../decisions/2026-12-11-ewf-sync-by-model-diff.md)); with the switch "work on kloxy" an `.ewf` opens as its twin, converted when there is none | the sample opens as its twin with the same model; a second opening reuses the twin | done |
| ADP-2a | Sync by model diff: the operations that turn the sheets, the register and the book of one store into those of the other, through the id map | every edit of the kloxy parity tests, synced into the EWF original, gives the model of the same edit made on EWF | done |
| ADP-2b | Saving an EWF project on kloxy: the twin is saved, then the `.ewf` is synced and saved by EWF | saving without change leaves every EWF file byte for byte; one change alters only its sheet and what EWF derives from it | done |
| ADP-3 | Reading again after MacSchema: EWF files whose hash changed since the last sync are synced into the twin; what only kloxy keeps stays; when both sides changed the user chooses per sheet | an EWF edit outside the app (moved, deleted, new device) is taken over and the kloxy-only data stays | done |
| ADP-4 | Writing to EWF lists what EWF cannot keep (attributes, potentials, kloxy-only records) before it writes | the list names every element whose data is lost, and nothing else | done |
| ADP-4b | Readers of files from outside: limits on size, depth, count and time and fuzz targets for the EWF and kloxy readers ([untrusted files](../decisions/2026-12-11-untrusted-files.md)) | a fuzz run in the check finds no panic or hang; a crafted file is refused with a message | done |
| ADP-5 | Sheet templates in the kloxy format: a template is a drawing with its sheet head (form, kind, title); `tpl.save`, `sheet.template` and a new sheet from a template work through the operations; old `.ewd` templates are read; a command converts the company folder | the same new sheet from a kloxy and from an `.ewd` template; the converted company folder gives the same sheets | done |
| ADP-6 | Export of sheet templates as MacSchema template pages (`.ewd`) | an exported template opens in the EWF reader with the same sheet | done |
| ADP-6b | Own symbol definitions ([decision](../decisions/2026-12-11-own-symbol-definitions.md)): a typed definition (drawing, pins with names and places, fields, role, family, slots for contacts) in the model; the company library and the symbols a kloxy project keeps use it; the symbol editor writes it; EWF symbol files are read and written by the EWF adapter; a command converts the company library | every symbol of the sample and of the company library reads into a definition and writes back as an EWF symbol file with the same model; placing from a kloxy definition and from the EWF file gives the same sheet | done |
| ADP-8a | `term.plan`, `arr.wires` and `proj.designations.apply` built on the model only | each command works on a kloxy project and its EWF write-back gives what the command gives on EWF | done |
| ADP-8b | Path rule and hand-set tags ([decision](../decisions/2026-12-11-path-rule-and-hand-set-tags.md)): every hand change of a tag fixes it, pattern and fixed tags kept when the rule is off, strips split by path on the model; the placing preview shows the tag the device gets | a tag typed in the inspector, as text or by the AI survives the rule; preview and placed tag are equal | done |
| ADP-8c | Locks ([decision](../decisions/2026-12-11-locks-in-the-kloxy-project.md)): `locked` and `protected` on every kloxy element, undone through the history, written to the EWF flag | lock, copy, undo and write-back on a kloxy project behave as on EWF | done |
| ADP-8d | Principle records ([order](../decisions/2026-12-11-kloxy-records-for-plc-cabinet-and-principle.md)): units, text groups, data point marks and typicals in the kloxy project; `pr.*` and `tool.typical` on the model, linking adds the field parts through an operation | every `pr.*` command works on a kloxy project and writes back to EWF | done |
| ADP-8e | PLC records: stations, modules, assignments and settings in the kloxy project; `plc.*`, `io.module`, `io.assign` draw cards, channel rows and boxes through the operations (`io.sheets` draws list sheets and goes with the [tables decision](../decisions/2026-12-11-tables-in-kloxy-sheets.md)) | every PLC command works on a kloxy project and writes back to EWF | done |
| ADP-8f | Cabinet records: the work object with rails and ducts and the cabinet list; `cab.new`, `cab.update`, `cab.move` on the model | every cabinet command works on a kloxy project and writes back to EWF | done |
| ADP-8g | The derived data of EWF on the model for both stores: channel text fixes, label template texts, cross references and the contact mirror follow in the step of the change; a step that changes only project records marks the project unsaved on both stores | the follow-up of every parity test gives the same sheets and records on a kloxy project as on EWF; a kloxy twin written back gives the EWF files of the same command | done |
| ADP-8h | The AI proposal on a kloxy project: an open step beside the user's work, one change record per AI tool, accept, discard and undo merge only the AI's own change, saving and project-wide commands wait while it is open, as on EWF | every AI tool of the proposal tests runs on a kloxy project with the same proposal, accept and discard result as on EWF | done |
| ADP-8i | The page commands on the neutral model: `page_move` renumbers through the book (`SheetEdit::Renumber`, locations, path texts, cross references, plant records, list marks follow), `page_insert` takes a sheet of another EWF project through the adapter, the list marks follow sheet removal, `form_definition` is keyed by sheet like `form`; the company logo applied on a kloxy project says what EWF says and a picture logo taken away leaves no stream | every page command gives the same book, records and undo step on a kloxy project as on EWF; the logo tests of the kloxy twin run in their own company folder | done |
| ADP-9 | The kloxy gaps of the store ports: cross reference findings in `check.texts`, all project data in `proj.data`, change sheet, revision clouds and title block rows of a release, company logo and form texts in translation | each works on a kloxy project as it did on EWF | done |
| ADP-7a | What still answered "only EWF" on a kloxy project works there: lists over the objects of the project (plants, rooms, parties) and own list definitions with their preview, list sheets of the four list kinds as table sheets, parts overview, taking over project articles and the use check of deleting one, rules learned from a schematic, saving a sheet as a template, the PDF with its reference and web links, the discarded proposal as a version, the project values of a schematic that joins a project; a new part is tagged by the path rule at once on both stores | each of them gives the same on the EWF project and its kloxy copy in a test | done |
| ADP-7b | EWF projects open on kloxy by default (`work_on_kloxy` on): the twin writes back on save, the loss list and the conflict choice stay; what the left column, the findings, the context menu, the list overview and the standard stamp read from the session reads the model now; the workspace tests that read the session directly open with `Workspace::open_ewf` until ADP-7c converts them (the others run on the twin) | opening the sample project gives a kloxy document; the navigator, device tree, object list, findings and list overview are the same on both stores | done |
| ADP-7c | The workspace tests that read the session directly (`Workspace::open_ewf`) read the model and the store traits instead, and run on the twin | no workspace test calls `open_ewf` for a session read; what only EWF has moves to `kxewf` or `kxadapter` tests | open |
| ADP-7d | The dead EWF branches in `kxcore` go: every `doc.session` use that the twin never reaches is deleted, not re-aliased | the count of session uses in `kxcore/src` falls to what ADP-7e needs | open |
| ADP-7e | A single `.ewd` sheet (no project) opens behind the adapter; `Document.session` is gone or lives in `kxadapter` | `Document` holds no EWF session; a single sheet opens, edits and saves | open |
| ADP-7f | The ratchets fall to zero: no session use outside `kxewf`, `kxadapter` and the app | `kxewf/tests/it/architektur/{dependants,mod,rohzugriffe}.rs` and `kxtest/tests/sperrklinke.rs` count zero | open |
| ADP-10 | Adapters for standards: AutomationML (IEC 62714) export of PLC and device data; not before the user asks for another format ([format adapters, EWF first](../decisions/2026-12-11-format-adapters-ewf-first.md)) | an export of the sample reads in an AutomationML validator and lists the PLC stations and devices | dropped |

## Notes

Open decisions this plan waits on: [locks](../decisions/2026-12-11-locks-in-the-kloxy-project.md),
[PLC, cabinet and principle records](../decisions/2026-12-11-kloxy-records-for-plc-cabinet-and-principle.md),
[tables](../decisions/2026-12-11-tables-in-kloxy-sheets.md),
[path rule and hand-set tags](../decisions/2026-12-11-path-rule-and-hand-set-tags.md),
[behaviour changes](../decisions/2026-12-11-behaviour-changes-of-the-store-ports.md).
