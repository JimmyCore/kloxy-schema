---
title: One task runner, a merge gate, CI on GitHub and automatic cleanup
status: superseded
superseded-by: 2026-12-08-ci-on-request.md
---

## Context

Checks, worktrees, cleanup and the AI benchmark were PowerShell scripts next to two dead ones. "main is always green"
relied on every session remembering to run the deep check. There was no CI, the toolchain was not pinned, and disk
space from build folders and finished worktrees piled up until the user asked for a cleanup.

## Decision

- All project tasks are `cargo xtask <task>` (Rust, `macschema-rs/xtask/`, own workspace): `check`, `worktree`,
  `clean`, `testdata`, `gate`, `benchmark`. The same check runs locally and in CI. No other scripts.
- A git `reference-transaction` hook guards `refs/heads/main`: it moves only to a commit whose tree passed
  `cargo xtask check --deep` on a clean worktree, or that changes only Markdown. After main moved, the hook pushes
  it to `origin` (private GitHub repository).
- GitHub Actions runs `cargo xtask check` on Windows for every push to main; test data comes from the public
  download (`cargo xtask testdata`), never from the repository.
- `rust-toolchain.toml` pins the Rust version.
- A Claude Code `SessionStart` hook runs `cargo xtask clean --auto` (at most every 6 hours): idle build folders go,
  worktrees whose branch is merged and untouched for a day are removed safely.

## Consequences

- Committing directly on main is blocked unless it is Markdown only; work goes through a worktree branch.
- CI on Windows runners uses GitHub minutes; runs on the same ref cancel each other.
