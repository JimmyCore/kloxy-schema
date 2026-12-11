---
title: The workspace holds an EWF session or a kloxy project, and moves to the store interfaces step by step
status: superseded
superseded-by: 2026-12-11-ewf-is-an-adapter.md
---

## Context

The app's core (`kxcore`) works on the EWF session directly: about 600 uses in some 110 files, and nearly every mouse
tool changes a sheet through session methods instead of the shared operations (`kxmodel::edit::Edit`). The kloxy
store does only those operations, its book (`Book`) and its history (`History`). The workspace must open a `.kxs`
project.

Two other ways were weighed. An EWF working copy (convert the `.kxs` to EWF in memory, convert back on saving) would
work at once, but kloxy would stay a file format and lose what EWF does not know (origins, attributes) on every save.
Both at once (working copy first, store later) would keep two ways for a long time.

## Decision

- **The document holds either store.** `kxcore` keeps the open project as an EWF session or a kloxy project. Code that
  still needs the EWF session asks for it and gets none on a kloxy project; it then says that this works only on EWF
  projects.
- **Core paths move to the store interfaces, in stages:** first opening, the book, draw lists, model, selection and
  hover; then editing (move, delete, turn, texts, placing) through `Store::apply` on both stores; then undo, redo and
  saving through `History` and the store's own saving. EWF results stay byte for byte.
- **What moves is decided by use**, not by file: a path the user needs on a kloxy project moves when it is needed,
  with a test on both stores.

## Consequences

- A `.kxs` project opens early with a growing set of working features; the rest is refused with a clear message.
- Tools that move to operations run the same logic on both stores ("one logic per function").
- The count of direct session uses in `kxcore` only falls; a ratchet test may hold it once the first stage is done.
