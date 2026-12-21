---
id: EFF
title: Low resource use during drawing and agent work on an office laptop
status: ready
---

## Goal

Keep editing responsive on an ordinary office computer during agent work. Measure CPU time, idle activity,
memory, graphics and disk work alongside the existing input latency budgets.

## Scope

One owner for resource measurement, job scheduling and resource regressions. Extend the existing tempo replay
and [baseline](../benchmarks/2026-12-15_tempo-p0.md). TEMPO-P6 owns open and save, P7 the UI bridge and
derived lists, P8 batched edits. Coordinate any shared change with those owners. Start at
[the core worker](../../kloxy/desktop/src-tauri/src/kern.rs) and [the existing replay](../../kloxy/crates/kxcore/tests/it/tempo).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| EFF-1 | Extend desktop replay for paired resource measurements | Reuse the desktop sampler. Script cold and warm open, pan, 100 edits and undo, save, cancellation and close with a fixed offline agent and without it. Run KXS and linked EWF from identical copies, include WebView children and report missing counters. PERF-1 owns the hardware runs. | done |
| EFF-2 | Add counters for idle activity and ten open and close cycles | Track render and model rebuilds after settling. Verify worker and cache counts return to their declared bounds across ten open and close cycles. Isolate recurring work before removing it. Measure CPU separately in PERF-2. | done |
| EFF-3 | Instrument a 100-edit burst during offline agent work | Extend the existing worker burst test to cover actual edits, cancellation and revision changes. Expose queue limit, peak, discarded jobs and input latency. Fail on stale publication, lost accepted edits, lost saves or broken undo. | done |
| EFF-4 | Check cache eviction and repeated undo | Run the EFF-1 replay. On a single-sheet label edit verify unrelated revisions remain intact. Compare cold and evicted results and verify the starting state after 100 edits and undo. Use PERF-4 for CPU and memory ceilings. | open (check) |
| EFF-5 | Detect resource regressions deterministically | Add negative controls to the existing isolated checks. An extra rebuild and a queue above its declared bound must each fail. The unchanged replay passes. Keep machine-dependent timings in final verification. | done |

## Notes

Queued list work checks the originating document between stages. Closing the document cancels the
remaining reads. Publication also checks the revision, plant and patterns. Local desktop saves hold
a writer lease until the snapshot is acknowledged or dropped. Performance acceptance stays in PERF.

Run `tools/desktop-profile.ps1 -Exe <desktop> -Fixture <native.kxs> -LinkedFixture <source.ewf>`
for paired replay. Use matching fixtures. Each run copies each input into fresh profiles with and
without ten offline agent reads. The replay checks idle rebuilds, pans, cancels a save snapshot,
checks each of 100 undo steps, saves and repeats close and warm open ten times. Inspect each
`replay.json` alongside process totals and missing counters in `runs.csv`. Idle CPU is a separate run.

Reuse the bounded drawing and hit-grid caches, hidden-pane suspension and worker cancellation.
The desktop worker replay uses 100 text edits on a private native sheet, ten local agent reads,
a cancelled queue, two saves reopened from disk and 100 undo steps. The command mailbox runs on
the test thread and the worker runs on its own thread. Run the test filter
`edit_burst_with_offline_agent` with output enabled to inspect peak pending jobs, discarded page
jobs and input times. The counts enforce the contract. Timings are descriptive. Negative controls
retain a second job and evict an unchanged drawing to force a redundant rebuild.
Use [PERF](performance-acceptance.md) for the fixture matrix, hardware and release criteria.
See the [integration scenario](../reference/schematic-integration.md).
