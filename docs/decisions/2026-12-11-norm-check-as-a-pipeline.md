---
title: The norm check is a pipeline in the app, put together from blocks without code
status: accepted
---

## Context

Planners must be able to show that a schematic follows the norms (IEC 81346, IEC 61082, IEC 61355, IEC 60617,
EN 60204-1, IEC 60445, NIV/SN 411000, VDI 3814) and the rules of their company and client. Today there are single
check commands (connections, designations, standard, channel texts, pipes, attributes, devices) that a planner runs by
hand, and some rules of the norms are not checked at all.

## Decision

- **A check pipeline runs in the app, like CI for a schematic.** A pipeline is an ordered list of steps with triggers
  (by hand, on saving, before PDF or print, before a release, before writing back to EWF) and a gate: a step that
  finds errors stops what triggered it.
- **Steps are blocks, not code.** Each block is a rule set, a fix, a list or an export with parameters shown as a form
  (sheets, plants, severity). Companies and clients put pipelines together in the app; a script block comes once
  the public SDK has automations.
- **Every rule is in one catalogue** with its id, the clause of the norm or the company rule it comes from, a default
  severity and, where possible, a fix. Findings name the elements by id and come in a fixed order.
- **Pipelines are files** in the company folder and layer like the settings (standard and client profiles, company,
  project). A run keeps its report with the project; a release carries the report of its last run.
- **Fixes are proposals:** a fix block changes nothing before the planner accepts it, and it is one undo step.

## Consequences

- "Normkonform" becomes measurable: the release pipeline is green, or the planner overrode a gate with a reason that
  the revision keeps.
- The check commands become blocks of the catalogue; there is one way to check.
- The pipeline runs on the kloxy model ([EWF is an adapter](2026-12-11-ewf-is-an-adapter.md)), so an EWF project is
  checked the same way.
