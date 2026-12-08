---
id: TEST
title: Fast, reliable, findable tests
status: active
branch: t4-schwer
---

## Goal

Agents check their work in seconds to a few minutes, no test passes silently on missing data, and every function's
test is easy to find. How to test is in [guides/testing.md](../guides/testing.md).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| TEST-T1 | Check levels (`-Crate`, full, `-Tief`) and parallel runner with a separate profile per test binary | full check under 4 min | done |
| TEST-T2 | Shared helper `kxtest`, loud failure on missing data, ratchet for silent skips and own `copy_dir`, company folder per thread | no new silent skip possible | done |
| TEST-T3 | One test binary per crate, files named and merged by function | duplicates removed | done (96 test binaries → 14, `tests/it/<area>/<topic>.rs`; round files split, left `zeichnen/workspace.rs`) |
| TEST-T4 | Own data: domain tests on Mehrzweckhalle Nord or sheets in memory; `Schema_A3` only in the `msformat` corpus | ratchet for foreign data at 0 outside `msformat` | active (mscore domain tests moved, 456 → 296 calls; next `sps/station.rs` (30), `msproject` `agent_tools_tests.rs` (29, also needs the `vendor/` library), `mscore` src test modules) |
| TEST-T5 | Rules in `CLAUDE.md`: where a test goes, no silent skips, no `sleep`, a test over 5 s is a deep probe | rules written and checked | active |
