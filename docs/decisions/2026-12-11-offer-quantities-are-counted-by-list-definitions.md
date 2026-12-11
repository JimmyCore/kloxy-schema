---
title: Offer quantities are counted by list definitions and frozen when the offer is sent
status: accepted
---

## Context

An offer position takes its quantity from the model (devices of a plant with an article, data points, terminals,
cables, sheets) and its price from the article master. The planner must be able to trust that the offer counts what the
lists show, and a sent offer must never change by itself when the schematic or the master changes.

## Decision

What a position counts is a list definition built from its count (subject, plant code, article) and run by the list
engine on the schematic: the same records and filters as the device list. Positions from the model are one per plant of
the project and article; devices of plants the project does not know are left out and named. While an offer is a draft
its quantities and article prices follow the model; sending states every value (a missing price refuses the send), and
a new version is a draft with the same number that follows the model again. A sent offer is compared with the model now
per position, with the difference in amount including discount and VAT as the basis of a change order. Totals are
rounded to 5 Rappen.

## Consequences

- Counting runs on EWF schematics; on a kloxy schematic an offer shows only stated values until the kloxy store has
  list records.
- Only the open schematic is counted, not every schematic of the project.
- Terminals are counted for the whole schematic; a terminal has no plant in the records yet.
