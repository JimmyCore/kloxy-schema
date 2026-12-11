---
title: Offer quantities count over every schematic of the project from the device model
status: accepted
---

## Context

Offer quantities were counted with the list engine on the open EWF schematic, so a project with a second schematic,
or a kloxy schematic, counted only one of them.

## Decision

- Devices, cables and terminals are counted from the device model (`Devices`) of every schematic of the project,
  EWF and kloxy alike. A device is counted once even if several schematics show it (key: plant, place, tag);
  terminals are summed per schematic.
- Sheets and data points still come from the list engine on the open EWF schematic; for any other store the
  quantity is refused with a note instead of a wrong number.
- The counts agree with the rows of the lists; a test compares both on the sample project.

## Consequences

- An unreadable or missing schematic of the project adds a note to the offer instead of silently counting less.
- A single-view device that is renamed becomes a new device in the model, so its scope exception does not follow.
