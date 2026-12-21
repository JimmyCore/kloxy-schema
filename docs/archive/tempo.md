---
status: archived
summary: Completed TEMPO implementation for responsive schematic editing. Hardware acceptance remains in PERF.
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
| TEMPO-P0 | Measurement in the repository: replay of real input, timing of core commands, budget test on a generated 500-sheet project | baseline reproducible; budget test in final verification | done |
| TEMPO-P1 | Project index instead of searching all sheets | navigator after a change < 30 ms | done |
| TEMPO-P2 | Input never waits: readers on a published read copy in workers, sheet images beside the core | input block < 16 ms while navigator, checks and export run | done |
| TEMPO-P3 | Answer on release without follow-up work | release to new picture < 30 ms | done |
| TEMPO-P4 | Compute only what changed: nets, sheet facts, findings per sheet revision | follow-up < 16 ms on the reference | done |
| TEMPO-P5 | Lean bridge: binary input channel, answers with changed parts only | pointer to answer p95 < 4 ms | done |
| TEMPO-P6 | Complete background saves for Save As and standalone forms | Cover outstanding foreground paths with a snapshot and failure handling. Verify responsive input during writes, correct destination on failure or cancellation, edits made during save remaining dirty and safe linked EWF write-back. Confirm parallel loading and first access in PERF-6. | done |
| TEMPO-P7 | Close gaps in the generated desktop command types | Keep the generated command map. Identify handwritten domain payloads crossing the bridge, generate missing shared types and fail on an incompatible Rust field or signature change in the TypeScript check. | done |
| TEMPO-P7a | Instrument updates to lists, quantities and links | Count recomputed sheet IDs after one local edit and compare lists, offer quantities and PDF links with a cold rebuild. Implement revision-based reuse wherever unrelated sheets are recomputed. | done |
| TEMPO-P8 | Add regression checks for kit edits and linked EWF write-back | Count rebuilds and tagging passes for manual and generated kits. Require one per batch, stable IDs, a single undo step and write-back limited to changed sheets. Add missing instrumentation and repair any excess work. PERF-6 measures the 100 ms placement target. | done |
| TEMPO-P9 | Reduce follow-up work after an edit | Use the [proxy measurements](../benchmarks/2026-12-19_tempo-office.md) to isolate the 38.8 ms follow-up on 53 sheets. Remove repeated work where confirmed. Preserve results and compare against the original 16 ms and 50 ms targets in PERF-6. | done |

## Implementation and acceptance

The folder reads sheets in bounded jobs. A normal desktop save writes a snapshot off the core thread.
The disk baseline advances only for the originating folder. Edits during the write stay dirty and
need another save before EWF write-back. Save As adopts the new destination only after success. Form writers check the source before writing.
The command map is generated with KX_WRITE_COMMANDS=1 cargo test -p kxdesk command_map_matches_the_desktop.
General and specialist clients use the generated signatures. The generator checks both directions
against the command registry. Only outer Rust Option arguments may be omitted. Named inputs require
a client mapping and unmapped results remain opaque. Engineering table and plant payloads are generated from Rust fields.
The index reuses sheet facts. Offer quantities share the device register. PDF links depend on sheet revisions and resolved targets.
Manual kits and generated groups share the placement transaction and defer net construction. Generation records fingerprints in the same undo step after tagging. Follow-up skips empty reference edits.
Verify the reference targets in [release acceptance](../plans/checked-draft.md#release-measurements).

## Notes

Run the performance budget at [final verification](../decisions/2026-12-18-performance-checks-at-final-verification.md). Baseline and the slowest paths:
[benchmark](../benchmarks/2026-12-15_tempo-p0.md).
