# Kloxy documentation

**[Kloxy Schema work packages](plans/checked-draft.md)** is the single plan on `main`.
Choose one [implementation package](plans/checked-draft.md#implementation-packages) per agent.
Stages 1–6 group the remaining implementation by owner. Start the baseline work for
[stage 7](plans/checked-draft.md#acceptance-packages) in parallel. See [current capabilities](plans/checked-draft.md#current-capabilities)
and [27 release criteria](plans/checked-draft.md#release-table). From an older worktree use
`git show main:docs/plans/checked-draft.md`.

| Assignment | Responsibility |
|---|---|
| [Agent 1 · 1A–6A](plans/checked-draft.md#agent-1-closeout) | Typed SDK, CLI, isolation, tools, independent checks, render evidence, Windows tests and release report |
| [Agent 2 · 1B–6B](plans/checked-draft.md#agent-2-handoff) | Project jobs, engineering context, generation, catalogue, symbols, CH templates, editor and Studio bindings |

[Remaining counts](STATUS.md) are generated. The plan separates implementation from
[inputs](plans/checked-draft.md#engineering-inputs), [automated checks](plans/checked-draft.md#automated-verification),
[manual acceptance](plans/checked-draft.md#manual-acceptance), [model evaluation](plans/checked-draft.md#live-model-evaluation)
and [measurements](plans/checked-draft.md#release-measurements). Use the
[release criteria](plans/checked-draft.md#release-decision) for sign-off.
[Deferred work](plans/checked-draft.md#deferred) stays outside the current scope.

## Reference

| Question | Read |
|---|---|
| Which module owns a change? | [Blueprint](reference/architecture.md) and [Studio vision](reference/studio.md) |
| What can a coding agent run? | [Available CLI workflows](reference/engineering-sdk.md#available-workflows) and [full SDK acceptance](plans/checked-draft.md#coding-agent-workflow) |
| How do we hand over a project without scripts? | [Native KXP and KXS handover](reference/engineering-sdk.md#script-independent-handover) |
| What should the agent understand? | [Plant context and JSON](reference/plant-context.md), [agent scripts](reference/agent-scripts.md), [rules](reference/fixed-rules.md) and [pipeline](reference/pipeline.md) |
| How do we start without a customer? | [Test company, Swiss sources, control cases and five inputs](reference/schema-norms.md#company-test-standard) |
| Which inputs and outputs are shared? | [Reference jobs and acceptance scenarios](reference/schematic-integration.md) |
| Where are the file contracts? | [KXS schema](reference/kxs.schema.json) and [EWF adapter](decisions/2026-12-11-ewf-is-an-adapter.md) |
| How do I reproduce a result? | [Testing](guides/testing.md), [test data](guides/test-data.md) and [benchmark reports](benchmarks/) |
| What constrains external tools? | [Deferred MCP contract](reference/mcp-contract.md) |

## Maintaining the plan

Write in English. Keep one row per package in `## Stages` with four columns
`Id | Work | Done when | Status`. Keep existing IDs. For new schematic work use a unique
`SCHEMA-…` ID. The plan's `prefixes` field preserves IDs from earlier plans.
State dependencies and observable acceptance criteria in the row. Assign each new
implementation row to one package in its owner's section. Assign evidence to its
coordinator. Use the existing row status for tracking so packages never double the counts.

| Section | Pending tag |
|---|---|
| Agent 1 or Agent 2 | `code` |
| Engineering inputs | `data` |
| Automated verification | `check` |
| Manual acceptance | `review` |
| Live model evaluation | `live` |
| Release measurements | `hardware` |

Use `open (code)`, `active (code)` or `unclear (code)` with the appropriate tag.
Use `done` for accepted work, `dropped` for cancelled work and `idea` under Deferred.
Keep implementation and evidence in separate rows. Only update the rows you own.
When merging, reconcile the plan with `main` first. Run `node kloxy/tools/docs.mjs --write`
from the repository root to rebuild [STATUS.md](STATUS.md), then `node kloxy/tools/docs.mjs`
to check it. A redirect for a historical decision contains no package table.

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
