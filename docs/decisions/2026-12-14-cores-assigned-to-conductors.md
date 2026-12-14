---
title: A cable core is assigned to a conductor as its attribute; a core symbol is a view of it
status: accepted
---

## Context

A cable's cores carry the conductors between its ends. EWF shows that only by drawing a core symbol on the wire, which
takes room on the sheet and can only be done on the sheet. Planners assign cores in the connection list or at the
wire, often before the cable is drawn at all.

## Decision

In kloxy projects the core a conductor runs in is an attribute of the conductor (`ConductorAttrs::core`, cable and core
name), set from the connection list or the properties of the wire through `Edit::SetCore`. A core symbol drawn on a
conductor says the same and counts as a view of that assignment. EWF keeps cores only as drawn core symbols: it
refuses the attribute with the reason, and writing a kloxy project to EWF names every assigned core as a loss.

## Consequences

- Lists and checks read a core's conductors from both: the attribute and the core symbols.
- The check names a core on more than one connection, the free cores of a cable in use, a core the cable does not
  have, and a conductor between two places without a core.
- Deleting a cable takes its cores off the conductors.
