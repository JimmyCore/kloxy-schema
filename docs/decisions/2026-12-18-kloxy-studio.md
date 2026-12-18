---
title: Kloxy Studio brings building automation engineering into one project
status: accepted
---

## Context

An engineer changes a pump once and then has to reconcile drawings, I/O, control logic, operator screens and
tests by hand. As agents shorten individual tasks, the handoffs and the cost of verifying changes matter more.

## Decision

Build one engineering environment around the plant. A project explorer opens the same equipment in principle
and electrical schematics, hardware, function descriptions, PLC logic, web HMI, simulation and commissioning.
Specialists can also work across the project by discipline. Each fact has one owner and every view can trace it.

Treat the built-in agent as a primary user of the engineering operations from the start. An engineer can ask for
a complete change, inspect its effects across disciplines, resolve missing information and accept or discard
the proposal. The same work remains possible through focused editors. Plant operation is independent of Studio,
the agent and cloud availability.

## Consequences

Use a [heating group](../reference/studio.md) to measure the whole workflow including review and rework.
Schematics are the first product capability. This direction preserves the [current GA scope](2026-11-19-ga-engineering-scope.md)
and leaves controller targets and runtime products undecided. Build capabilities as
[independent modules](2026-12-18-studio-module-boundaries.md).
