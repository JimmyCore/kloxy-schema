---
title: Sheet layout rules warn, they do not refuse
status: accepted
---

## Context

Two rules were missing: a field device above the terminal line, and a wire without an end. Refusing them in
`rules::check` would also block legitimate drawings (special layouts, wires drawn in several steps).

## Decision

Both are findings, not refusals. A field device standing above the terminal line of its sheet in the column of one of
its terminals is a warning with source "Blattaufbau". A wire without an end is the existing connection warning "open
wire end". `rules::check` keeps refusing only what can never be right (off the sheet, locked).

## Consequences

- Mouse and AI may draw such states; the findings list shows them and jumps to the device.
- The check is a heuristic on the sheet model: a device hanging below another terminal row is not reported.
