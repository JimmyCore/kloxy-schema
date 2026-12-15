---
title: Should the performance budget fail check.ps1?
status: accepted
---

## Options
- The budget test only reports.
- The budget test fails the check, so a slower commit cannot reach `main`.

## Decision
Fail the check once the budget test exists (stage TEMPO-P0).
