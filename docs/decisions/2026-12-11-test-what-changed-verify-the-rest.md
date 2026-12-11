---
title: Merges test what changed, a separate verification tests everything
status: accepted
supersedes: 2026-12-10-merge-queue.md
---

## Context

Every merge ran `check --deep`: all ~1700 Rust tests of all crates, the deep probes, often TypeScript and UI tests,
about 20–30 minutes per merge plus the wait in the queue. Most of it re-tested crates the branch had not touched and
that were byte for byte the same as on main, which had passed. Agents also ran whole crates while working
(`--crate kxcore`, several minutes) for a change in one area. Development slowed down with every new test.

## Decision

- **While working:** `cargo xtask check --crate <crates>`, narrowed with `--filter <name part>` (`zeichnen::`,
  `paste`) to the tests of the area being changed. Never queued.
- **Before a commit:** the crates touched (`--crate`) plus `--fast`.
- **Merge** (`cargo xtask merge`, the only way into main) runs `cargo xtask check` without flags: the crates changed
  since main and every crate that depends on them (normal, dev and build edges, transitively), TypeScript and UI
  tests only when the frontend changed, xtask only when it changed. The ratchets that read every crate's sources
  always run. Changes to the workspace manifest, lock file, toolchain, xtask, shared test data or any file of unknown
  effect select everything; Markdown and `docs/` select nothing. The gate accepts a tree that passed this check.
- **Verification:** the GitHub workflow `check` with the deep probes (`check --deep`: all crates, `tief_…`, frontend,
  xtask) on main, started by the user by hand, regularly and before every release build; agents never start it.
  `cargo xtask verify` runs the same check locally in a worktree of its own and logs it in `.git/kloxy/verify.log`.
  After a merge `merge` reminds of the verification. A red verification is fixed first.
- `--all` runs everything without the deep probes; `--deep` is what `verify` runs and is not needed by hand.

## Consequences

- A crate not selected is identical to main and was tested there, so the gate stays sound under deterministic
  tests. What can still slip through to main: tests that flicker, tests whose input lies outside their crate and is
  not listed in `kloxy/xtask/src/affected.rs` (`READ_BY_TESTS`, `SHARED_DATA`), and the deep probes. The
  verification finds these; how soon depends on how often it is started. A test reading a new outside file adds it to
  that list.
- A change in a base crate (`kxmodel`, `kxewf`) still tests almost everything; the savings come from changes in the
  upper crates, the frontend and docs, and from leaving the deep probes to the verification.
- A release is built only from a commit whose verification passed.
