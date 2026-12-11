---
id: ADP
title: EWF as an adapter, kloxy as the working format
status: active
branch: ewf-adapter
---

## Goal

The app works on the kloxy model only. An EWF project is read into it and written back sheet by sheet, so MacSchema
can go on editing it at any time; the company library is kept in the kloxy format. See the decision
[EWF is an adapter](../decisions/2026-12-11-ewf-is-an-adapter.md).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| ADP-1 | Opening an `.ewf` converts it to a kloxy project in the workspace; editing, undo and the commands run on kloxy; the conversion reports what it estimated | the sample and its EWF original open to the same model; every workspace test that opened EWF passes on the converted project | open |
| ADP-2 | Saving an EWF project writes the kloxy project and writes the `.ewf` back: a sheet nothing changed keeps its bytes, a changed sheet and the project file are written from the model | open, save without change: every EWF file byte for byte; one change: only that sheet and the project file differ, and MacSchema-equal content | open |
| ADP-3 | Reading again after MacSchema: an `.ewf` newer than its kloxy project is read again; what only kloxy keeps (attributes, plant model, typicals, fixed tags) stays with its element; what cannot be matched is reported | an EWF edit outside the app (moved, deleted, new device) is taken over and the kloxy-only data stays | open |
| ADP-4 | Writing to EWF lists what EWF cannot keep (attributes, potentials, kloxy-only records) before it writes | the list names every element whose data is lost, and nothing else | open |
| ADP-5 | Sheet templates in the kloxy format: a template is a drawing with its sheet head (form, kind, title); `tpl.save`, `sheet.template` and a new sheet from a template work through the operations; old `.ewd` templates are read; a command converts the company folder | the same new sheet from a kloxy and from an `.ewd` template; the converted company folder gives the same sheets | open |
| ADP-6 | Export of sheet templates as MacSchema template pages (`.ewd`) | an exported template opens in the EWF reader with the same sheet | open |
| ADP-7 | The EWF session leaves `kxcore`: the last direct session uses go, the ratchet on them reaches zero; `kxewf` only reads and writes | the architecture test counts no session use outside `kxewf` and the adapter | open |
| ADP-8 | The commands that still need EWF are built on the model only: `term.plan`, `arr.wires`, `proj.designations.apply`, then the records of [PLC, cabinet and principle](../decisions/2026-12-11-kloxy-records-for-plc-cabinet-and-principle.md) and [locks](../decisions/2026-12-11-locks-in-the-kloxy-project.md) as decided | each command works on a kloxy project and its EWF write-back | open |
| ADP-9 | The kloxy gaps of the store ports: cross reference findings in `check.texts`, all project data in `proj.data`, change sheet, revision clouds and title block rows of a release, company logo and form texts in translation | each works on a kloxy project as it did on EWF | open |
| ADP-10 | Adapters for standards: AutomationML (IEC 62714) export of PLC and device data | an export of the sample reads in an AutomationML validator and lists the PLC stations and devices | open |

## Notes

Open decisions this plan waits on: [locks](../decisions/2026-12-11-locks-in-the-kloxy-project.md),
[PLC, cabinet and principle records](../decisions/2026-12-11-kloxy-records-for-plc-cabinet-and-principle.md),
[tables](../decisions/2026-12-11-tables-in-kloxy-sheets.md),
[path rule and hand-set tags](../decisions/2026-12-11-path-rule-and-hand-set-tags.md),
[behaviour changes](../decisions/2026-12-11-behaviour-changes-of-the-store-ports.md).
