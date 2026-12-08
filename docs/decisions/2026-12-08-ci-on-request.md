---
title: One task runner, a merge gate, CI on request and automatic cleanup
status: accepted
supersedes: 2026-12-08-xtask-gate-and-ci.md
---

## Context

The first version ran CI on every push to main. With several sessions merging a day, that spends GitHub minutes on
runs nobody looks at; the merge gate already guarantees a passed deep check locally before main moves.

## Decision

- All project tasks are `cargo xtask <task>` (Rust, `kloxy/xtask/`, own workspace): `check`, `worktree`, `clean`,
  `testdata`, `gate`, `benchmark`. The same check runs locally and in CI. No other scripts.
- A git `reference-transaction` hook guards `refs/heads/main`: it moves only to a commit whose tree passed
  `cargo xtask check --deep` on a clean worktree, or that differs only in Markdown from the old main or from a passed
  parent. After main moved, the hook pushes it to `origin` (private GitHub repository).
- GitHub Actions runs `cargo xtask check` on Windows **only when the user starts it** (`workflow_dispatch`), never on
  push; test data comes from the public download (`cargo xtask testdata`), never from the repository.
- `rust-toolchain.toml` pins the Rust version.
- A Claude Code `SessionStart` hook runs `cargo xtask clean --auto` (at most every 6 hours): idle build folders go,
  worktrees whose branch is merged and untouched for a day are removed safely.

## Consequences

- Committing directly on main is blocked unless it is Markdown only; work goes through a worktree branch.
- Agents never start a CI run themselves; the user decides when it runs.
