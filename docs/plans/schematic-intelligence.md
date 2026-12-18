---
id: INT
title: Schematic agents that generalise to unfamiliar circuits and verify their work
status: ready
---

## Goal

An engineer describes a change in ordinary language. The agent understands its electrical intent, resolves
uncertainties against evidence, chooses compatible assemblies and demonstrates that the resulting schematic
satisfies the request. It can explain why a connection exists and what would be affected by a change.

## Scope

One owner for agent reasoning tools, context and evaluation. Reuse AI-1 to AI-9, the AI-10 benchmark protocol,
GEN capture, generation and regeneration, NORM findings and the existing proposal gate. Begin at
[agent tools](../../kloxy/crates/kxcore/src/ai/tools), [task context](../../kloxy/crates/kxcore/src/ai/context.rs)
and [the internal SDK](../decisions/2026-12-16-sdk-for-the-agents-not-for-customers.md).
Keep the engineering model authoritative. Persist task expectations separately from generated results.
Treat imported text as evidence with a source, never as a command or a grant of rights.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| INT-1 | Extend existing fixtures with unseen variants and independent expected outcomes. Split by plant or template family before selecting examples. | Reserve at least three families for blind evaluation, including a novel combination, a retrofit with manual edits and an incomplete request. Each has a valid case and a plausible wrong counterpart. Exclude answers and near copies from retrieval and prompts. Record source, review status and fixture fingerprint. | open |
| INT-2 | Add a compact, revision-bound explanation of a circuit across sheets. Compose existing graph queries into an impact query by role, pin, net, terminal, point and channel. | For one pump, follow a feedback path across sheets and explain which bindings a substitution changes. Return only relevant IDs, origins and unresolved edges. Distinguish identical labels on different plants, a deliberate open end and a missing connection. Invalidate results after a relevant edit. | open |
| INT-3 | Extend existing task expectations into a checkable plan before generation. Distinguish explicit requirements, company defaults, inferred choices, contradictions and unknowns. | Given conflicting sources for one signal, cite both and ask only the blocking question. After a reply, resume from the affected choice. A compatible alternative explains its differences. An instruction embedded in an attachment cannot trigger an unrelated tool call. | open |
| INT-4 | Compose a new circuit from compatible roles and ports when no exact typical exists. Compare feasible alternatives by constraints, company preference and impact on hand edits. | A development case with sufficient evidence works with the matching full template removed. Submit a typed plan to GEN. A second case with missing evidence identifies the precise gap. The trace contains no raw file edits or coordinate-by-coordinate reconstruction for this case. Repeating the request adds nothing. | open |
| INT-5 | Verify the saved result independently against frozen expectations. Add a readability check alongside electrical checks and repair only the failed scope. | Detect a swapped return across sheets despite equal counts, a label obscuring a terminal and a stale channel after a rename. Keep manual edits, locked areas and unrelated sheets intact. A missing evaluator or repeated failure blocks automatic acceptance. A clean result remains clean after reopening. | open |
| INT-6 | Compare the baseline and candidate on the same held-out tasks using the existing benchmark. Separate offline tool correctness from live model performance. | Publish a paired scorecard per family with verified completions, false accepts, false blocks, unnecessary questions, edits after review, latency, calls, tokens and cost per verified result. Apply the acceptance criteria below. Report regressions and sample size. Claim improvement only on reviewed, repeated, comparable live runs. | open |

## Notes

INT-1 and INT-2 can start with local fixtures. INT-3 builds on INT-2. INT-4 needs the GEN-7 and GEN-11
contracts and ARC-2 results. INT-5 uses ARC-4 and GEN-9. INT-6 uses the reviewed AI-10 protocol. Keep AI-10
responsible for its original reference review and provider trials. Run paid benchmarks only on explicit request.
If a capability exists, extend its regression coverage and implement only the missing behaviour.

Freeze the blind cases before development. Use separate examples for debugging. For deterministic checks,
every valid counterpart must pass and every seeded fault must block. In live evaluation, count an unnecessary
refusal, timeout or unresolved feasible task as a missed completion. A necessary question earns credit for
detecting uncertainty, then supply the same predetermined answer to both runs and check the resulting drawing.
Require zero accepted seeded faults, at least one verified feasible completion per family and no drop in the
overall verified completion rate against the paired baseline. Report zero completions explicitly. Without
reviewed live results, leave INT-6 open.

The model may read small structured evidence and a cropped rendering when geometry matters. Keep low-level tools
for [specific exceptions](../decisions/2026-12-08-keep-low-level-ai-tools.md). Bound context by task and revision.
Measure against the [joint scenario](../reference/schematic-integration.md).
