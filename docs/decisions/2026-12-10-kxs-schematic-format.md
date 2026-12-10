---
title: kloxy schematics are .kxs folders of JSON Lines
status: accepted
supersedes: 2026-12-09-kxp-project-format.md
---

## Context

The own format was named `.kxp` for "kloxy project". A project now holds several schematics and is its own file
([project like a solution](2026-12-10-project-like-a-solution.md)), so `.kxp` names the project and the format of one
schematic needs its own extension. The format itself stays as it was decided.

## Decision

- A kloxy schematic is a folder named `<name>.kxs`. A packed single file for sending is `<name>.kxz` (zip of the
  folder). A project is the file `<name>.kxp`; `p` stands for project, `s` for schematic, like `.sln` and `.csproj`.
- Inside a schematic: `project.json` (head, standard, tag rule), one `.jsonl` file per object kind of the schematic
  (devices, potentials, cables) and `sheets/<num>.jsonl` with one object per line, sorted by id.
- Canonical writing: fixed key order, fixed number format, English keys with units in field names
  (`cross_section_mm2`). The same model gives the same bytes.
- Only changed files are written, atomically (temporary file, then rename). Sheets load on demand. An index may be
  cached, derived and rebuildable, never the source.
- A JSON schema is generated from the Rust types (`docs/reference/kxs.schema.json`); every file can be validated and
  the public SDK uses the same types.
- The AI changes schematics through the typed tools, not by editing files.

## Consequences

- An SQLite or binary store is not used; if loading large schematics ever misses the budget, a derived binary cache
  is added, the text files stay the source.
- UI texts name the format "kloxy-Schema (.kxs)" and the project "kloxy-Projekt (.kxp)".
- The crate `kxkxp` keeps its name until no other work is open on it.
