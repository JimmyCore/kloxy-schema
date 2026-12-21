---
id: STUDIO
title: Future controller generation, web HMI and integrated verification
status: idea
---

## Goal

A planner describes the intended behaviour of an existing plant in natural language. Studio shows the
affected functions, control logic, HMI bindings and tests as one reviewable change. The plant continues
to operate without Studio, an AI provider or internet access.

## Scope

These packages are deferred under [schematics first](../decisions/2026-12-18-schematics-first.md).
Use the [Studio boundaries](../reference/studio.md#developing-a-module-independently) and extend the
accepted [H01 case](plant-reasoning.md#pilot). Carry forward approved [planning decisions](preplanning.md),
stable equipment and point IDs, I/O bindings, protected edits and outstanding obligations. Keep source prose
and reviewed executable behaviour distinct. An ambiguous requirement remains open.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| STUDIO-1 | Translate reviewed intent into executable functions | Extend PLANT-5 with a versioned, target-independent representation of inputs, units, operating modes, transitions, priorities, timers, reset behaviour and command versus measured feedback. Show the original requirement and proposed behaviour together. A virtual clock reproduces independent normal, late, missing, invalid and restart traces. Unsupported clauses stay visible. | idea |
| STUDIO-2 | Generate and check one controller target | After STUDIO-1, map a supported subset through the [controller adapter](../reference/studio.md#polymorphism-at-a-real-boundary). Pin toolchain and libraries, preserve authored extensions and map diagnostics back to project IDs. Demonstrate import, compilation and matching observed traces on the selected target. Refuse unsupported semantics explicitly. | idea |
| STUDIO-3 | Generate a web HMI from typed bindings | After STUDIO-1, extend [GA bindings](../../kloxy/crates/kxcore/src/docs/ga.rs) into typed reads and permitted commands. Generate editable equipment views, units, feedback and alarms. Reuse the reference traces. Expose stale or invalid readings, preserve layout on regeneration and reject unauthorised commands at the service. | idea |
| STUDIO-4 | Verify the complete plant workflow | After STUDIO-2 and STUDIO-3, pair controller, process simulation, HMI and commissioning evidence by revision. Run the [end-to-end example](../reference/studio.md#first-end-to-end-example). Test a delay-only change, signal failure, recovery and rollback of local edits. Keep simulation separate from live connections, deployment permission and field sign-off. | idea |

## Notes

- Treat a CODESYS Structured Text prototype and a Saia PG5/Fupla feasibility study as candidates.
  Select one target from a real pilot. Require a working toolchain test before promising native compatibility.
- When scheduling this work, split implementation, automated verification and external acceptance into
  separate rows. Reuse the [delivery](engineering-delivery.md) archive and retest workflow.
  Generating an artefact gives no permission to deploy or operate equipment.
