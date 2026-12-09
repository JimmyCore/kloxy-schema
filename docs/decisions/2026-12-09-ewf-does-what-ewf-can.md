---
title: EWF projects get what EWF can express, nothing pretended
status: accepted
---

## Context

EWF stores geometry, line style, symbol kind codes and device records. It has no wire type, potential, cross-section,
signal kind or persistent ids for drawing objects. Users of EWF projects never had these features.

## Decision

- EWF projects keep working with everything that can be read from EWF: nets, conductors, connection check, lists,
  terminals, AI.
- Features that need attributes (potentials, cross-sections, signal kinds and their checks) are shown disabled in EWF
  projects with "Nur in kloxy-Projekten" and the action "In kloxy umwandeln". No silent substitute pretends an
  attribute exists.
- The estimates EWF needs stay, collected in the EWF import and marked as estimated.
- Saving an EWF project stays byte-exact; converting to kloxy reports what was estimated, converting back lists what
  EWF cannot keep.

## Consequences

Only the edge (UI, saving, conversion) asks what a format can do; domain logic never branches on the format.
