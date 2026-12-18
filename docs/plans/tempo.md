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
| TEMPO-P0 | Measurement in the repository: replay of real input, timing of core commands, budget test on a generated 500-sheet project | baseline reproducible; budget test in `cargo xtask check` | done |
| TEMPO-P1 | Project index instead of searching all sheets | navigator after a change < 30 ms | done |
| TEMPO-P2 | Input never waits: readers on a published read copy in workers, sheet images beside the core | input block < 16 ms while navigator, checks and export run | done |
| TEMPO-P3 | Answer on release without follow-up work | release to new picture < 30 ms | done |
| TEMPO-P4 | Compute only what changed: nets, sheet facts, findings per sheet revision | follow-up < 16 ms on the reference | done |
| TEMPO-P5 | Lean bridge: binary input channel, answers with changed parts only | pointer to answer p95 < 4 ms | done |
| TEMPO-P6 | Open and save: read sheets in parallel, model on first access, save changed sheets in the background | open < 1 s; saving never blocks | active |
| TEMPO-P7 | Generated UI interface: the commands between core and UI and their types generated from the Rust side instead of written twice; derived data of the project (lists, offer quantities, links) per revision like the sheet facts | a changed command signature fails the TypeScript check; a list after a change on one sheet recomputes only that sheet | active |
| TEMPO-P8 | Drawing a kit and the EWF sync as one batched edit: one model rebuild and one tagging pass per batch, undo one step, ids stable | placing a kit < 100 ms on the reference; the write-back after new kits syncs only their sheets | active |

## Implementation and acceptance

The folder stages parallel reads and writes changed sheets in bounded jobs before publishing the
project file. Saving still waits for the local commit. EWF write-back runs on the existing worker.
The command map is generated with KX_WRITE_COMMANDS=1 cargo test -p kxdesk command_map_matches_the_desktop.
The pipeline editor consumes it. Other clients still own their domain DTOs and need migration.
The index reuses sheet facts, offer inputs and PDF links use the document generation.
Kit placements share a register transaction and defer net construction. Verify the 100 ms target
on the reference hardware independently of the normal performance budget.

## Notes

The budget test fails the check ([decision](../decisions/2026-12-05-hard-performance-budget.md), how it runs:
[decision](../decisions/2026-12-15-performance-budget-runs-alone-after-the-tests.md)). Baseline and the slowest paths:
[benchmark](../benchmarks/2026-12-15_tempo-p0.md).
