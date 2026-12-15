---
id: LIST
title: Lists defined by the company, edited like a spreadsheet
status: archived
summary: Lists defined by the company and edited like a spreadsheet (LIST): list definitions, grid editing, cables and cores, project articles and data points per schematic plant; done.
branch: cables
---

## Goal

Every list is a definition the company can change or make new, and every list opens with one click in the top bar
as a table that is edited like a spreadsheet. A list never holds data of its own: it is a query on the model, and a
cell is one attribute of one object ([lists are views of the model](../decisions/2026-12-10-lists-are-views-of-the-model.md)).
Editing a cell is the same operation as editing the object on the sheet, checked by the same rules, undone by the
same undo.

A list definition (master data, company or project, versioned text):

| Part | Holds | Example |
|---|---|---|
| Source | one object kind of the model | terminals, cables, cores, devices, articles, data points, PLC channels, sheets, plants |
| Scope and filter | where, and conditions on fields | plant `=H12`, location `+SGK01`, signal kind = DI |
| Grouping | rows per group, sum and count per group | bill of materials: one row per article with count |
| Sort | by fields, natural order for tags and terminal numbers | `-X1:1, -X1:2, -X1:10` |
| Columns | field from the field catalog (also across relations: terminal → cable → core colour) or a computed value; header per language, width, alignment, format and unit | "Ader", "Ziel", "Querschnitt mm²" |
| Output | table in the app, sheet on a form with a list area, CSV, Excel, PDF; page break per group | terminal plan one page per strip |

Today's lists (contents, bill of materials, terminal plan, cable list, device list, I/O list, parts list, plant list)
become shipped definitions on the same engine.

The grid (a tab like a sheet tab, opened from the top bar for the list of the current sheet, or any list):

- Select cells and ranges, copy and paste to and from Excel, fill down, find and replace, sort and filter per column
  (only the view, never the data), frozen header, column widths per user.
- Three kinds of cells, visible at a glance: **bound** (editable, writes the attribute), **derived** (tag from sheet
  and path, cross reference, target of a core, counts: read-only, jumps to its source), **computed** (read-only).
- One action (a cell, a paste, a fill) is one step: one transaction through the model operations, checked by
  `kxsdk::rules::check`, one undo step. A rejected step changes nothing; the cells that block it are marked with the
  reason in one line, and "only the valid ones" is a new step.
