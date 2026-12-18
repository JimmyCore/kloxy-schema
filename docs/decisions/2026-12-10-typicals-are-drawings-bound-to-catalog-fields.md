---
title: Typicals are drawings bound to catalog fields
status: accepted
supersedes: 2026-12-09-typical-format.md
---

## Context

A typical turns one aggregate, plant or cabinet part of the engineering model into drawn objects. Today there are
four kinds, each in its own format: kits under the rails, field feeders, electrical typicals and principle typicals,
and unit chains. Companies must be able to make their own without a developer, and the generator must stay
deterministic. Lists and title blocks already read project data through the field catalog by path
([LIST](../archive/lists.md), [PRJ](../archive/project.md)).

## Decision

- A typical is a captured drawing plus data, in one format. The kits, field feeders, typicals and chains of today
  move into it. A script hook per typical (`kxscript`, limited, deterministic) is allowed only where data cannot say
  it, such as sizing tables or computed counts.
- The drawing is kept as kloxy model elements (devices, placements, wires, texts), not as the bytes of a format. A
  symbol is named by its library id with turn and mirror against its kept definition, as a kloxy schematic names it.
  The elements have their own ids. Placing a typical gives new ids through the operations of the store and records
  the typical as their origin. So a typical is placed the same way on both stores ([BLD-5](../archive/builders.md)).
- Placeholders are bound to fields of the catalog by path: relative to the subject of the placeholder (device,
  plant, terminal), or absolute with the subject as first segment (`plant.code`, `device.plant.code`,
  `device.article`). They are resolved like a list column. An unknown path is shown with its reason and never
  dropped. A field that is missing is added to the catalog first.
- Parts that appear only for a parameter value (`drive = fu`, `connection = modbus`), connection points (rails, I/O
  channel, terminal line, bus in and out), and the aggregate type and variant served are data of the typical.
- Typicals are company master data behind the repository ports ([DATA](../archive/master-data.md)) and have a
  version. A project records which version drew which object.

Agreed with the owners of the field catalog (PRJ, LIST) and of the kloxy schematic (KXA).

## Consequences

- "Als Baustein speichern" on a selection is the main way a company builds its library. It captures elements of
  either store as model elements.
- Title blocks, lists and typicals read the same fields; renaming a field in the catalog reaches all of them.
- A newer version of a typical can be offered as a change for the objects an older version drew.
