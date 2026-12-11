---
title: A cable is a device with cores, and it may exist before it is drawn
status: superseded
superseded-by: 2026-12-11-cables-are-cables.md
---

## Context

The cable list should take new rows: a planner enters the cables of a plant before or without drawing them. Today a
cable exists only through its symbol on a sheet, and shield, diameter or core data are text at the symbol. A separate
cable store next to the devices would hold the same tag twice.

## Decision

A cable is a device of the schematic like any other (tag, article, place, plant) whose placements may be none. Its
cores are parts of the cable with number or colour, cross-section and use; a core is assigned to a conductor. Type
data (shielded, outer diameter, number of cores, cross-section) comes from the article master and is not typed per
cable; instance data (length, laying, purpose) are company attributes. Adding a row in the cable list creates the
device; drawing the cable later binds the placement to it. In EWF projects such rows are refused with the reason,
because EWF keeps a cable only as a drawn symbol.

## Consequences

- Lists, checks and offers count a cable whether it is drawn or not.
- Deleting a cable that is drawn or whose cores carry conductors is a proposal that shows what it touches.
- Data points and project articles without a drawing follow the same pattern later.
