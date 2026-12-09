---
title: The document part keeps its fields visible in the core
status: accepted
supersedes: 2026-12-09-workspace-parts.md
---

## Context
The workspace is split into document, view, tool and AI. View, tool and AI now hide their state behind methods. The
document's session, symbol book, plant data, path and change counter are used together at over 1500 places in 164
files, often at once (change the session while reading the plant data). Accessor methods would borrow the whole
document for each of them and force many of these places to be rebuilt.

## Decision
The workspace has four parts: **document** (session, path, plant data, symbol book, locks, change counters, undo
history, derived caches), **view** (selection, visible page, jumps, clipboard, message), **tool** (tool state and its
caches) and **AI** (agent runtime, AI command flag). View, tool and AI are used through their methods. The document
is a struct whose fields stay visible inside `kxcore` (`w.doc.session`), so disjoint fields can still be borrowed at
once. Then, area by area, the functions that need only the document move from `Workspace` to `Document`, so they can
be tested and used without view, tool or AI. Settings stay outside the workspace.

## Consequences
The first step is a mechanical move of the fields; the gain comes with the second step. A function on `Workspace`
that touches only the document is a candidate to move.
