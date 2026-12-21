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
| INT-1 | Extend existing fixtures with unseen variants and independent expected outcomes. Split by plant or template family before selecting examples. | Reserve at least three families for blind evaluation, including a novel combination, a retrofit with manual edits and an incomplete request. Each has a valid case and a plausible wrong counterpart. Exclude answers and near copies from retrieval and prompts. Record source, review status and fixture fingerprint. | done |
| INT-2 | Add a compact, revision-bound explanation of a circuit across sheets. Compose existing graph queries into an impact query by role, pin, net, terminal, point and channel. | For one pump, follow a feedback path across sheets and explain which bindings a substitution changes. Return only relevant IDs, origins and unresolved edges. Distinguish identical labels on different plants, a deliberate open end and a missing connection. Invalidate results after a relevant edit. | done |
| INT-3 | Extend existing task expectations into a checkable plan before generation. Distinguish explicit requirements, company defaults, inferred choices, contradictions and unknowns. | Given conflicting sources for one signal, cite both and ask only the blocking question. After a reply, resume from the affected choice. A compatible alternative explains its differences. An instruction embedded in an attachment cannot trigger an unrelated tool call. | done |
| INT-4 | Compose a new circuit from compatible roles and ports when no exact typical exists. Compare feasible alternatives by constraints, company preference and impact on hand edits. | A development case with sufficient evidence works with the matching full template removed. Submit a typed plan to GEN. A second case with missing evidence identifies the precise gap. The trace contains no raw file edits or coordinate-by-coordinate reconstruction for this case. Repeating the request adds nothing. | done |
| INT-5 | Verify the saved result independently against frozen expectations. Add a readability check alongside electrical checks and repair only the failed scope. | Detect a swapped return across sheets despite equal counts, a label obscuring a terminal and a stale channel after a rename. Keep manual edits, locked areas and unrelated sheets intact. A missing evaluator or repeated failure blocks automatic acceptance. A clean result remains clean after reopening. | done |
| INT-6 | Compare reviewed blind tasks by family | After INT-6a and INT-6b, run the paired protocol below. Publish sample sizes, regressions, verified completions, false accepts and blocks, questions, edits after review, latency, calls, tokens and cost per verified completion. Keep failed runs in the totals. | open (live) |
| INT-6a | Connect blind tasks to the benchmark runner | Give each valid and faulty variant a distinct task ID, family, starting drawing, prompt and a fixed reply when clarification is needed. Run the real tool path with an offline provider. Score the reopened result against private expectations. Test that answers and near copies stay outside prompts and retrieval, all families reach the paired scorecard on synthetic trials and unreviewed, missing or mismatched pairs fail. | done |
| INT-6b | Review the blind cases independently | An engineer reviews the starting files, expected endpoints, protected edits, questions and seeded faults for all three families. Freeze the reviewed versions and fingerprints before any provider comparison. | open (review) |
| INT-7 | Budget the complete model request. Attribute input to system instructions, tool definitions, history, attachments and task evidence. Retain the original task record locally and compact only the outgoing view. | Replay a long task, resume it and edit a referenced point. Preserve rights, unanswered questions, citations, tool call pairs and the current revision. Compare input per verified task to a fresh baseline and report cached input separately. Aim for 50% less input on the long replay with every positive and negative check preserved. Label estimates separately from provider usage. | done |
| INT-8 | Extend AI-7 and INT-2 to rank compatible assemblies by roles, ports and electrical topology. Filter incompatible signals and variants before ranking. | With tags, page numbers and positions changed, the compatible assembly ranks ahead of a visually similar wrong circuit. Show matched paths, gaps and exclusions. Measure top-three retrieval against AI-7 on development cases. Exclude blind examples and other clients' data. | done |
| INT-9 | Turn a reviewed correction into an optional local regression example. Link the scoped starting state, request, proposal, manual delta, final result, review state and versions. | Replay a synthetic correction and reproduce both the original fault and the verified fix. Acceptance alone does not count as review. Test disabled capture, redaction, project isolation, deletion and exclusion from blind tests. No automatic collection, export, upload or model training. | done |
| INT-10 | Use traces to identify repetitive calls. Batch one frequent sequence or reuse an existing typed operation with the same permissions, diagnostics and undo. | Compare the same task before and after. Reduce calls and report retries, latency and input per verified completion. Reopen and compare endpoints and labels. A denied or stale edit leaves no partial changes. Preserve low-level tools for exceptional cases. | done |

## Offline verification

- Point impact is verified in two fixtures. The L01 sensor test follows terminals and cable cores
  across the drawing and rejects partial keys. H01 tests the bound pump channel E2 and observes a
  new revision with the same point identity after renaming. A separate reference trace follows
  the connection across sheets 103 and 101.
- The generation test checks a conflict before any proposal, then reopening, idempotence and
  a wrong endpoint. The resolver test rejects a reply for a different aggregate. A geometry
  test covers a terminal inside a rotated label and a point at the frame edge.
