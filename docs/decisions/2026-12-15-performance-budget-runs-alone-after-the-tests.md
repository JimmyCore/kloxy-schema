---
title: The performance budget runs alone after the test pool, on 50 sheets, and on 500 sheets in the deep run
status: superseded
superseded-by: 2026-12-18-performance-checks-at-final-verification.md
---

## Context

The decision [hard performance budget](2026-12-05-hard-performance-budget.md) makes a slower commit fail `cargo xtask
check`. Two things stand in the way. `check` runs its test binaries in parallel beside each other, so a timing taken
there measures the load of the machine. And a generated project of 500 sheets takes minutes to build and minutes to
measure, too much for every merge.

## Decision

- The budget tests are `#[ignore]`d tests named `budget_…` (`kxcore/tests/it/tempo/`). The test pool leaves them out;
  `cargo xtask check` runs them in a step of its own, "tempo budget", after the pool, one thread, whenever `kxcore` is
  selected. A command over its budget fails the check.
- The check measures a generated project of about 50 sheets with few repeats. The deep run (`verify`, `tief_…`) measures
  about 500 sheets with more repeats against the second column of the same table. Both columns are in one typed table
  (`BUDGETS` in `tempo/budget.rs`): one row per command, median and p95.
- The numbers are for the debug build, because that is what `check` builds (the program's own crates are not optimized
  there, a command runs several times slower than in the app). The targets of the plan (input block, release to picture,
  follow-up, pointer to answer) are for the release build; the benchmark file in `docs/benchmarks/` shows both builds
  side by side.
- The generated project is built once from the sample project with the app's own copy and list operations and kept in
  `kloxy/target/tempo/`, keyed by the version of the generator. Every measurement works on a copy.
- A run over budget is measured once more before it fails: a shared machine can slow one run by a factor of several, a
  real slowdown shows twice. The budgets are also scaled by how busy the machine is: a fixed piece of work is timed
  before and after the run and compared with its time on a quiet machine (never below 1). Without it a build running
  beside the check would fail it; with it the budgets are about six times the time of a quiet machine (the deep column
  about four times), which catches a command that gets several times slower, not a few percent. Under full load of the
  machine one command ran 25 times slower than quiet, so finer limits need a machine of its own.

## Consequences

A budget is raised only by editing the table, in a commit that says why. The first run after a clean build folder
builds the project (about a minute for 50 sheets). The terminal plan is not part of the generated project: on the form of
the company standard it holds a handful of rows per sheet and would be most of a large project.
