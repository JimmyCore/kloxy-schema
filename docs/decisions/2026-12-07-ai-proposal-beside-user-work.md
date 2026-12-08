---
title: AI proposal next to the user's work
status: accepted
---

## Decision
The AI proposal records one delta per AI tool, and the user keeps drawing while it is open. Discard reverts only the
AI's changes, undo only the user's; edits both made keep the current state and are counted. Only saving and
project-wide commands wait while a proposal is open.
