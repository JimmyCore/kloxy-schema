---
title: Plant codes are unique per schematic unless the project says otherwise; a schematic without a project keeps its own project objects
status: accepted
---

## Context

A project holds several schematics, often one per cabinet. Two of them may each draw a plant =H12, and in most
companies these are different plants. Other companies want a code to name one plant in the whole project. Project
articles and data points were objects of the project file only. A schematic without a project had none, so work done
before a project existed was lost or had to be typed again.

## Decision

- A plant belongs to the schematic that draws it (`Plant.schematic`). Its code is unique in that schematic, and another
  schematic of the project may use the same code. The project head holds the rule (`plant_scope`: `schema` or
  `projekt`), and the company setting `plants.code_scope` gives the value a new project starts with. With `projekt` a
  plant belongs to the whole project and a code is unique in it. Switching to `projekt` is refused while codes are
  used twice.
- Every lookup by code goes through `Project::plant_of(code, schematic)`. Lists, offers and the PLC show a schematic
  the objects of its own plants and of the plants of the whole project.
- A schematic without a project keeps its project articles and data points in `objects.kxp`, in the text form of a
  project file. In a KXS folder the file sits inside the folder; for EWF the twin sidecar holds it. It is edited and
  undone the same way as the project file. Creating a project, or adding the schematic to one, takes the objects over
  in that step. A data point whose key the project already holds with other values waits for the drafter's choice.
- When a schematic joins a project, the plants and places the project does not know yet go in at once. Only real
  differences are asked for.
- A data point's key is bound to a PLC channel. When the key changes, the channel follows in the same step. When the
  point is deleted, the channel is set free. A channel bound to a key that no data point has any more is a finding
  (PLC027).
- An offer counts the project articles of an article together with its drawn devices, and data points from the
  project file. An article listed in another unit than pieces (a duct in `m`) counts only its project articles, in
  that unit. The bill of materials groups by article and unit.

## Consequences

- Plants that two schematics share must be one plant of the project: either through the `projekt` rule, or by
  leaving the codes apart.
- The same device in two schematics counts once in an offer only when its plant is the same plant of the project.
