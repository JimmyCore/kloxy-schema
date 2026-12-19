---
id: AI
title: Reliable schematic agents on the engineering model
status: ready
---

## Goal

A planner asks for a mixed heating group H01, names the pump, a PT1000 flow sensor and a modulating valve,
then changes one requirement. The agent uses the company's engineering data, shows the proposed changes and
explains which requirements the drawing satisfies. Missing evidence stays visible. A repeated request produces
no duplicate devices, points or sheets. Discard and undo preserve unrelated edits by the planner.

The first milestone is a checked proposal for one plant. The second is a generated and independently verified
schematic for that plant. Existing drawings remain editable while generator coverage grows.

## Scope

- **Agent team** owns task state, tool adapters in `kxcore/src/ai`, context selection, proposal completion,
  recovery and evaluation. The [agent workspace](../archive/ai-schema-builder.md) supplies tasks, permissions and proposals.
  The task stores requested changes, evidence and unresolved obligations against stable project IDs.
  [GEN](generation.md) owns the engineering model, derivation, typicals, layout, generation and regeneration.
  Use its project objects as the only plant model, in line with [generation scope](../decisions/2026-12-09-generation-scope.md).
- **Engineering handoff.** Wrap GEN-2 tables and GEN-3's `engineering_plant_types`, `engineering_plant_make`,
  `engineering_plant_derive` and `engineering_missing` as soon as available. Ask the owning team for any missing
  structured results. Agree on local port IDs, role bindings and versioned origins with GEN-4 before generation.
  Reuse [typical bindings](../decisions/2026-12-10-typicals-are-drawings-bound-to-catalog-fields.md) and
  [hand-edit handling](../decisions/2026-12-09-generated-schematic-and-hand-changes.md).
- **Platform handoff.** Read the neutral model, symbol definitions and project graphs. Use existing SDK operations,
  rules and history. [ADP](../archive/ewf-adapter.md) owns format conversion, [SET](../archive/settings.md) owns settings,
  [NORM](norm.md) owns rule definitions and release checks. Agent tools respect the signed-in user's rights,
  task mode and delegated scope, including calls from scripts.
- **Completion.** Derive testable expectations from the request, project and approved rules before drawing.
  Read actual objects and connections back from the proposed result. Each requirement records its source,
  expected value, observed value, affected IDs and status. Automatic acceptance requires all in-scope requirements
  to be verified, all required checks to have run successfully and no new blocking findings. An explicitly
  placement-only task can finish with documented open boundaries. A draft with unresolved design decisions
  stays available for review. Project release remains a separate decision.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| AI-1 | Record delegated edits under the proposal owner while retaining the author. Cover direct tools, nested commands and scripts. | On Mehrzweckhalle Nord sheet 102, child and lead each add a text. Preview includes both exactly once. Discard or accept followed by undo removes both, redo restores both once, and an intervening manual note survives. A child finding counts against the proposal. | done |
| AI-2 | Track each requested item through partial batches with a stable request key and explicit completion state. Roll back a failed assembly and keep independent successes. | Request 16 pump feeders on a sheet with room for 12. The four pending items block automatic acceptance. Retrying only the remainder yields exactly 16. Replaying the request adds zero. A failed subpart never counts as placed. | done |
| AI-3 | Separate catalogue search from binding. Check explicit technical properties, variant, role and evidence before placing. Bind the requested function to its model field and drawing text. | PT100 cannot satisfy PT1000. An unverified generic sensor or on/off valve cannot satisfy an explicit PT1000 or modulating 0–10 V request. A compatible confirmed choice succeeds. Distinct flow and return labels survive reopening. | done |
| AI-4 | Expose focused plant, point and connection queries over project IDs, sheet graphs and cross-references. Return the current revision, endpoint roles, open boundaries and ambiguous matches. | A query for one sample point finds its actual device and path across sheets, identifies a missing endpoint and distinguishes two similar tags without fetching every sheet. | done |
| AI-5 | Assemble a task-specific context from the target plant, applicable company rules, selected evidence, outstanding items and changes since the previous revision. | A follow-up after a manual edit sees the new value. Unchanged sheets and unrelated catalogues stay out of the next request. A resumed task recovers its outstanding items and citations. | done |
| AI-6 | Select tools by task and permissions. Reuse verification results only while the proposal, baseline, project, catalogue and rule revisions match. | An engineering task omits unrelated commercial tools. Direct, script and delegated calls enforce the same rights. Repeated checks on an unchanged proposal reuse one evaluation. A changed dependency forces a fresh check. | done |
| AI-7 | Find comparable assemblies by role, topology and compatible parameters. Offer a reference with differences and unmatched bindings. Reuse GEN-5 capture and GEN-12 import as available. | Adding a sensor like the existing ones on sheet 104 offers the correct reference, preserves the original and reports an unassigned channel. A visually similar incompatible device is excluded. | done |
| AI-8 | Bring the model-facing slice of GEN-11 forward. Wrap GEN-2/3 plant and table operations with typed inputs, a base revision, stable IDs, source references and one proposal. | H01 can be created, inspected and changed through the same operations as the UI. Conventional and bus variants match the GEN-3 results, including missing values. A conflicting stale edit returns the affected fields. Discard restores the model. | done |
| AI-9 | Call GEN-7 and later GEN-8/9. Compare expected functions, assignments, required and forbidden links, labels and layout against the resulting model. Use typed rule and object identities for finding differences. Limit repair to the authorised scope and stop on repeated failure without progress. | Swapped destinations with unchanged counts, an extra link, a lost label, an unavailable required check and a new violation replacing an old one on a different object all block automatic acceptance. A valid change passes after reopening. Regeneration preserves a moved terminal, reports conflicts and yields zero edits on an unchanged rerun. | done |
| AI-10 | Extend the existing benchmark with reviewed reference outcomes, deliberately faulty variants and a fixed comparison protocol. Include GEN-11 capture from a plant list and data sheet when available. | Offline fixtures cover every preceding failure and a valid counterpart. Zero faulty cases are automatically accepted. Report false blocks, unnecessary questions, verified completions, rounds, tool errors, cached and uncached tokens, latency and cost per verified completion. Compare repeated runs on the same fixtures and model. | active |

