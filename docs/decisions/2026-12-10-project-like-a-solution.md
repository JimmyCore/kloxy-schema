---
title: A project is like a solution, a schematic opens on its own
status: accepted
---

## Context

A project holds several schematics ([place of the project model](2026-12-10-place-of-the-project-model.md)), but a
schematic is also opened, sent and edited on its own. Project data (client, project number, plant names) shows in the
title blocks of every schematic, and changing it there must not break [one source per fact](2026-12-10-one-source-per-fact.md).

## Decision

- **Like a solution and its projects in .NET.** The project is one file `<Name>.kloxy`: it lists its schematics by
  relative path and holds the project model (`kxproject`). A schematic (EWF with `<Name>.kx.json`, or `.kxp`) is
  complete on its own and does not name its project; membership is kept only in the project file. A schematic belongs
  to at most one project; the check reports one listed twice.
- **Finding the project.** Opening a schematic searches upward from its folder for a project that lists it. Found: the
  schematic opens in the project, the other schematics load when needed. Not found: it opens alone, the status bar
  says "ohne Projekt" and offers to add it to a project or make one. A listed schematic that is missing shows as
  "nicht gefunden" and can be searched for.
- **References by code.** A schematic refers to project objects by their codes (`=H12`, `+SGK01`), which work
  without the project.
- **Project fields stay editable.** A project field shown in a schematic is marked as one, and it can be edited
  whether the project is open or not. The drafter is told what the edit does: with the project open it changes the
  project and says where it applies ("ändert das Projekt, betrifft 3 Schemas"); with the schematic alone it says the
  value differs from the project until the two are reconciled.
- **The schematic remembers what it received.** `<Name>.kx.json` keeps the project values last written into the
  schematic and the project's state they came from. A field whose value differs from what it received is a deviation;
  this also catches edits made by another program.
- **Reconciling asks.** When a schematic with deviations is opened in its project again, kloxy lists each one with
  the project value and the schematic value (and the received one, if the project changed too): take it into the
  project (applies everywhere), use the project value, or later (stays marked, the check reports it). New codes drawn
  without the project (`=H13`) are asked the same way. Nothing is applied silently.
- **Project changes reach the schematic** when it is opened in the project and has no deviation on that field, as
  one step in its history.
- **Delete stays safe.** The project keeps a derived index of the codes each schematic uses (rebuildable, never the
  source), so a plant still drawn in a closed schematic cannot be deleted.
- **Taking over.** Project data in today's `<Name>.kx.json` (header texts, attributes, plant names) is offered once
  to move into a new project; after the move it lives only in the project.

## Consequences

- The UI names `.kxp` "kloxy-Schema (.kxp)"; the format itself stays as decided in
  [kxp format](2026-12-09-kxp-project-format.md). "Projekt" in the UI means the `.kloxy` file.
- The project store, the upward search, the takeover from the sidecar and the reconciliation are built in PRJ-2.
