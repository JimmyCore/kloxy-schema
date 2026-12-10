---
title: One I/O box in the circuit; the card page keeps its channel rows
status: accepted
supersedes: 2026-12-09-plc-one-io-box.md
---

## Context

The decision before made every view of a channel the same I/O box, the card view included. A box is 136 by 100 pt:
the 16 channels of a card do not fit on an A3 sheet as boxes, the compact channel rows of the EWF representation
(720 by 20 pt, a table with reference, address, data point, terminal, plant and description) do, and existing
schematics draw cards that way.

## Decision

- In the circuit every channel is the same "SPS-E/A" box. It varies only by its number of terminals (one, two,
  changeover); a box hanging below wires from above is the same box mirrored. Input or output, signal, address and
  data point are fields filled from the channel.
- The card page keeps one channel row per channel. The rows are drawn by plugging the card, not taken from the
  library; the library group "SPS-E/A" holds the three boxes, next to cards, CPUs, holders, card reference and supply.
- Swapping a box for another number of terminals keeps the side it hangs on. Boxes of an earlier library with the
  terminals at the top become the mirrored box when a project is opened or a template inserted: same place, same
  wires, same link.
- The first set (channel tiles, card overview, station) is removed.

## Consequences

- One box to place from the menu, the AI tools and the generator.
- The card page looks as in existing EWF schematics; the cross references between row and box stay native.
