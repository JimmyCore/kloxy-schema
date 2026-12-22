# Kloxy Schema

[Complete scope](plans/checked-draft.md#what-counts-as-complete) · [What is open?](STATUS.md) · [What works?](plans/checked-draft.md#current-capabilities) · [What was tested?](benchmarks/2026-12-22_schema.md)

**Next milestone** · Generate both H01 drawings from an authored job. Start with
[the two input cases](guides/schema-delivery.md#first-project). Keep the partial brief
open and use the reviewed variant to verify the real pump feedback.

| I want to… | Start here |
|---|---|
| Pick up work | [Six steps and one acceptance stage](plans/checked-draft.md#next-iteration) · [Checks by task](guides/schema-delivery.md) |
| Understand the data model | [Architecture](reference/architecture.md) · [Plant context](reference/plant-context.md) · [KXS](reference/kxs.schema.json) · [EWF](reference/ewf-format.md) |
| Run a script | [CLI commands](reference/engineering-sdk.md) · [Handover without scripts](reference/engineering-sdk.md#script-independent-handover) · [Editor scripts](reference/agent-scripts.md) |
| Extend the SDK | [Contract and planned API](reference/sdk-contract.md) · [Studio](reference/studio.md) |
| Check a drawing | [Swiss cases and sources](reference/schema-norms.md) · [Integration cases](reference/schematic-integration.md) |
| Run checks | [Testing](guides/testing.md) · [Test data](guides/test-data.md) · [Measurement reports](benchmarks/) |
| Assess a release | [27 criteria](plans/checked-draft.md#release-table) · [Evidence and scoring](reference/schema-verification.md) |

## Updating the plan

One engineer covers both columns. The [plan](plans/checked-draft.md#stages) holds the only
status rows. Keep IDs stable. For new work add a unique `SCHEMA-…` row with four fields
(`Id | Work | Done when | Status`), its dependencies and a testable outcome. Put long
implementation checks in the linked guide. Assign each new code ID to a step and each affected
[release area](plans/checked-draft.md#release-table). Keep evidence separate.

Use `open`, `active` or `unclear` with the section tag in parentheses, e.g. `active (code)`.
Tags are `code`, `data`, `check`, `review`, `live` and `hardware`. Use `done` after acceptance,
`dropped` for cancelled work and `idea` for [deferred work](plans/checked-draft.md#deferred).

Reconcile changes with `main`. From the repository root, regenerate and check the summary.

```sh
node kloxy/tools/docs.mjs --write
node kloxy/tools/docs.mjs
```

## Decisions and history

Keep [guides](guides/) and [references](reference/) current. Git records completed work and
earlier plans. Keep archived sources needed by [decisions](decisions/) or guides out of the work queue.
Archived files retain their original language and carry `status: archived` and a one-line English
`summary`. Keep dates and progress reports in Git. Code comments describe behaviour.

Record a decision in `decisions/YYYY-MM-DD-<slug>.md` with a title and status
(`open`, `accepted`, `superseded` or `rejected`). Include context, decision and consequences.
For open questions give options and a recommendation. To replace an accepted decision,
add a new one with `supersedes` and mark its predecessor with `superseded-by` and
`status: superseded`. Regenerate the summary after decision changes.
