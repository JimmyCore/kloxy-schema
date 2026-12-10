---
title: The project model lives in kxproject; a project has several schematics
status: accepted
---

## Context

The project grows beyond the schematic: parties, building structure, plants, offers, orders, documents. `kxmodel` is
the typed model of a schematic in the base layer and depends on nothing; `kxcatalog` holds master data. The project
objects need ids, operations, undo deltas and rules like the schematic, and the schematic refers to plants and
locations of the project. Today one sidecar belongs to one EWF file. Other options were the project model inside
`kxmodel` (every crate sees offers and addresses) or in `kxsdk` (domain logic and plain data mix), and one schematic
per project (other cabinets as linked projects).

## Decision

- A new crate `kxproject` in the format and data layer holds the project model: typed objects with ids, references
  by id, operations and invariants. It depends on `kxmodel` for ids, operations and the undo traits, and has no files
  and no UI. Stores and adapters sit below ports as in master data; features (`kxdocs`, `kxplant`) use it.
- A project holds several schematic documents (for example one per cabinet or trade), each EWF or kloxy. Plants,
  locations, parties and the building structure belong to the project; a schematic refers to them by id.

## Consequences

- The layer table in the architecture reference gets `kxproject` before the crate is created.
- The sidecar of an EWF file becomes the project's link to that schematic; the project data moves out of it, without
  loss.
- Lists, checks and the generator work across the schematics of a project (a plant drawn in two cabinets).
