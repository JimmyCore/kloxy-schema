---
title: A setting that touches existing sheets shows its effect by running the change and taking it back
status: accepted
---

## Context

A change of the tag pattern, the tag rule or the letter profile renames tags on sheets that exist. The settings window
wrote such a value at once, so the person saw the effect only afterwards. The window has to say what a value touches
before it is kept, apply it as one undo step, or leave the sheets alone.

## Options

1. A count function per setting that predicts what the change would do.
2. Run the change the setting makes anyway, read what differs, and take it back without a trace.

## Decision

Option 2. A setting names what it touches in the registry (`Meta::touches`, one typed kind: tags, letters). The core
runs the real change in a trial (`Workspace::trial`: own undo list, the step reverted, undo and redo lists of the person
untouched) and reports the things whose tag differs, with sheet and elements. So the count can never differ from what
the change does, and no rule is written twice.

- "Übernehmen und anwenden" is the setting's own command: one undo step.
- "Nur für Neues" sets the value and marks the tags the change would rename as fixed in the same step (tags set by
  hand stay against the path rule); for the letter profile it stores the profile without switching the letters.
- A setting that touches nothing, or a count of zero, is written at once as before.

## Consequences

A new kind needs a branch in the look and in "only for new". The tags marked by "only for new" are given back to the rule
one by one (`dev.tag auto`).
