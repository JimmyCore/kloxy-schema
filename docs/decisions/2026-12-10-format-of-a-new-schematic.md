---
title: Format of a new schematic
status: accepted
supersedes: 2026-12-10-format-of-a-new-project.md
---

## Context

A project (`.kxp`) holds several schematics, each EWF or kloxy (`.kxs`), and records the format of each
([project like a solution](2026-12-10-project-like-a-solution.md)). The question left open is which format a new
schematic gets. Builders write through the model's operations ([builders in either format](../archive/builders.md)),
so either store can be filled. A kloxy schematic opens in the app, but cannot yet be edited, undone and saved there
([KXA](../archive/kloxy-app.md)).

## Decision

- The company standard has a setting for the format of new schematics ([SET](../archive/settings.md)). The project
  only records which format each schematic has.
- "Neues Projekt" creates the project and a first schematic in the format of the setting. "Neues Schema" in an
  existing project asks for the format and preselects the setting.
- The setting defaults to EWF until a kloxy schematic can be opened, edited, undone and saved completely in the app
  (KXA-5 passed live). From then on it defaults to kloxy. A company that delivers EWF to its customers keeps EWF.
  Switching the setting is one click.
- The company template (forms, first sheets) is kept as model objects and written into either store through `Book`
  and `Store` ([BLD-7](../archive/builders.md)). A template form arrives in a kloxy schematic as a kept form, the way
  forms are kept today.

Agreed with the owners of the project model (PRJ) and of the kloxy schematic in the app (KXA).

## Consequences

- No new project starts as kloxy before the app handles kloxy schematics completely.
- When KXA-5 is done, the default of the setting changes in one place, and existing company settings stay as they
  are.
- Features EWF cannot keep are shown disabled in EWF schematics ([BLD-8](../archive/builders.md)).
