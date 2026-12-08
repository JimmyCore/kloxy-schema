---
title: Should the performance budget fail check.ps1?
status: open
---

## Options
- The budget test only reports.
- The budget test fails the check, so a slower commit cannot reach `main`.

## Recommendation
Fail the check once the budget test exists (stage TEMPO-P0).
