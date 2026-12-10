---
title: Undo and the AI proposal are id deltas that every store provides
status: accepted
---

## Context

Undo steps and the AI proposal hold a `kxewf::session::Delta`: per sheet the elements that are new, gone or changed,
by id, plus the drawing order. `revert` and `apply` merge with what someone else did since (only the own change goes
back; what both changed stays and is counted). A `.kxp` project needs the same: the app must undo there too, and the
AI proposal must sit next to the user's work there as well.

The alternative is to keep the list of operations and undo by their inverse operations. That needs an inverse for
every operation (a delete must remember everything to bring it back, a move with following wires its rerouting),
and merging two operation lists is harder than merging two states by id. The id delta already gives the operations
for display (`kxmodel::op::diff` of the models before and after).

## Decision

- Undo and the proposal stay id deltas. They are a capability of the store, not of EWF: `kxmodel::edit::History`
  (a mark of the state, the change since a mark) and `kxmodel::edit::Undo` (revert, apply, the operations it did, is
  it empty).
- The EWF session implements it with its existing `Snapshot` and `Delta`. The kloxy project implements it on its sheet
  items and the device register, with the same merge rules.
- New code that undoes or keeps a proposal goes through these traits, so it runs on both stores.

## Consequences

- One parity test runs operations, undo, redo and a merge with someone else's work on an EWF and a kloxy project and
  compares the models.
- The history in the app still holds the EWF session until the app opens `.kxp` projects.
