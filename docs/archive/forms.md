---
id: FORM
title: Own sheet layouts
status: archived
summary: Own sheet layouts: typed forms, title block fields from the field catalog with the ISO 7200 check, form editor, form per sheet type, swapping the form of existing sheets, forms for agents.
branch: forms2
---

## Goal

A company makes its own sheet layouts (forms) in kloxy, saves them in its standard and says which sheet type uses
which form. Nothing in a form is fixed text that should be data: every field in the title block is a typed field
from the field catalog ([LIST-1](../plans/lists.md)), and changing a form on existing sheets is one proposal.

A form holds:

| Part | Holds |
|---|---|
| Sheet | size (A4, A3, A2, custom), orientation, margins, frame after ISO 5457 or own |
| Zones | path columns (count, width, start number, label position), optional rows A–F, used by cross references (IEC 61082-1) |
| Title block | lines, texts, logo and fields: project, company, client, sheet (number, title, sheet type, DCC after IEC 61355), plant, location, revisions (last n with index, date, author, text), drawn and checked by |
| List areas | where list rows go: rows per page, row height, columns linked to the columns of a list definition |
| Drawing area | where the schematic may lie ([nothing outside the sheet](../decisions/2026-12-07-nothing-outside-the-sheet.md)) |

Sheet types (cover, contents, revisions, legend, overview, circuit diagram, principle diagram, cabinet layout, PLC
overview, terminal plan, cable plan, list) each have a form and a DCC; the assignment is a setting ([SET](settings.md),
"Sheets and forms"), so a client profile can bring its own title block.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| FORM-1 | Form model: typed form (sheet, zones, title block with field keys, list areas, drawing area); read from EWF forms, written back byte-exact where unchanged; kloxy store for kloxy projects | every form in the company folder reads into the model and writes back unchanged | done |
| FORM-2 | Title block fields from the field catalog with format (date, index, upper case); check of the required fields after ISO 7200 per sheet type; in EWF what EWF variables can carry, the rest reported | a form missing "revision index" is flagged; the fields fill on the sample project | done |
| FORM-3 | Form editor: canvas with the drawing tools, fields placed from a searchable field list, path grid editor with live preview, list area editor bound to a list definition; presets A3 landscape and A4 portrait; import of a frame from DXF | a planner builds a company A3 form with logo, 20 paths and a title block in under 15 minutes | done |
| FORM-4 | Library and assignment: forms in company and project, versioned; sheet type → form and DCC in the settings; new sheets take the form of their type | a new terminal plan sheet gets the terminal plan form without asking | done |
| FORM-5 | Change the form of existing sheets as one proposal: what moves, what would lie outside the sheet, cross references whose path number changes | swapping the form of 30 sheets shows the affected objects and is one undo step | done |
| FORM-6 | Agents and SDK: agents use the form of the sheet type and read zones; forms in the public interface | an agent's new sheet uses the assigned form and its path grid | done |

## Notes

- Forms are master data; the settings window links to the editor and holds only the assignment.
- Swapping a form exists today for EWF (`kxewf::session::formswap`); FORM-5 builds on it.
