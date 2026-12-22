---
title: Keep the work order, status and checks together
status: accepted
supersedes: 2026-12-08-docs-structure.md
---

## Context

Separate entry pages, counts and test instructions made it hard to see which task to take.

## Decision

[The Schema work plan](../README.md) owns the order, tasks, acceptance and implementation checks.
Generate the summary from its tables in place. Keep technical references, measurements and
individual decisions as supporting material. Git retains previous editions.

## Consequences

The release test reads the same tables. Old plan links point to this page. Resolve task conflicts
before refreshing the summary. A new assignment goes into the shared plan.
