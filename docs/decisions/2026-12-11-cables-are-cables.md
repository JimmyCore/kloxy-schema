---
title: A cable is an object of its own with cores, and it may exist before it is drawn
status: accepted
---

## Context

The cable list should take new rows: a planner enters the cables of a plant before or without drawing them. Today a
cable is a device of class cable (`Class::Cable`) that exists only through its symbol on a sheet; shield, diameter
and cores are text at the symbol. A cable is not a device: it has no function in the plant, it connects devices,
terminal strips and places, and it is counted and ordered by length.

## Decision

A cable is an object kind of its own next to devices, with tag, article, from and to (device, terminal strip or
location), length, laying and purpose. Its cores are parts of the cable with number or colour, cross-section and use;
a core is assigned to a conductor. Type data (shielded, outer diameter, number of cores, cross-section) comes from the
article master and is not typed per cable; length, laying and purpose are attributes, extended by company
attributes. A cable symbol on a sheet is a view of the cable, and a cable may have none. Adding a row in the cable
list creates the cable; drawing it later binds the symbol to that cable. EWF keeps a cable only as a drawn symbol:
the adapter reads each cable symbol into a cable object, and rows without a drawing are refused there with the
reason.

## Consequences

- `Class::Cable` devices move to the cable kind in the model; lists, checks, offers and the AI read cables from there.
- Lists, checks and offers count a cable whether it is drawn or not.
- Deleting a cable that is drawn or whose cores carry conductors is a proposal that shows what it touches.