- The [paired H01 replay](../benchmarks/2026-12-18_int-offline.md#h01-table-verification) verifies
  the same channel and labels after reopening in two calls instead of three. Provider measurements
  remain part of live acceptance.
- `company_roles_generate_without_a_whole_pump_typical` exercises a missing role, a two-part
  pump assembled without a full binding and an empty repeat generation.
- `top_three_prefers_the_return_path_over_a_visual_match` compares two orderings on the same
  four endpoints. The comparable integration test checks the real sheet and signal exclusions.
- `reviewed_channel_replay_stays_local` and `arc_h01_agent_and_editor_share_point_identity_and_history`
  cover disabled capture, review, aliases, deletion and a fresh document after reopening.

## Offline implementation

See the [offline scorecard](../benchmarks/2026-12-18_int-offline.md) for fixture provenance,
reproduction and the live acceptance boundary. The trace and contract tests use local data only.

- `find_point` accepts `replacement_pins`. An empty list models removing all pins. A full project
  point key also returns its channel bindings even when a drawing cannot be resolved.
  `engineering_comparable` takes hard `neighbours` and a preferred destination pin map
  `target_pins`. A neighbour and its target pin must match on the same endpoint.
- `engineering_generate` accepts `choices` scoped by plant code, aggregate ID and part key
  from preview. Each evidence entry has a source, signal and basis (`explicit`, `company`
  or `inferred`). A conflict at the strongest level or an inference requires a scoped user
  answer. The plan must match before any plant changes. Evidence cannot authorise tools.
- Company files named `Typicals/*.composition.json` can fill gaps in typical coverage. A bound
  typical wins. The role key remains stable for regeneration. Each role lists approved single-part
  catalog IDs in preference order. Specify a channel and exact signal for connected field devices
  or an exact kit or device name for parts without a controller port. Example for a wired pump

```json
{
  "id": "pump_pair",
  "aggregate_type": "aggr.pu",
  "connection": "wired",
  "roles": [
    {"key": "main", "kit": "Motorabgang 3~", "alternatives": ["power"]},
    {"key": "field", "device": "Drehstrom-Motor", "alternatives": ["motor"]}
  ]
}
```

- The proposal gate checks requested labels against terminal pin locations using rotated
  text frames. Missing render data blocks acceptance. These are frame intersections,
  with no glyph-level visibility analysis.
- `review_point_correction` requires explicit enablement on the current document. It records
  local aliases for the proposed and corrected point keys and their revisions. The examples
  disappear when the document closes and can be deleted individually.
- `engineering_cells_set` with `read_back` checks table read permission first and returns
  only the requested fields in input order. The normal proposal and stale checks still apply.

## Handoff for parallel work

The six opt-in tasks pair valid and conflicting starting annotations for heat recovery, smoke
retrofit and a glycol loop. The offline provider exercises actual agent tools. The evaluator
checks the saved connection annotation, placement and protected drawing against the private
[contracts](../../kloxy/crates/kxcore/tests/it/ki/held_out.json). These tasks test interpretation
of documented endpoints, not physical continuity through the circuit. The synthetic paired
scorecard does not constitute independent review. Keep provider runs blocked until INT-6b.
Use separate development cases to debug the runner.

| Existing owner | Interface with INT |
|---|---|
| AI and GEN | Reuse the task record, point and circuit queries, comparable assemblies, generator and AI-10 protocol. Keep the held-out answers outside all retrieval and prompts. |
| ARC and NORM | Reuse permission checks, revision checks, history and rule findings. Agree on typed results before changing shared proposal code. |
| TEMPO and EFF | Share the same offline workload. INT measures model traffic and calls. EFF measures desktop resources. TEMPO owns editor latency. |
| NAT and DAY | Verify the same supported edit through native and linked EWF workflows in the [shared scenario](../reference/schematic-integration.md). Keep format details outside agent tools. |

Use reviewed, authorised examples only. Keep specialist models, model routing and company-wide document
indexing outside these stages. Evaluate them separately if the measured failure cases justify them.

## Optional extensions

These ideas require a separate scope decision. None is needed for the blind comparison.

- Measure how often outgoing requests exceed a chosen limit before adding hard caps, evidence prioritisation
  or a token display. The [request budget](../../kloxy/crates/kxagents/src/budget.rs) estimates input and
  compacts repeated reads. Keep provider usage separate.
- The correction hook is exercised in tests. A desktop review flow and retention across sessions would need
  explicit opt-in, project isolation, redaction, individual deletion and separate permission for any export.
- Comparable search stays in the open project. Evaluate a company library only with approved assemblies,
  client isolation and an independent check for overlap with the blind tasks.

## Notes

AI-10 owns the original references and AI-10a the original provider trials. INT-6 uses the same protocol
on its own families. Run paid benchmarks only on explicit request. Use equal repetition counts of at least
two per task and build, with the same model, inputs and allowed questions.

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
