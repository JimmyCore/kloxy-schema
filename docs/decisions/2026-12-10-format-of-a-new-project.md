---
title: Format of a new project
status: superseded
superseded-by: 2026-12-10-format-of-a-new-schematic.md
---

## Context

The format is chosen when a project is created ([one engine, two formats](2026-12-04-one-engine-two-formats.md)).
Today a new project can only be EWF: it is copied from a company template `.ewf` with its form. Once the builders
write through the model's operations, a new project can be made in either store. The question is what "Neues
Projekt" offers and what it proposes.

## Options

- **kloxy by default, EWF on request:** new projects get potentials, cross-sections, signal kinds and their checks;
  EWF stays for customers who ask for it. The company template must exist as model objects.
- **EWF by default:** no change for today's users, but every new project starts without the attributes kloxy adds,
  and converting later reports estimates.
- **The company decides:** a company setting gives the default, the dialog lets the planner change it per project.

## Recommendation

The company decides, with kloxy as the default of the setting. Every company rule is a setting; a company that
delivers EWF to its customers sets EWF once.

## Consequences

- "Neues Projekt" shows the format with the company default preselected.
- The company template is kept as model objects, written to either store when a project is created.
