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
| EFF-1 | Create a reproducible release profile on a reference office laptop. Capture the whole application including its WebView processes. | Record CPU model, cores, RAM, graphics, power mode, build and fixture. Measure at least three quiet runs of cold and warm open, idle, pan, edit, undo, agent replay, cancellation and save. Report median, tail latency with sample count, CPU seconds, peak private memory, bytes read and written and any available GPU or energy counters. Mark unavailable counters. | open |
| EFF-2 | Identify background work while idle and after closing a project. Remove redundant polling, redraws, indexing and retries where measured. | During 60 seconds after settling, a stationary view without active jobs has no repeating render or model rebuild and averages below 1% total machine CPU for the app tree on the reference profile. After ten open and close cycles, worker and cache counts return to their expected bounds. | active |
| EFF-3 | Bound worker queues, prioritise interactive input and coalesce superseded derived jobs by revision. Support cancellation and stale-result rejection. | During a scripted burst of 100 edits with an agent replay, report queue high-water mark, stale jobs dropped and input latency. The queue stays within its declared limit. A cancelled or old job publishes nothing. Save, undo and accepted edits are never dropped. | active |
| EFF-4 | Profile the largest memory and CPU consumers. Target one measured bottleneck at a time with scoped immutable reads, delta invalidation or bounded caches. | Set explicit per-fixture memory and CPU-time ceilings from EFF-1 before optimisation. Show before and after for the same build profile and data. Editing a label on one sheet leaves unrelated sheet revisions intact. Eviction and a cold rebuild preserve results. A loop of 100 repeated edits and undo stays within the agreed ceiling. | active |
| EFF-5 | Extend the existing isolated budget run with stable resource checks. Keep hardware-dependent readings in the release report. | A seeded extra rebuild or unbounded queue fails a deterministic check. Publish paired native KXS and linked EWF results for the same work, with and without an offline agent. Verify the existing TEMPO latency budgets, report remaining misses and separate initial conversion from everyday work. | open |

## Notes

Queued list work checks the originating document between stages. Closing the document cancels the
remaining reads. Publication also checks the revision, plant and patterns. Local desktop saves hold
a writer lease until the snapshot is acknowledged or dropped. Performance acceptance stays in PERF.

Develop the worker, caches and UI first. Run the [release checks](performance-acceptance.md) together afterwards. Proposed reference profile is Windows, four CPU
cores, 16 GB RAM, integrated graphics, SSD and balanced power. Record actual hardware and distinguish a proxy
from a real run. Use the 53-sheet replay for quick checks, the 173-sheet reference and 500-sheet fixture for
release measurements. Use a fixed local provider replay to isolate application costs from network wait.
The idle target is provisional. Validate it on the reference profile before making it a release threshold.
See the [integration scenario](../reference/schematic-integration.md).
