---
title: Ids per object kind, never given again; sheets have an id besides their number
status: accepted
---

## Context

A store that keeps objects needs ids that survive saving and opening. In the engine, element ids were unique on their
sheet and given in file order when a sheet was read. Placements and devices are EWF records that EWF renumbers on
save. A sheet had only its number, and the number changes when a sheet is moved. EWF stores no ids for sheets or
drawing objects.

## Decision

- Ids by kind: `SheetId` and the ids of placements and devices are unique in the project; `ElementId` is unique on its
  sheet. An element seen from elsewhere is a sheet id and an element id.
- An id is never given again: a sheet keeps the next element id (`Sheet::next_id`), the project the next sheet id.
  The ids of deleted objects stay used. A copy of a sheet is a new sheet with a new id; its elements keep their ids.
- The sheet number is what a sheet is called, not what it is. Moving a sheet keeps its id.
- kloxy projects store every id and the next ids, so reading and writing keeps them.
- In EWF projects the adapter gives sheet and element ids when the project opens (sheets by number, elements in file
  order). They hold while the project is open, through undo, redo and moving sheets. Placements and devices keep their
  EWF record numbers, which EWF may renumber on save.
- Derived objects (conductors, nets) have no id of their own in EWF; a conductor takes the id of its first piece.

## Consequences

- Converting an EWF project to kloxy fixes the ids it got when it was opened.
- Whatever names a sheet beyond the session in an EWF project (sidecar file, open tabs) still uses the sheet number.
