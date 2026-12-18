---
title: Measure performance in final verification after development
status: accepted
supersedes: 2026-12-15-performance-budget-runs-alone-after-the-tests.md
---

## Decision

Run timing checks as a separate final work package. Normal development checks and merges run
functional tests without executing the ignored performance workloads. The deep check runs the
small budget separately after the functional tests and retains the large reference workload
in the deep probes. A missed budget still fails final verification.

## Consequences

Use a single coordinated run on a quiet machine after development. Reuse its results across
sessions. Keep the budget table, thresholds and functional coverage unchanged.
