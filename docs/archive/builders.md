---
id: BLD
title: Builders in either format
status: archived
summary: Builders and sheet operations for both project formats.
---

## Goal

A new schematic can be made as an EWF or a kloxy project, with the same builders and the same app. Everything that
draws for the planner (field feeders, cables, kits under the rails, macros, electrical typicals, unit chains, principle
diagrams, new sheets and new projects from the company template) writes only through the operations of the model
(`kxmodel::edit::Edit` on `Store::apply`) and does not know which store is below. The store keeps what it can: kloxy
everything, EWF what EWF can, and the builder reports what was left out. This is the ground the schema plan builder
([AGENT-Z4](ai-schema-builder.md)) and the generator ([GEN](../reference/plant-context.md#equipment-selection)) are built on, so they are format-free from
the start.

Each stage keeps the EWF bytes the builder wrote before and gives the same model on the kloxy store (parity test, as
in the converter).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| BLD-1 | Ratchet on writes: count the write paths on `&mut Session` outside `kxewf` (builders, tools, commands); the count may only fall | the count is in the architecture test and fails when it rises | done |
| BLD-2a | Form fields from the book: one rule on the model gives the text of every data field (number, neighbours, title, plant, place, index, created, project texts); the EWF session fills its fields with it | EWF bytes unchanged; the rule has its own tests | done |
| BLD-2b | The kloxy format keeps the facts behind the fields: title, index and created date per sheet, the project texts; the converter takes them from EWF | round trip and parity keep them; old files still read | done |
| BLD-2c | Add and delete a sheet with a form through `Book` on both stores, the fields of the book refreshed, undo of the sheet list | the same new sheet and the same fields on both stores; undo brings the book back | done |
| BLD-2d | Head data of a sheet (title, plant, place, index) through `Book` on both stores | parity of the head and the fields | done |
| BLD-2e | Copy a sheet through `Book` on both stores | parity of the copy and its devices | done |
| BLD-3 | Field feeders and cables through operations (`wiring::feeder`) | feeder tests give the same EWF bytes; the same feeder on the kloxy store gives the same model | done |
| BLD-4a | Kits under the rails through operations: kit and field feeder share one way to place what hangs in a path; rails are read from the model, where new rails go from `Book` and `Store` | kit placing gives the same EWF bytes; the same kits on the kloxy store give the same model | done |
| BLD-4b | New rails through operations: the rail wires and their break points, paired with the neighbour sheets by one rule of the model (`kxmodel::breaks`, `SheetEdit::LinkBreaks`) | insert tests unchanged; parity of the rails and their cross references on kloxy | done |
| BLD-4c | Capture a drawing: the selected elements as a kloxy sheet keeps them, with the placements, devices and symbol definitions they name, from either store | the same selection captured from an EWF sheet and from its kloxy copy gives the same drawing | done |
| BLD-4d | Place a drawing through operations on either store: elements at an offset, devices with their pose, texts, pin names and looks, a tag used elsewhere renewed, terminals numbered on, break points tagged after their counterparts and paired | a placed drawing captured again equals the first at its offset; the same on both stores; one undo step | done |
| BLD-4e | Macros in the app through capture and place, on either store: the selection is saved as a drawing (`.kxd`), an `.ewd` macro is read into a drawing, both are inserted through `Document::edit` | insert tests unchanged; a macro saved from and inserted into a kloxy schematic with one undo step, an `.ewd` inserted into one | done |
| BLD-4f | Own nets (`insert.net` with `own`) through capture and place: the break points of the net follow the rails of the sheet | the own-net tests unchanged; a net inserted into a kloxy schematic | done |
| BLD-4g | Rail sets and packages in the app on a kloxy schematic: `insert.net` with a rail set and `insert.kit` (also with the pointer) draw rails, break points and the package through the operations of the model, the terminal row read off the sheet | the same insert tests on EWF unchanged; rails and a package on a kloxy schematic, each one undo step | done |
| BLD-5 | Electrical typicals through operations: a list of packages and field feeders drawn side by side from explicit heights and library symbols (`wiring::group`); the AI tool keeps its own path so that each tool is recorded for the proposal | a heating group in one call on both stores | done |
| BLD-6a | Principle writers through operations: pipe legs, flow arrows and medium codes write through `Schematic` | a pipe with arrow and code gives the same model on both stores | done |
| BLD-6b | Principle readers and groups on the model: the pipe network (`graph::build` reads the style of each pipe from the EWF object), the text groups and data point marks of a placed typical, the cross references | principle tests unchanged; a placed principle typical gives the same model on both stores | done |
| BLD-7 | A new project from the company template in either store: the first sheet is made from the template and form once, then carried over for a kloxy schematic (the template stays an EWF project until it is kept as model objects) | a new project from the template opens on both stores with the same first sheet and head data | done |
| BLD-8a | "Neues Projekt" asks for the format (EWF or kloxy), the command and the dialog pass it on | a kloxy project is created and opens | done |
| BLD-8b | Live test in the app: create both formats, draw a typical, save, open again (what EWF cannot keep is listed when writing, [ADP](../archive/ewf-adapter.md) ADP-4, since every project opens as kloxy) | live: both formats | done |

## Notes

- Decisions: [one engine, two formats](../decisions/2026-12-04-one-engine-two-formats.md),
  [EWF does what EWF can](../decisions/2026-12-09-ewf-does-what-ewf-can.md),
  [kloxy in the app](../decisions/2026-12-10-kloxy-in-the-app.md),
  [sheet operations on both stores](../decisions/2026-12-10-sheet-operations.md),
  [format of a new schematic](../decisions/2026-12-10-format-of-a-new-schematic.md),
  [typicals are drawings bound to catalog fields](../decisions/2026-12-10-typicals-are-drawings-bound-to-catalog-fields.md).
- Opening and editing a kloxy project in the app is [KXA](kloxy-app.md) (KXA-4, KXA-5); BLD-8 needs them. Sheet
  operations moved here from KXA-6.
- The kloxy store side of new operations (BLD-2 and later) starts after KXA-2 is in main: new operations go through
  the store's context and register, and undo covers any new register state.
- Placing on the kloxy store needs the symbol reader of the EWF library; contacts and views (linked roles) are placed
  there only after KXA-2b, so parity for builders that place them waits for it.
