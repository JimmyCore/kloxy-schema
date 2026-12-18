---
id: TEMPO
title: Smooth on large schematics
status: ready
---

## Goal

Input never waits, in both formats. Speed comes from the shared layers (model, index, derived data, rendering), never
from the format. Measured on the reference schematic (173 sheets) and a generated 500-sheet project.

| Budget | Target |
|---|---|
| Longest input block after a change | < 16 ms |
| Release to new picture | < 30 ms |
| Follow-up work after a change | < 16 ms, < 50 ms with 500 sheets |
| Pointer to answer, p95 | < 4 ms |
| Open until usable | < 1 s |
| Saving | in the background, input never blocked |

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| TEMPO-P0 | Measurement in the repository: replay of real input, timing of core commands, budget test on a generated 500-sheet project | baseline reproducible; budget test in `cargo xtask check --deep` | done |
| TEMPO-P1 | Project index instead of searching all sheets | navigator after a change < 30 ms | done |
| TEMPO-P2 | Input never waits: readers on a published read copy in workers, sheet images beside the core | input block < 16 ms while navigator, checks and export run | done |
| TEMPO-P3 | Answer on release without follow-up work | release to new picture < 30 ms | done |
| TEMPO-P4 | Compute only what changed: nets, sheet facts, findings per sheet revision | follow-up < 16 ms on the reference | done |
| TEMPO-P5 | Lean bridge: binary input channel, answers with changed parts only | pointer to answer p95 < 4 ms | done |
| TEMPO-P6 | Open and save: read sheets in parallel, model on first access, save changed sheets in the background | open < 1 s; saving never blocks | active |
| TEMPO-P7 | Generated UI interface: the commands between core and UI and their types generated from the Rust side instead of written twice; derived data of the project (lists, offer quantities, links) per revision like the sheet facts | a changed command signature fails the TypeScript check; a list after a change on one sheet recomputes only that sheet | active |
| TEMPO-P8 | Drawing a kit and the EWF sync as one batched edit: one model rebuild and one tagging pass per batch, undo one step, ids stable | placing a kit < 100 ms on the reference; the write-back after new kits syncs only their sheets | active |

## Implementation and acceptance

The folder reads sheets in bounded jobs. A normal desktop save writes a snapshot off the core thread.
The disk baseline advances only for the originating folder. Edits during the write stay dirty and
need another save before EWF write-back. Save As and standalone forms use the foreground path.
The command map is generated with KX_WRITE_COMMANDS=1 cargo test -p kxdesk command_map_matches_the_desktop.
General and specialist clients use the generated signatures. The generator checks both directions
against the command registry. Only outer Rust Option arguments may be omitted. Named inputs require
a client mapping and unmapped results remain opaque. Domain DTO definitions remain handwritten.
The index reuses sheet facts, offer inputs and PDF links use the document generation.
Manual kits and generated groups share the placement transaction and defer net construction.
Verify the reference targets in [release acceptance](performance-acceptance.md).

## Notes

Run the performance budget at [final verification](../decisions/2026-12-18-performance-checks-at-final-verification.md). Baseline and the slowest paths:
[benchmark](../benchmarks/2026-12-15_tempo-p0.md).
