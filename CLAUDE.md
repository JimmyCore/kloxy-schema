# kloxy.ai: rules for every session

Start with the [schematic blueprint](docs/reference/architecture.md) and its
[work package map](docs/reference/architecture.md#work-packages). Check [current stages](docs/STATUS.md)
and [documentation rules](docs/README.md). The [shared scenario](docs/reference/schematic-integration.md)
covers integration across all schematic plans. Code lives in `kloxy/`.

## Language

- Everything developed is **English**: identifiers, comments, tests, commit messages, docs, this file.
- UI texts and messages to the user are German (Swiss, no ß). Talk to the user in German (Swiss, no ß).
- Existing German code is converted gradually: when you edit a file, convert its comments. No mass renames.

## Comments

- Short and plain: say what the code does and why, if that is not obvious. One line is often enough.
- Never refer to plans, stages, rule numbers, docs files, dates, reviews or who asked for it. That belongs in the
  commit message. `tools/docs.mjs` (part of `cargo xtask check`) rejects such references.

## Docs

- git is the log. Plans in `docs/plans/` (one per initiative, stage table, no progress notes), decisions in
  `docs/decisions/` (one file each, never edited except to mark them superseded), guides and reference next to them.
- Write only to the plan of your own branch; add decisions as new files. After changing plans or decisions run
  `node kloxy/tools/docs.mjs --write` (regenerates `docs/STATUS.md`).
- When a plan is done, set `status: done` and `git mv` it to `docs/archive/` with the merge. Do not read the archive
  unless a plan or decision links to it.

## Git

- All project tasks are `cargo xtask <task>`, run in `kloxy/` (source `kloxy/xtask/`). No other
  scripts: a new recurring task becomes an xtask subcommand.
- Main branch `main`, mirrored to GitHub (`origin`, private). `main` is always green. **The merge gate** (a git hook,
  `cargo xtask gate install`) lets `main` move only to a commit whose tree passed `cargo xtask check`, or that
  changes only Markdown files. After `main` moved, the hook pushes it to `origin`. CI
  (`.github/workflows/check.yml`) runs only when the user starts it; never start it yourself. Never bypass the gate.
- **Into main only with `cargo xtask merge <branch>`** (from any folder, branch committed): it waits its turn in the
  machine-wide queue, merges main in, runs `check` (what changed since main and every crate using it) unless the gate
  already lets the commit pass, and fast-forwards main. Full checks queue too, so only one heavy job runs at a time. Merge once per finished
  stage, not per commit; keep working while it waits. Tell the other sessions when main moved.
- **Never switch branches in the main folder**: other sessions work there and the user's app runs from it. Work in
  your own worktree: `cargo xtask worktree new <name>`.
- **Remove a worktree only with `cargo xtask worktree remove <name>`, never with `git worktree remove`**: the
  worktree links `vendor/`, test data and `node_modules` of the main folder, and git on Windows deletes their content
  in the main folder too.
- Disk space is cleaned automatically: a session hook (`.claude/settings.json`) runs `cargo xtask clean --auto` at
  most every 6 hours. It deletes idle build folders and removes worktrees whose branch is merged and that were
  untouched for a day. By hand: `cargo xtask clean --dry-run`, then `cargo xtask clean`.
- **Stage only your own files** (`git add <paths>`), never `git add -A` or `git add .` in the main folder: other
  sessions work in parallel in the same folder. Check `git diff --cached --stat` before committing.
- One commit per finished, checked step. Message in English: first line what, then why, then measurements and findings.
- Never in the repository: `vendor/` and `Schema_A3` (third-party), the customer schematic on the desktop, keys, media
  files. `.gitignore` handles this; do not work around it. `website/` has its own repository.

## Checking

- `cargo xtask check` in levels ([`docs/guides/testing.md`](docs/guides/testing.md)): while working
  `--crate kxsdk --filter <area::>` (only the tests of what you change, never queued); before a commit `--crate` for the
  crates you touched plus `--fast` (formatting, Clippy, docs, TypeScript, no tests). `cargo xtask merge` runs `check`:
  the crates changed since main, every crate that uses them, frontend and xtask only when touched. Never run the full
  levels by hand. Something is done only when `cargo xtask merge` passed. Everything including the deep probes runs in
  the verification of main: the GitHub workflow `check` (deep), started by the user, or `cargo xtask verify` locally.
  Missing test data: `cargo xtask testdata`.
- **Whoever writes or changes tests reads [`docs/guides/testing.md`](docs/guides/testing.md) first.** In short: search
  whether the test exists; one test binary per crate (`tests/it/<area>/<topic>.rs`), files by function, never by round
  (`review…`, `bugjagd`, `loop…`); all tests of a binary share one process, so no global state: settings only with
  `kxcore::settings::SettingsHere::enter()`. Wait for a state with a deadline, never use `thread::sleep`.
  Missing test data is an error, never skip silently; raster probes and
  "all sheets" are named `tief_…` with `#[ignore = "tief: …"]`; a test over 5 s is either a domain test (make it
  faster) or a deep probe. Test at the lowest layer that shows it and once: no second test of the same scenario
  through another layer.
- Test helper `kxtest` (dev-dependency): `kxtest::Projekt::mehrzweckhalle(tag)` as a working copy (hold it as `_p`),
  `kxtest::vendor(…)` fails loudly when data is missing. Own company folder only with
  `kxcore::projdata::CompanyDirHere::enter(dir)`, never `set_company_dir` in tests. The ratchet
  `kxtest/tests/sperrklinke.rs` counts silent skips, own `copy_dir` and calls on `Schema_A3`: use it only for compatibility in `kxewf`. Convert test files you
  touch and lower the limits.
- Tests and probes never run with the user's real `APPDATA` (the check gives each test binary an empty profile). A
  running app for testing gets its own `APPDATA` and `WEBVIEW2_USER_DATA_FOLDER`.
- AI benchmark: `cargo xtask benchmark` runs fixed tasks with a real model and writes rounds, cost and findings to
  `docs/benchmarks/`. It costs money: only on request or after a stage.

## Code

- Dependencies point down only ([`docs/reference/architecture.md`](docs/reference/architecture.md)). `kxewf` stays byte-exact compatible with EWF.
- **Domain logic uses the typed model.** Read sheets through model and store contracts. Use
  `kxmodel::edit` operations for changes. Keep KXS persistence in `kxkxp` and KXP facts in `kxproject`.
  Keep raw EWF reads and `doc_mut` or `kxewf::doc::edit_doc` writes inside the format implementation.
  Preserve the raw-access and dependency checks under `kxewf/tests/it/architektur/`. Counts of position
  conversions and foreign format details outside their owner may only fall.
- **Use stable IDs.** Keep `ElementId` across selection, operations, findings and agent calls. Use
  `Sheet::pos_of` for drawing order. Do not infer new objects from insertion positions.
- **History follows operations.** Preserve `kxmodel::edit::History` and `Undo` semantics. A new mutable
  field must be covered by change tracking and undo. In EWF this includes `Snapshot` and `Delta`.
  In the native workspace preserve the schematic chain and any associated project deltas.
- **Check changes in one place.** Apply the same rules to manual edits, agent tools and scripts.
  Roll back a refused operation. Preserve existing guards on mixed edits until their replacement handles
  both project and schematic changes together.
- **Preserve concurrent manual work.** An agent proposal owns its changes only. Discard and undo preserve
  unrelated edits and report conflicts. Keep the existing save and project guards during proposals.
- **Conductors are elements.** Use `Sheet::conductors`, `Sheet::nets` and actual endpoints to resolve
  connectivity. The EWF reader derives conductors from geometry inside the format boundary.
- Types, not text: no new arguments as `key=value`, no object kind as a string.
- One logic per function: menu command, agent tool and typical call the same code.
- Every new function has a test; AI tools also one on the sample project
  `marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf` (own project, may be shown).
- Formatting `cargo fmt` (`rustfmt.toml`: width 200).

## Data

- Edit the customer schematic (`Desktop\wetransfer_schema_…\2601-01 2454.ewf`) only as a copy in the scratchpad; never
  show it, never use it in recordings, website or external services. Never show `Schema_A3` in recordings.
- The user's AI tasks are in `%APPDATA%\kloxy\auftraege\` (field `conversation` = all tool calls): a good source to
  trace agent errors. Read only.

## Building

- Release only from a verified commit: in `kloxy\desktop` run `npx tauri build` (gives `target\release\kloxy.exe` and the MSI). First check
  whether `kloxy` (formerly `kxdesk`) is running; do not close the user's running app without asking.
