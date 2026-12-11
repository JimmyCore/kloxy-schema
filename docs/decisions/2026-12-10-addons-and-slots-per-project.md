---
title: Add-ons and slots are project data, add-on contacts count as connections of the carrier
status: accepted
---

## Context

A device type now says where add-ons mount (places and how many), what it mounts on, its plugs, its slots and what
its buses supply or draw. Which add-on sits on which device and which card is in which slot belongs to the project,
not to the drawing: the same switch carries one auxiliary block in one plant and two in another. Saia stations already
keep their modules in slots in the PLC data of the project.

## Options

- **Add-on as a device of its own:** an own tag (`-Q1.1`), own views. Contacts would no longer be named after the
  switch they belong to, unlike the drawings drawers make.
- **Add-on as project data at the carrier:** the project lists, per device, the add-on types mounted on it; the
  add-on's connections count as connections of the carrier, like a chosen option. Cards in slots likewise: card,
  carrier, slot.

## Recommendation

Project data at the carrier. The add-on contacts appear under the carrier's tag and are placed like any other
connection of it; a full place refuses at once. A card in a slot that does not take it, a slot used twice or a bus
carrying more than its carrier supplies are findings of the device check: drawers plug cards before the carrier
type is chosen.

## Consequences

- The project file (`.kxp` sidecar) holds `addons` (carrier, type id) and `seats` (card, carrier, slot); both are
  part of an undo step.
- Saia modules map onto the same type data (slots, `+5V`/`V+` budget and load, card kind); the station check of the
  PLC data stays as it is until stations are devices with seats.
- Plugs are type data with a check whether two plugs mate; which plug meets which in the project is not stored yet.
