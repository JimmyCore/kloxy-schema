---
title: Who draws tables and list sheets on a kloxy schematic
status: accepted
---

## Context

KXA-3e (lists and work fields drawn from the project data) overlaps with LIST-7 in [lists](../archive/lists.md) and
FORM-1 in [forms](../archive/forms.md). On kloxy, `eval.list` with a table sheet, the terminal plan (`term.plan`) and
`sheet.refresh` of list sheets wait for it; `sheet.refresh` on kloxy reports 0 lists.

## Options

1. The lists plan builds the table model and its drawing; KXA-3e is dropped.
2. KXA-3e draws, the lists plan only defines what a list holds.

## Recommendation

Option 1: one owner for lists, from definition to drawing.

## Consequences

KXA-3e is set to dropped and `term.plan` moves to the lists plan.