## Implementation and acceptance

- The read-only engineering_comparable tool checks role, article, signal, pins and required neighbours on one
  sheet. It reports additional pins, unconnected pins and bindings the new device needs. It does not infer a
  missing signal from the picture. On sheet 104 the sensor query returns real sensor placements, the local
  endpoints, a sheet revision and the outstanding channel binding. Unnamed pins use `@<element id>` on that
  sheet. A changed revision requires a fresh lookup. Treat local neighbours as evidence for the assembly,
  and check cross-sheet destinations against the project graph before accepting.
- engineering_generate takes optional source-backed device expectations. A proposal records the requested parts
  and their fingerprints before drawing. Before acceptance it compares the current script, drawn elements, point
  assignments, symbols, labels, positions and specified destination sets. Unavailable connection checks and new
  rule/object pairs block acceptance. Three consecutive rounds with identical failures stop without auto-accept.
  A missing bus address, missing segment or a finding on a requested bus device or its segment also blocks
  acceptance. The gate ignores bus problems unrelated to the requested plants. Duplicate or contradictory
  endpoints fail before generation. A specified empty destination list requires an open boundary.
- Offline tests cover swapped endpoints, an extra connection, missing labels, channel and position mismatches,
  equal-count violations on different objects, a missing evaluator and an absent requested device. The benchmark
  records cached tokens separately and requires the capture and generation tools within the three-plant call budget.
  The three-plant PDF reference checks the exact change in plant codes. A fourth plant fails even when all
  requested sheets are correct. The reference is accepted, saved and reopened in a fresh workspace. A repeat produces no
  new parts or sheets. A wrong destination on the same drawing blocks acceptance. The reference supplies the
  rated power explicitly, so this offline test does not measure model extraction.
- The benchmark compares runs only when the provider model is known and uniform, task and reference criteria
  agree, and the fixture fingerprint matches. The fingerprint covers sample files, prompt, starting page,
  attachment and protocol version. Increase the protocol version in the benchmark when changing setup or
  checks. Historical reports without fingerprints remain readable and are excluded from paired totals.
  Faulty acceptances never count as verified completions.
- AI-10 awaits independent human review of the reference outcomes and repeated live provider trials on the
  same model and fixtures. Keep the review flag false until a reviewer has checked each reference.

## Notes

- Start AI-1 and the offline fixtures of AI-10 together. Follow with AI-2 and AI-3. Begin AI-4 and AI-8 when
  GEN-3 lands. The first milestone needs AI-1 through AI-4 and AI-8. AI-5 and AI-6 use the same fixtures to
  measure context savings without losing verified outcomes. AI-7 can proceed as typical coverage grows.
- For AI-9, prepare expected outcomes independently of the generator. Begin with the conventional H01 case,
  then add bus and regeneration cases as GEN-8 and GEN-9 land. Include a human-reviewed example where the
  device count and layout are correct but the topology is wrong. Distinguish an intentional open boundary
  from a missing required connection.
- Use the [testing guide](../guides/testing.md) and extend the existing team, typical and benchmark scenarios.
  The [saved benchmark](../benchmarks/2026-12-08_0953_b95cdf5.md) is a historical baseline. Compare only
  common tasks and report new cases separately. Run paid model benchmarks only on explicit request.
