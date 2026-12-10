---
title: kloxy projects are .kxp folders of JSON Lines
status: superseded
superseded-by: 2026-12-10-kxs-schematic-format.md
supersedes: 2026-12-09-kloxy-format-text-folder.md
---

## Context

The own format needs a short extension like the formats of the trade (`.ewf`, `.elk`, `.dwg`) and has to be
diffable (versions, git, reviewing AI changes), readable by the AI, fast to load sheet by sheet and safe on crashes.
The previous decision named files and fields in German; everything developed is English.

## Decision

- A kloxy project is a folder named `<name>.kxp`. A packed single file for sending is `<name>.kxz` (zip of the
  folder). Neither extension is used by CAD or engineering software; `.kxp` is only listed for an obsolete recipe
  program.
- Inside: `project.json` (head, standard, tag rule), one `.jsonl` file per project-wide object kind (devices,
  potentials, cables) and `sheets/<num>.jsonl` with one object per line, sorted by id.
- Canonical writing: fixed key order, fixed number format, English keys with units in field names
  (`cross_section_mm2`). The same model gives the same bytes.
- Only changed files are written, atomically (temporary file, then rename). Sheets load on demand. A project-wide
  index may be cached, derived and rebuildable, never the source.
- A JSON schema is generated from the Rust types; every file can be validated and the public SDK uses the same types.
- The AI changes projects through the typed tools, not by editing files.

## Consequences

- An SQLite or binary store is not used; if loading large projects ever misses the budget, a derived binary cache is
  added, the text files stay the source.
- UI texts name the format "kloxy-Projekt (.kxp)".
