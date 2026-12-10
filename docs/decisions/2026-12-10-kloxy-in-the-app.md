---
title: kloxy in the app: placing rules on the model, symbols read by the format layer
status: accepted
---

## Context

The kloxy store does most operations with the same result as the EWF store, but it cannot place a symbol, and the
app works only on the EWF session. Placing in EWF carries domain rules inside the format: the tag a new device gets,
the number of a new terminal, the main symbol of a part symbol, contacts to their coil. A stored symbol definition is
an EWF symbol file, which the kloxy store must not read (it depends only on the model).

## Decision

- **Placing rules are domain rules on the model.** They work on the sheet model and the device register in
  `kxmodel`; every store calls the same functions and keeps what follows from them. The EWF bytes stay as they are.
- **A symbol definition is read by the layer that knows its format.** The domain layer turns a definition into the
  device it makes at the origin, with the mapping the converter already uses, and hands that reader to the kloxy store
  as it hands the router. No neutral symbol format of its own until kloxy draws symbols EWF cannot.
- **The app reaches a kloxy project through the store interfaces** (model, operations, history, saving). How the
  workspace holds either store is decided when that stage starts.

## Consequences

- Placing works the same on both stores and the rules are tested once, without a format.
- The kloxy store needs a symbol reader to place; without one it refuses as today.
- Features of the app that read the EWF session directly stay EWF-only until they read the model.
