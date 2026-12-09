---
title: Objects with typed attributes; the model is the source
status: accepted
---

## Context

The typed model (`kxmodel`) is derived from EWF, and every change writes EWF objects. It can therefore hold only what
EWF stores: a wire is a line of at least 1 pt that is not dashed, a principle sheet is one whose title says so, the
terminal line is the most frequent height. Potential (L1, N, PE, 24 V DC), cross-section, colour, shield and signal
kind (0–10 V, 4–20 mA) exist nowhere. Checks are deterministic but test what is drawn, not what is meant.

## Decision

- Every object has a type, a persistent id stored in the file, and typed attributes. "Wire" is a type, not a line
  width. Potential, cable core, signal and terminal strip are objects; cross-section, colour and shield are fields.
- Connections may still follow from geometry (as in EPLAN), but their properties are explicit objects: a potential is
  set once at its source and carried through the net; conductor properties are set on the conductor.
- The model becomes the source: operations change model objects, stores write them. EWF is an adapter that reads and
  writes what EWF can express.
- Facts read from EWF carry their origin: stored in EWF, derived by an EWF rule (geometry), or estimated. Estimates
  happen in one place, in the EWF import.

## Consequences

- Checks that need attributes (PE on N, 24 V on 230 V, a signal on the wrong input) become possible and exact.
- Everything that draws today writes EWF objects and has to move to model operations; this is the largest step.
