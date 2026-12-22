---
title: Docs as decisions, plans, guides and reference
status: superseded
superseded-by: 2026-12-23-one-schema-work-plan.md
---

## Context
Plans had grown into contradictory logbooks, several sessions appended to the same files, and stage ids collided
(three different "T1"; "E1" both a decision and a stage).

## Decision
The structure in [docs/README.md](../README.md): git is the log, one file per decision, one file per plan with a
stage table, a generated `STATUS.md`, a check in `check.ps1`, finished plans in the archive.
