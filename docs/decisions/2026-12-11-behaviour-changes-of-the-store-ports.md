---
title: Behaviour changes that came with moving the commands to the model, to keep or to undo
status: open
---

## Context

Moving the commands to the shared operations changed what the user sees on EWF projects too:

- `mod.copy` renumbers the copied devices following the tag setting.
- The kind of a search hit is a German word ("Kennzeichen" instead of "sKen").
- The connection check reports its findings in a fixed order (sorted junctions).
- Repairing a PLC channel text also writes the text of the project record (`tx{n}`), not only the sheet object.
- Terminals redrawn with the company standard (`term.standard`) get new ids, as EWF did; a selection on them is lost.
- On kloxy `check.texts` leaves out the cross reference findings; `proj.data` sets only the three project texts; a
  release draws no change sheet, revision clouds or title block change rows.

## Options

Keep each change, or restore the old behaviour where it matters to the user.

## Recommendation

Keep all; close the kloxy gaps of the last point in the stages of [EWF as an adapter](../plans/ewf-adapter.md).

## Consequences

None if kept; a test per restored behaviour otherwise.
