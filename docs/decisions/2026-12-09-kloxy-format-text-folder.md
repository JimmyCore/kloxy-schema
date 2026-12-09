---
title: kloxy format is a folder of JSON Lines text files
status: superseded
supersedes: 2026-12-04-kloxy-format-text-files.md
superseded-by: 2026-12-09-kxp-project-format.md
---

## Context

The own format needs to be diffable (versions, git, reviewing AI changes), readable by the AI, fast to load sheet by
sheet and safe on crashes.

## Decision

- A project is a folder: `projekt.json` (head, standard, tag rule), one `.jsonl` file per project-wide object kind
  (devices, potentials, cables) and `blaetter/<num>.jsonl` with one object per line, sorted by id.
- Canonical writing: fixed key order, fixed number format, units in field names (`querschnitt_mm2`). The same model
  gives the same bytes.
- Only changed files are written, atomically (temporary file, then rename). Sheets load on demand. A project-wide
  index may be cached, derived and rebuildable, never the source.
- A JSON schema is generated from the Rust types; every file can be validated and the public SDK uses the same types.
- The AI changes projects through the typed tools, not by editing files.

## Consequences

- An SQLite or binary store is not used; if loading large projects ever misses the budget, a derived binary cache is
  added, the text files stay the source.
