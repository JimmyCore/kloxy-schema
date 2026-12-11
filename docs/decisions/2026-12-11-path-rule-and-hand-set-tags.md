---
title: How the tag rule by path treats tags set by hand, its pattern and terminal strips
status: accepted
---

## Context

- In the sample project the rule by path resets a tag changed by hand through the inspector; only `dev.tag` marks the
  tag as fixed so the rule keeps it.
- On kloxy the pattern of the rule is kept only while the rule is on (EWF keeps it when off), and switching the rule
  off forgets the fixed tags.
- Splitting terminal strips by path (`proj.tagrule leisten=aufteilen`) exists only on EWF.

## Options

1. Every change of a tag by hand (inspector, text edit, AI) marks it fixed; the pattern and the fixed tags are kept
   when the rule is off; strips are split by path on the model.
2. Only `dev.tag` fixes a tag; the rest stays as today.

## Recommendation

Option 1: what the user typed stays, whichever way it was typed.

## Consequences

The project keeps the rule and the fixed tags independent of the switch; strip splitting moves to the model.
