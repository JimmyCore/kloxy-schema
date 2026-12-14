---
title: Where a kloxy project keeps locked and protected elements
status: accepted
---

## Context

`mod.lock`, `mod.unlock`, `mod.unlock.page` and `mod.protect` work only on EWF, where the lock is a flag of the EWF
object. The kloxy format keeps `locked` only on devices that belong to the form (PLC card rows). With EWF as an
adapter the lock must live in the kloxy project and be written back to EWF.

## Options

1. A `locked` (and `protected`) attribute on every kloxy element, undone through the history, written to the EWF flag.
2. A list of locked ids per sheet in the sheet file.
3. A sidecar file beside the project.

## Recommendation

Option 1: the lock belongs to the element, travels with copy and paste, and the history undoes it like any change.

## Consequences

A schema change of the sheet items; the converter maps the EWF flag both ways.