- A cell on a grouped row writes to every object of the group and says so first ("betrifft 12 Geräte").
- The grid follows the model live by ids; an open AI proposal shows its cells in the AI colour.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| LIST-1 | Field catalog: every attribute of the model's objects and their relations, named, typed, with unit, writable or derived, and the operation that writes it; shared by lists, forms, filters and the SDK | every column of today's lists is a catalog field; a test fails when a model attribute has no catalog entry | done |
| LIST-2 | List engine: definitions as data (source, scope, filter, group, sort, columns, output); today's lists rebuilt as shipped definitions | parity test: every shipped definition gives the same rows as today's list on the sample project | done |
| LIST-3 | Grid, read-only: button in the top bar, tab per list, sort, filter, find, copy to Excel, live update by ids, jump from a derived cell to its source | the terminal plan of the sample project opens in one click and follows a wire drawn on the sheet without reopening | done |
| LIST-4 | Grid, editing: bound cells, ranges, paste from Excel, fill down, find and replace; one transaction per action, rules, undo shared with the sheet; blocked cells with reason; grouped rows with their count | pasting 40 article numbers from Excel is one undo step; a paste that breaks a rule changes nothing and marks the cells | done |
| LIST-5a | Cable as an object of its own ([decision](../decisions/2026-12-11-cables-are-cables.md)): cable kind next to devices with tag, article, from and to, length, laying, purpose; a cable symbol is a view of it and a cable may have none; the EWF adapter reads each cable symbol into a cable; lists, checks and the offer count cables from there | a cable entered without a drawing is in the cable list and the offer, and drawing it gives no second cable | done |
| LIST-5b | Cores and type data: cores as parts of the cable (number or colour, cross-section, use); type data (shielded, outer diameter, cores, cross-section) from the article master; cables and cores stored in `.kxs` | a cable with article `NYM-J 5x2,5` shows five cores and "geschirmt: nein" without typing them, and saves and opens unchanged | done |
| LIST-5c | Rows in the cable list: add and delete rows in kloxy projects; in EWF blocked with the reason; deleting is a proposal that shows what it touches (placed cable, cores on wires) | adding a cable in the cable list of a kloxy project gives a cable the sheet can use; the same row in an EWF project is blocked with the reason | done |
| LIST-5d | Cores on conductors ([decision](../decisions/2026-12-14-cores-assigned-to-conductors.md)): a core is assigned to a drawn conductor from the list or the sheet; a free core, a core used twice and a conductor between field and cabinet without a core are findings | the cable list shows per core the conductor it carries, and a core used twice is a finding | done |
| LIST-5e | Other objects without a drawing as rows ([decision](../decisions/2026-12-15-project-articles-and-data-points-in-the-project-file.md)): data points and project articles (spare parts, glands, small material) as objects of the project file, for EWF and KXS schematics; rows added, edited and deleted in their lists and by the AI; articles count in the bill of materials by quantity | a data point added in the data point list is a row there and binds to a PLC channel by its key | done |
| LIST-5h | Plant codes per schematic: a plant belongs to the schematic that draws it; its code is unique in that schematic, and another schematic of the project may use the same code. A setting (company default, project value) makes codes unique in the whole project instead. Lookups by code, the project reconcile and the takeover of a schematic follow the scope | two schematics of one project each have a plant =H12 with its own name; with the project-wide setting the second one is refused with the reason, and switching to it names the codes used twice | done |
| LIST-5i | Project articles and data points of a schematic without a project: it keeps them in a project file of its own (inside the KXS folder, next to an EWF schematic) with the same editing and undo; creating a project or adding the schematic to one takes them over in that step, and a data point whose key the project already has is shown as a conflict to decide | an article and a data point added before the project exist after "Projekt erstellen"; adding a schematic whose data point key the project has shows the conflict and takes nothing silently | done |
| LIST-5j | Counting: the offer counts project articles with the devices of their article and data points of the project on both stores; quantities keep their unit, so a bill of materials shows 12 m and not 12 pieces | an offer position on an article counts a spare part of that article; a cable duct of 12 m shows as 12 m | done |
| LIST-5k | Data points complete: aggregate, function and number can be changed and the channel binding follows; deleting a bound data point unbinds its channel in the same step and says so; a channel bound to a key without a data point is a finding; a data point of a plant the project lacks takes the plant of the schematic | renaming PU001.S01 to PU002.S01 keeps its channel; deleting a bound point frees the channel; undo restores both | done |
| LIST-5l | Editing everywhere: plant and cabinet cells of a project article, the data point list shows signal, alarm class and BACnet, and a properties form edits one project article or data point with every field of the catalog | each field set in the form or the grid is one undo step and shows in the list | done |
| LIST-5f | Cable data in the grid: in kloxy projects the cells of the cable list (text, cores, cross-section, shield, outer diameter, from, to, length, laying, purpose, and the article of a cable without a symbol) write the cable's record, also of a cable without a symbol; article, description and terminal number cells work on kloxy projects through the same operations as the properties; EWF offers no column of the cable's record | cells of a drawn and an undrawn cable set in one undo step and the type data follow the article; the same columns are not editable in EWF | done |
| LIST-5g | Cables without a symbol by the AI: add (with their data, several in one step), rename and delete them with the same functions as the cable list, as a proposal; the cable list renames a cable with its own command, tags stay read-only in the grid | the AI adds a cable with length and ends in the sample project | done |
| LIST-6 | List editor: company and project definitions, live preview on the open project, computed columns from a small typed expression set (join, if, count, sum, lookup), presets from standards (IEC 62027 parts list, ISO 16484-3 GA function list); a definition with an unknown field is flagged, never dropped | a planner makes a "Kabelliste mit Aderfarben" in under five minutes without help, and it appears in the top bar | done |
| LIST-7 | Output: list areas of forms ([FORM](../archive/forms.md)) filled from a definition, page break per group, header repeat, reserve rows; CSV, Excel and PDF from the same definition; in EWF the four list object families stay list objects, other lists become table sheets | the same definition gives the sheet, the Excel file and the PDF with the same rows | done |
| LIST-8 | Agents and SDK: agents read lists and write cells through the same path, as a proposal; definitions in the public interface | an agent fills missing article numbers from the grid as one proposal | done |

## Notes

- Tags stay read-only in the grid: [tags in the list grid](../decisions/2026-12-10-tags-in-the-list-grid.md).
- Free columns ("Bemerkung") are attributes the company defines on the object kind
  ([objects with attributes](../decisions/2026-12-09-objects-with-attributes.md)), so they travel with the object
  and never live only in the list.
- Own definitions are files in the company and project folder ([own list definitions as files](../decisions/2026-12-11-own-list-definitions-as-files.md)).
- The settings window links here from "Lists and output" ([SET](settings.md)).
