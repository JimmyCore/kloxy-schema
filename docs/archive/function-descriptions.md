---
id: FUNC
title: Function descriptions bound to the plant
status: archived
summary: Plant chapters from versioned company blocks, function lists, proposal editing, revision control and PDF and Word output.
---

## Goal

Every plant has a function description that is built from the company's text blocks, filled with the plant's data
and linked both ways to the schematic. When the plant changes, the text follows or is marked; nothing is copied by
hand and nothing goes stale unnoticed. No text boxes on sheets as the source: a sheet shows a marker and at most a
read-only excerpt that follows the text.

Two levels ([decision](../decisions/2026-12-11-function-descriptions-without-function-model.md)):

- **Simple:** text blocks per function type with placeholders on fields of the plant (tags, setpoints, articles).
  A plant gets its chapters from the typicals it contains. Enough for most projects.
- **Advanced:** a function model per plant (operating modes, interlocks, alarms, setpoints, control loops,
  schedules as objects bound to data points). Text blocks read it, and the same data feed the data point list, the
  alarm list, BACnet and the checks.

Where the text is written: [decision](../decisions/2026-12-11-function-description-editor.md) (recommended:
editor in the app, Word and PDF as output). Builds on the field catalog ([LIST](../archive/lists.md) LIST-1, [PRJ](../plans/project.md)
PRJ-4), typicals bound to catalog fields
([decision](../decisions/2026-12-10-typicals-are-drawings-bound-to-catalog-fields.md)), documents and issue
([PRJ](../plans/project.md) PRJ-9) and the plants of the project (PRJ-5).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| FUNC-1 | Text block library in the company folder: blocks per function type with placeholders on catalog paths (`plant.name`, the tag of the device with role `pump`, the setpoint of a data point), conditions (only when the plant has a role), versions; editor with a live preview on the open project | a block "Heizgruppe Pumpe" fills tag and setpoint of the sample project's heating group; a placeholder to an unknown field is flagged | done |
| FUNC-2 | Function description as a project document: chapters per plant, revision, release and issue like a sheet ([PRJ](../plans/project.md) PRJ-9, PRJ-17) | a description is issued with its revision to a party and shows up in the issue list | done |
| FUNC-3 | Assembly: chapters from the typicals and aggregates the plant contains, bound by role, in the company's order; a new plant gets its chapter, a removed one loses it | the sample project gets one chapter per plant without typing | done |
| FUNC-4 | Own text and stale marks: a paragraph can be written over per plant; when its block or the plant data change it is marked "veraltet" with a comparison of old and new; generated paragraphs follow, written ones are never overwritten | changing a setpoint updates the generated paragraph and marks the written one | done |
| FUNC-5 | Links to the schematic: from a paragraph to the devices and sheets it names and back (as in the project tree); an optional read-only text area on a sheet shows an excerpt and follows it | a click on `-M1` in the text opens its sheet; the excerpt on the sheet changes with the paragraph | done |
| FUNC-6 | Output: PDF in the company form and Word in the company template, with table of contents and revision table | the sample project's description is exported to PDF and Word with the same chapters | done |
| FUNC-7 | Function model: operating modes, interlocks, alarms with priority, setpoints with limits, control loops and schedules as plant objects bound to data points; text blocks read them; data point and alarm lists from the same objects | the interlock "Pumpe aus bei Frostgefahr" of the heating group shows in the text, the alarm list and the data point list | done |
| FUNC-8 | Checks on the function model: an interlock or alarm names a data point that does not exist, an alarm without priority, a data point without a function, a placeholder that points nowhere | each check finds a seeded fault on the sample project | done |
| FUNC-9 | Presets from standards: function lists after VDI 3814 and ISO 16484-3 as shipped blocks and list definitions the company copies and changes | a new company folder has a working set of blocks for heating, ventilation and lighting | done |
| FUNC-10 | AI: an agent drafts blocks from free text or an attached client or supplier description and writes a chapter for a plant without a typical, always as a proposal; it reads the function model | a chapter drafted by an agent is accepted or discarded as one proposal | done |

## Notes

- Replaces GA-3 and GA-7 of [GA](../plans/ga-engineering.md).
- Order: FUNC-1 to FUNC-6 give the simple level; FUNC-7 and FUNC-8 the advanced one, added per function type.
- Existing EWF text boxes are not converted; a block can be made from their text by hand or by the AI (FUNC-10).

## Using the editor

Open Funktionsbeschreibung from Dokumente und Planversand. The company library lives in
`Funktionsbeschreibungen/blocks.json` under the company directory. It starts with editable examples for
heating, ventilation and lighting. The list presets include an I/O matrix, a points list and alarm details. They group functions by kind and do not certify compliance
with VDI or ISO standards.

Use `{{plant.name}}`, `{{aggregate.tag}}` or `{{function.supply.value}}` in a block. The last example
uses a setpoint with the key `supply`. Check the preview before saving a company block. A plant-specific
override keeps its text and flags changes to its source for review. AI proposals append to the plant chapter.
Copying the chapter into the library requires a separate company save.

Register a revision before issuing the document. A changed description needs a new revision. PDF uses the
company list form and its configured report area, with A4 as a fallback. For Word, put `Vorlage.docx` beside the library and insert `{{FUNCTIONS}}`
once in a dedicated body paragraph. Word may split the marker across text runs. Without a template the editor generates a standalone DOCX.
