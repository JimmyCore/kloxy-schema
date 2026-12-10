---
title: May tags be edited in the list grid?
status: open
---

## Context

[Tags are not edited in list tables](2026-12-08-edit-sheet-values-in-lists.md): the sheet is the only source for
tags. With lists edited like a spreadsheet, planners will want to fix tags in a column (rename `-K3` to `-KF3` in
twenty rows). Renaming already exists as one command that changes the coil, its contacts, the cross references and
the lists in one undo step.

## Options

- **Keep read-only:** the tag cell is derived; the grid offers "Umbenennen" which opens the rename dialog. Simple,
  but no paste or fill for tags.
- **Edit through rename:** typing or pasting a tag in the grid runs the rename command per device in one
  transaction. The sheet stays the source (the rename writes there), duplicates and tag rules are checked first.
  Tags made by the path rule (`120M1`) stay derived and read-only.
- **Free edit:** the cell writes the tag text. Breaks the single source; rejected in advance.

## Recommendation

Edit through rename. The rule "the sheet is the source" holds, because the grid writes nothing the rename command
would not write.
