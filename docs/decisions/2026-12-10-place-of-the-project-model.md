---
title: Where the project model lives, and how many schematics a project has
status: open
---

## Context

The project grows beyond the schematic: parties, building structure, plants, offers, orders, documents. `kxmodel` is
the typed model of a schematic in the base layer and depends on nothing; `kxcatalog` holds master data. The project
objects need ids, operations, undo deltas and rules like the schematic, and the schematic refers to plants and
locations of the project. Today one sidecar belongs to one EWF file.

## Options

- **New crate `kxproject` in the format and data layer:** depends on `kxmodel` for ids, operations and the undo
  traits; holds the project model and its invariants, no files and no UI. Stores and adapters below ports as in
  DATA; features (`kxdocs`, `kxplant`) use it.
- **Inside `kxmodel`:** one model for everything; simpler references, but the schematic model grows by offers and
  addresses and every crate sees them.
- **In `kxsdk`:** close to the rules, but domain logic and plain data mix again.

Schematics per project:

- **Several:** a project holds a list of schematic documents (one per cabinet or trade), each EWF or kloxy; plants
  and locations belong to the project, not to one schematic.
- **One:** a project is one schematic; other cabinets are other projects linked by reference.

## Recommendation

`kxproject` in the format and data layer, and several schematics per project. The schematic keeps references to
plant and location ids, the project owns them, and the layer rule stays untouched.
