---
id: DAY
title: Everyday use of the CAD
status: archived
summary: Seven everyday editing workflows verified through an isolated desktop replay and independent drawing tests.
---

## Goal

The app works in daily drawing: typical workflows run without friction, the libraries have what they need, and the
known rule gaps are closed. Priority: [everyday use first](../decisions/2026-12-08-everyday-use-first.md).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| DAY-1 | Play through typical workflows in a separate app instance and fix what sticks: sheet, typical, field feeder, connect, terminals, lists, AI task | each workflow runs without workaround | done |
| DAY-2 | Library gaps: emergency stop symbol, smoke detector with pins | both placeable and connectable | done |
| DAY-3 | Existing ETX terminals to the company standard | [redrawn in place](../decisions/2026-12-08-terminals-redrawn-in-place.md) by command, also for the AI | done |
| DAY-4 | Missing rules: field device above the terminal line, wire without end | both shown as [warnings](../decisions/2026-12-08-layout-rules-warn.md) in the findings | done |

## Verification

The [desktop replay](../guides/testing.md#everyday-desktop-replay) creates a private copy of the
sample project. The round trip retained 17 sheets, six devices on the new electrical sheet and
seven wire segments. Both coil pins reached the requested terminal numbers after reopening.
The agent actions use the offline tool path. The replay exercises desktop commands after the
canvas loads and does not assess ribbon discoverability or live model quality.
