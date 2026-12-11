---
id: TEST
title: Fast, reliable, findable tests
status: active
branch: test-tiers
---

## Goal

Agents check their work in seconds to a few minutes, a merge tests only what it can affect, main is verified
completely by the verification, no test passes silently on missing data, and every function's test is easy to find and exists
once. How to test is in [guides/testing.md](../guides/testing.md).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| TEST-T1 | Check levels (`-Crate`, full, `-Tief`) and parallel runner with a separate profile per test binary | full check under 4 min | done |
| TEST-T2 | Shared helper `kxtest`, loud failure on missing data, ratchet for silent skips and own `copy_dir`, company folder per thread | no new silent skip possible | done |
| TEST-T3 | One test binary per crate, files named and merged by function | duplicates removed | done (96 test binaries → 14, `tests/it/<area>/<topic>.rs`; round files split, left `zeichnen/workspace.rs`) |
| TEST-T4 | Own data: domain tests on Mehrzweckhalle Nord or sheets in memory; `Schema_A3` only in the `kxewf` corpus | ratchet for foreign data at 0 outside `kxewf` | active (456 → 163 calls; left: `sps/station.rs`, `kxsdk` `agent_tools_tests.rs` (also needs the `vendor/` library), the rest of the `kxcore` src test modules; tests marked `// fremd:` need a product change first) |
| TEST-T5 | Rules in `CLAUDE.md`: where a test goes, no silent skips, no `sleep`, a test over 5 s is a deep probe | rules written and checked | active |
| TEST-T6 | Levels by change: `--filter` while working, merge checks the changed crates and their users, the verification (GitHub workflow `check` deep, or `cargo xtask verify`) runs everything on main | a merge of an upper crate no longer runs all tests; verification logged | done |
| TEST-T7 | Smaller suite: tests without a check removed, the same scenario tested once at the lowest layer, no slow outliers | no test without an assertion; no test over 5 s alone; `kxcore/it` under 2 min on a quiet machine | done (106 s for 608 tests; slowest alone 2.4 s; the parity tests `projekt::kloxy`, 23 % of the time, stay with the kloxy store work) |
