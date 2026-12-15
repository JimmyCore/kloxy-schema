---
title: Project articles and data points are objects of the project file; the channel binding stays in the PLC project
status: accepted
---

## Context

A project needs articles no schematic draws (spare parts, glands, small material), and its data points exist before
anything is wired: the planner lists them per plant and aggregate and binds them to a PLC channel later. EWF has no
place for either, and a kloxy schematic covers one cabinet while a plant's data points belong to the whole project.

## Decision

Both are object kinds of the project file (`.kxp`): `ProjectArticle` (article, quantity, unit, text, purpose, plant,
cabinet) and `DataPoint` (plant, aggregate, AKS function and number, channel class or bus, signal, text, alarm class,
BACnet object and instance). They work the same for an EWF and a KXS schematic, because both belong to a project.
A data point's key is `plant.aggregate.function+number` (`H12.PU001.S01`) and is unique per project.

The PLC project of the schematic keeps which channel carries a data point, under that key (`plc.assign dp=…`). The
data point does not store its channel, so there is one source for the binding.

## Consequences

- The bill of materials, the parts list and the offer count a project article by its quantity with the devices of
  its article; the list `projektartikel` shows them as rows to add, edit and delete.
- The data point list joins a project data point to the drawn one with the same key, or shows it as a row of its own
  with the channel the PLC project binds it to; `plc.assign` offers the project's data points as demands.
- Every change is one undo step of the project file, or a step of the AI proposal.
- A schematic without a project file has no project articles or data points; adding one says why.
