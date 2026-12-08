---
title: Keep place_symbol, draw_wire and place_field_feeder
status: accepted
---

## Context
The domain tools (`connect`, `build_typicals`) were meant to replace the single tools.

## Decision
Keep the three single tools for special cases (replacement symbols, symbols without pins, shortening rails). The
instructions name `connect` and `build_typicals` first.
