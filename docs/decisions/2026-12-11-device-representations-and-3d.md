---
title: One device, many representations; 3D is one of them
status: open
---

## Context

A device already appears several times: its main symbol, part symbols (contacts), views on other sheets, the
principle symbol. A cabinet layout in 2D and 3D, wire lengths and later a 3D building view (IFC) would add more. If
3D became a model of its own, every rule, id and undo step would have to be kept in step twice.

## Options

1. **Representations of one device:** the device (register, article, tag, pins) is the one truth; each
   representation (schematic, principle, cabinet front 2D, 3D, routing) has its own geometry in its own space and the
   same device id; the operations, rules and history cover all of them. 3D lives in its own crate in the model layer
   (geometry, placement in a cabinet or a room), 3D shapes of articles come from manufacturer data (STEP) through an
   adapter; the UI draws 3D with the graphics card on its own thread.
2. A separate 3D tool that reads the schematic.

## Recommendation

Option 1: one device, one change, every view follows. Decide the representation in the model now; build 3D later.

## Consequences

`kxproject` cabinets and the building structure become the spaces of the cabinet and building representations; the
schematic model gains a representation kind next to its sheet placement.
