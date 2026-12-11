---
title: One merge queue for all sessions, checks only where something changed
status: superseded
superseded-by: 2026-12-11-test-what-changed-verify-the-rest.md
---

## Context

Several sessions work in parallel and each ran its own full check before a commit and a deep check before merging,
often three heavy checks at the same time. Each then took as long as all of them in a row, every session waited for
all of them, and main moved under a passed branch so the next one checked again. TypeScript, UI tests and xtask ran
on every check, even when a branch changed only Rust crates.

## Decision

- `cargo xtask merge <branch>` is the one way into main: a ticket in a machine-wide queue (`.git/kloxy/queue/`, the
  oldest ticket of a live process runs), main merged into the branch, `check --deep` only when the gate does not
  already let the commit pass, fast-forward of main. The gate hook stays the judge.
- Full and deep checks queue too; `--crate` and `--fast` never queue.
- On a branch the full and deep levels skip TypeScript and UI tests when nothing in `kloxy/desktop/` outside
  `src-tauri/` changed since main, and the xtask step when nothing in `kloxy/xtask/` did. main only holds code that
  passed them. `--all` runs everything; on main and in CI everything runs.
- Sessions check with `--crate` and `--fast` before a commit and leave the full and deep levels to the merge, once
  per finished stage.

## Consequences

- One heavy job at a time: the first in the queue finishes earliest, and a deep check that passed is never repeated
  because main moved in Markdown only.
- A commit on a branch may break a crate its author did not name; the deep check in the merge finds it, at the cost of
  one queue slot.
- Skipping the crates a branch did not touch is not part of this; tests of all crates still run in the merge.
