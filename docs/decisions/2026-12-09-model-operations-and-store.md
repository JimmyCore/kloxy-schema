---
title: Model operations are the only write interface; stores implement them
status: accepted
---

## Context

Domain code writes through about 125 methods of the EWF session. About 30 of them have more than two callers outside
`kxewf`. Several mix EWF bookkeeping into domain work:
- `add_line` makes a wire or a graphic line depending on the style, and callers add junctions by hand.
- `set_object_text` sets a tag, an article or a pin name depending on the EWF object kind.
- After `paste`, callers must renumber tags and terminals.
- Callers refresh lists and cross references themselves.

A second store (`.kxp`) cannot implement that surface.

## Decision

- One typed operation set in `kxmodel` (`Edit`), addressed by sheet id and element id, never by position:
  - add a device, a wire with its junctions, a junction, a text or a shape
  - move, with or without following wires
  - turn and mirror
  - delete
  - set a tag, an article, a pin name, a device text, a free text or a style
  - link devices
  - page operations
- A store interface in `kxmodel`: apply an operation (gives the ids of what is new, or a refusal) and read the model. The
  EWF session implements it in `kxewf`; Sym and Ken records, Ext symbols, TYPES counts and page records stay inside.
- What follows from the model (lists, cross references, contact mirrors, form fields, terminal plan) the store keeps up
  after each operation; callers no longer refresh it.
- Callers move over step by step. A ratchet counts direct session writes outside `kxewf` and may only fall.
- Undo and the AI proposal keep sheet deltas until they move to operations as well.

## Consequences

- The `.kxp` store implements the same operations, and parity tests can run the same operation sequence on both.
- Composite steps (`paste`, `place_symbol`) become one operation each; their EWF follow-up work moves into the store.
