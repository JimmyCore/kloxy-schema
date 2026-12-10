---
title: No inner connections in device types for now
status: accepted
---

## Context

The device plan had a stage for inner connections: bridges, switching paths, sources and loads inside a device,
entered as a table with a drawn sketch, so that potentials pass through devices (a 24 V supply feeding a coil through
a break contact). A first version was built on the branch `dev-7` (model, potentials through devices, editor table
and sketch) but not merged.

## Options

- **Keep the stage:** potentials pass through devices, the wiring rules can find shorts through bridges. Every device
  type needs more data before it helps.
- **Strike it for now:** the potentials stay as today (nets joined through terminals, cable cores and break points);
  the wiring rules work on what a net carries and on the connections of the type.

## Recommendation

Strike it for now, as the user decided. The branch `dev-7` keeps the work for a later start.

## Consequences

- The plan has no stage DEV-7; the other ids stay.
- The wiring rules (DEV-8) have no rule for a short through an inner connection; documents (DEV-10) read connections
  and options only.
