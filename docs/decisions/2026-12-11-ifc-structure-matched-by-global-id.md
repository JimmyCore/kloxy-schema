---
title: The building structure from IFC is matched by GlobalId and never deleted by an import
status: accepted
---

## Context

Architects send the IFC model several times during a project. The planner edits names and codes by hand and links
rooms to locations and plants. A second import must not lose that work, and kloxy should not need an IFC library for
the few entities it reads.

## Decision

kloxy reads the building structure itself from the STEP text (IFC2x3 and IFC4): sites, buildings, storeys, spaces and
zones, their aggregation and the rooms a zone groups. Each part keeps the GlobalId of its entity. An import updates the
parts with a known GlobalId, adds new ones and reports the ones the model no longer has; it never deletes. A room
nested in a room lies on its floor, a zone in the deepest part above all its rooms. A code taken among siblings gets a
suffix. The import is one undo step with the project file.

Rooms, floors and buildings become locations `++` on request; their code is the path of codes from the building down,
since higher locations do not nest.

## Consequences

- Geometry, elements and property sets of the model are not read.
- A part removed from the model stays until the planner removes it; it can still be in use by a location or a plant.
