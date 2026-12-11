---
title: An EWF project and its kloxy twin are kept in step by the difference of their models
status: accepted
---

## Context

With EWF as an adapter ([EWF is an adapter](2026-12-11-ewf-is-an-adapter.md)) the app edits the kloxy twin of an
EWF project and writes the `.ewf` back; a sheet nothing changed must keep its bytes, and edits made in MacSchema must
come back. The converter `to_ewf` builds a whole new EWF project, so it cannot keep bytes. Logging every operation and
replaying it on EWF would miss changes that are not operations (rules, settings, project records) and drift when the
two stores differ in a detail.

## Decision

- **Sync by difference:** for every sheet whose model differs between the two stores, the difference of the models
  (`kxmodel::op::diff`, the register and the book) becomes operations applied to the other store. The same function
  writes kloxy into EWF on saving and EWF into kloxy after MacSchema.
- **The link is kept with the twin:** `<Name>.kxs` beside the `.ewf` holds which EWF project it belongs to, the hash
  of every EWF file at the last sync and the map of element and placement ids per sheet (new elements get their own
  id in each store).
- **EWF saves as EWF saves:** the EWF session of the adapter applies the operations and writes only the sheets it
  changed, plus what EWF derives itself (cross references, contact mirrors, lists).
- **Both sides changed since the last sync:** the user is asked which side wins, sheet by sheet; nothing is merged
  silently.
- **Behind a switch until nothing needs the EWF session:** EWF projects open on kloxy by default only once every
  command works on kloxy.

## Consequences

The sync must cover every kind of element and record EWF keeps; what it cannot express is a finding in the loss list.
The tests take the edits of the parity tests, sync them across and compare with editing the other store directly.
