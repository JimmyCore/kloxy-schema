---
title: Finish the schematic editor first and preserve the current architecture
status: accepted
---

## Context

The [Studio vision](2026-12-18-kloxy-studio.md) spans several disciplines. The schematic editor is the first
product to finish. Its existing layers already support independent development and testing.

## Decision

Keep the current workspace and crate structure while completing the schematic editor. Apply the
[module boundaries](2026-12-18-studio-module-boundaries.md) to every change now. Defer a project-wide workspace
redesign, PLC code generation, web HMI and plant simulation until the editor is complete.

## Consequences

- Keep domain rules in the owning module and test them without the UI. Keep coordination in the core.
  Use traits where implementations vary in the current work.
- Route edits from the UI and agents through the same checked operations. Verify that rejected changes and
  undo preserve unrelated work. Enforce agent permissions in the host.
- Keep the layer checks and [schematic performance budgets](../archive/tempo.md) in force. Measure affected
  interactions when changing rendering, editing or background work.
- Fix concrete architectural problems as part of the affected schematic work. Introduce a new boundary when a
  current use case needs it and cover it with a focused test.
