---
title: Everything a company or project does differently is a setting, from one registry
status: accepted
---

## Context

kloxy becomes an engineering tool: it generates schematics, lists and exports from an engineering model by the
company standard. Companies differ in nearly every rule (tags, numbering, sheet order, cable colours, bus addressing,
channel texts, list columns, checks). Today settings live in several places with their own dialogs (program settings,
company profile, project settings, revisions, tag rule in the sidecar, PLC), and many company rules are constants in
the code.

## Decision

- Every rule in which companies or projects may differ is a setting, never a constant. A generator or check reads
  its rules only from settings and master data.
- One settings registry, like the command registry: each setting is typed (key, type, default, range, unit, short
  label, help, synonyms) and says in which scopes it may be set, whether the company may lock it and what a change
  affects (only the view, new work, or existing sheets).
- Three scopes, resolved in this order: program default → company → project, plus user preferences that never change
  a drawing. A resolved value always carries its origin. Values of a single object (an aggregate's power, a cable's
  length) are model data, not settings.
- Settings window, search, AI tools, SDK, validation and the settings reference are generated from the registry.
  Special editors (forms, path grid, colours) plug into it.
- Settings hold values and rules; master data (catalog, typicals, plant types, bus kinds, symbols) have their own
  editors; the engineering model holds the project. The settings window links to the master data editors and does
  not contain them.

## Consequences

- Every setting read outside the registry, and every company rule left in code, is counted by a ratchet that may only
  fall.
- A change that affects existing sheets is shown with what it touches and applied as a proposal, never silently.
- Company settings are versioned text, like the catalog; projects record the version they follow.
