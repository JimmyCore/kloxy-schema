---
id: PERF
title: Release performance and resource acceptance
status: ready
---

## Goal

Validate the completed desktop changes together on the same hardware and projects. Keep release
measurements separate from development and retain the existing automated regression checks.

## Scope

Use [EFF](desktop-efficiency.md) and [TEMPO](tempo.md) as the source of the implementation requirements.
Keep the baseline commit available for comparison. Record the exact build, settings and fixture for each run.
The Windows [desktop sampler](../../kloxy/tools/desktop-profile.ps1) collects sampled process counters
during a desktop replay or a stationary session with `-IdleSeconds 60`. It can miss short-lived processes.
The [office proxy measurements](../benchmarks/2026-12-19_tempo-office.md) cover drawing, list generation,
desktop input and idle CPU. The reference laptop, agent, save and cancellation scenarios remain open.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| PERF-1 | Validate EFF-1 | Record CPU model, cores, RAM, graphics, power mode, build and fixture. Measure at least three quiet runs of cold and warm open, idle, pan, edit, undo, agent replay, cancellation and save. Report median, tail latency with sample count, CPU seconds, peak private memory, bytes read and written and any available GPU or energy counters. Mark unavailable counters. | open |
| PERF-2 | Validate EFF-2 | During 60 seconds after settling, a stationary view without active jobs has no repeating render or model rebuild and averages below 1% total machine CPU for the app tree on the reference profile. After ten open and close cycles, worker and cache counts return to their expected bounds. | open |
| PERF-3 | Validate EFF-3 | During a scripted burst of 100 edits with an agent replay, report queue high-water mark, stale jobs dropped and input latency. The queue stays within its declared limit. A cancelled or old job publishes nothing. Save, undo and accepted edits are never dropped. | open |
| PERF-4 | Validate EFF-4 | Set explicit per-fixture memory and CPU-time ceilings from EFF-1 before optimisation. Show before and after for the same build profile and data. Editing a label on one sheet leaves unrelated sheet revisions intact. Eviction and a cold rebuild preserve results. A loop of 100 repeated edits and undo stays within the agreed ceiling. | open |
| PERF-5 | Validate EFF-5 | A seeded extra rebuild or unbounded queue fails a deterministic check. Publish paired native KXS and linked EWF results for the same work, with and without an offline agent. Verify the existing TEMPO latency budgets, report remaining misses and separate initial conversion from everyday work. | open |
| PERF-6 | Verify TEMPO-P6 through TEMPO-P8 against the reference and large fixtures. | Report cold and warm open separately, input during save, changed-sheet counts for lists and EWF, and kit placement time against the original targets. | open |

## Notes


Capture the original baseline first, then compare the completed changes. Proposed reference profile is Windows, four CPU
cores, 16 GB RAM, integrated graphics, SSD and balanced power. Record actual hardware and distinguish a proxy
from a real run. Use the 53-sheet replay for quick checks, the 173-sheet reference and 500-sheet fixture for
release measurements. Use a fixed local provider replay to isolate application costs from network wait.
The idle target is provisional. Validate it on the reference profile before making it a release threshold.
See the [integration scenario](../reference/schematic-integration.md).
