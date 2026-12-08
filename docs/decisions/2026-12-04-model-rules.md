---
title: Rules for the model
status: accepted
---

## Decision
- Stable ids (`ElementId`, `PlacementId`, `DeviceId`) in all public types, never list positions.
- No EWF terms in `kxmodel`; they live in the EWF adapter (`msformat::model`).
- Device and placement are separate: one device, several placements (coil, contacts, principle box).
- A conductor is an element with two ends (pin, junction, pass-through, free); nets follow from the ends.
- Format only at the edge: capabilities are asked by UI and saving only.
- Symbols are a model type; library files are an import and storage format.

## Consequences
Ratchet tests in `msformat/tests/raw_access.rs` count raw access and EWF terms outside `msformat`.
