---
title: The drawing is the PLC; jumpers and signals stay beside it
status: accepted
---

## Context

The PLC lived twice: as data in the project file (stations, cards, channel uses) and as symbols in the schematic.
Planning without a drawing made stations that no sheet showed, and the two drifted apart (cards without a PLC,
PLCs without a symbol, phantoms after reopening). EWF's own representation (CPU, card pages with channel rows,
boxes) holds stations, cards, addresses, data points and texts, but has no place for a card's jumpers and settings,
the signal of a channel or the device it serves.

## Decision

- A PLC exists only with its drawing. A new station puts its CPU on the pointer; plugging a card draws its card
  page. Stations, cards, slots, addresses, data points and texts are read from the drawing.
- Jumpers, settings, signals, devices and bus addresses stay in the project file, bound to the CPU or card symbol,
  and are laid over what the drawing gives. They follow the symbol when it is renumbered or moved to another slot.

## Consequences

- No PLC data without a symbol, so nothing to adopt, bind or drop when the drawing changes.
- Deleting a card symbol drops its extras; undo brings both back.
- E-Line modules (no slots, no card page) are not drawn yet and cannot be planned until they get a symbol.
