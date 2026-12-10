---
title: Every view of a PLC channel is the same I/O box
status: superseded
superseded-by: 2026-12-10-plc-io-box-card-rows.md
---

## Context

The PLC library holds two sets of symbols for the same thing. The first design (after IEC 61082) has channel tiles,
a card overview and a station symbol; the second, built to match how existing EWF schematics draw PLCs, has boxes in
the circuit, channel rows on the card, cards and CPU/holder symbols. In the library a drawer finds "SPS-Boxen",
"SPS-Kanalzeilen" and "SPS-Kanäle" side by side, all showing an input or output, each with its own look. The code
carries both sets through placing, following, lists and the AI tools.

## Decision

- A PLC card is a device; its channels are its connections. Every view of a channel, in the circuit or in the card
  view, is the same "SPS-E/A" box.
- The box varies only by its number of terminals (one, two, changeover). Up or down is a mirror, not a symbol.
  Input or output, signal, address and data point are fields filled from the channel, not separate symbols.
- The card view is a header with the card's channels as I/O boxes. CPU and holder keep one generated symbol per
  type with their slots.
- The stored kind follows where a box is placed (card view or circuit), so the native cross references of EWF keep
  working; the drawer sees one library entry.
- The first set (channel tiles, card overview, station) is removed; drawings that use it are converted with symbol
  swap, wires kept.

## Consequences

- One code path for placing, following and listing channels; the AI tools and the generator place the same box.
- Projects drawn with the first set change their look once, on conversion.
