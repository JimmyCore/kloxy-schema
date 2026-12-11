---
title: Who takes the work on a device is kept in its plant, by tag, as an exception to the plant
status: accepted
---

## Context

The interface list says per device who supplies, mounts, wires and commissions it. Mostly one party takes a part of
the work for the whole plant; a few devices differ (the valve the heating installer supplies, the sensor the client
provides). Devices live in the schematic (EWF or kloxy); the parties live in the project file. The EWF format has no
place for a party, and the scope must not depend on which schematic draws the device.

## Decision

A plant holds its assignments (one party per part of the work) and a short list of its devices that differ, each by
its tag without prefix with its own assignments. The party for a part of the work on a device is the device's own,
else the plant's. Lists read it on every device row as the company name (`supply`, `mounting`, `wiring`,
`commissioning`, `planning`), and the plant's fields under `plant.` (`plant.trade.name`). The interface list is a list
definition over devices with the same rows as the device list, sorted by trade.

## Consequences

- Renaming a device in the schematic drops its exception until the tag is set again in the plant.
- A device whose plant code the project does not know shows no trade and no parties.
