---
title: Tags stay read-only in the list grid
status: accepted
---

## Context

Lists become tables edited like a spreadsheet. Planners may want to fix tags in a column. The earlier rule
[tags are not edited in list tables](2026-12-08-edit-sheet-values-in-lists.md) keeps the sheet the only source for
tags. Options were: keep read-only, edit through the rename command, or free edit.

## Decision

Tags are not editable in the grid, also not through rename. The tag cell is derived and read-only like every derived
cell; it leads to the device on the sheet.

## Consequences

- Paste, fill and find and replace skip tag columns and say so.
- Renaming stays a sheet action (rename dialog, one undo step).
