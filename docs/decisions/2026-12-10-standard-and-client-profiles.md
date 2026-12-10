---
title: Where standard and client profiles sit among the setting scopes
status: open
---

## Context

Settings resolve default → company → project ([everything configurable](2026-12-09-everything-configurable.md)).
Two kinds of rule sets do not fit there. Standards (IEC 81346-2:2009 or :2020, IEC 81346-12, IEC 60445) are chosen by
the company. Client specifications (AKS Kanton Bern, UZH, ETH, large owners) are part of the contract of one project
and may contradict the company standard: sheet order, tag system, title block, list columns.

## Options

- **Profiles as layers:** default → standard profile → company → client profile → project. The client wins over the
  company, because the contract does. A company lock that a client profile breaks is shown as a conflict when the
  profile is chosen, and the planner confirms it once per project.
- **Profiles as presets only:** choosing a profile copies its values into the company or project scope. Simpler
  resolver, but the origin is lost and a new profile version cannot be offered as an update.
- **Client profile = project scope:** no own layer; client rules are typed into the project. Repeated for every
  project of the same client.

## Recommendation

Profiles as layers. The origin of each value stays visible ("AKS Bern"), a new version of a profile can be offered
with its differences, and the same client profile serves every project of that client.
