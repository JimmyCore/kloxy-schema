# Kloxy documentation

**[All current work packages and stages](STATUS.md)** are indexed from [plans](plans/) on main.
The [schematic blueprint](reference/architecture.md#work-packages) maps ownership and dependencies.
Use [the archive](archive/) for completed plans.

| Question | Source |
|---|---|
| What remains before schematic release? | [Complete work packages](plans/schematic-completion.md#stages), [reference jobs](plans/schematic-completion.md#reference-jobs) and [release evidence](plans/schematic-completion.md#release-decision) |
| What should I implement? | [Implementation order](reference/architecture.md#integration-order) and [open code tasks](STATUS.md#implementation) |
| How do we deliver the first checked draft? | [DRAFT work packages](plans/checked-draft.md#stages), [parallel handoff](plans/checked-draft.md#handoff-for-parallel-work) and [exit criteria](plans/checked-draft.md#exit-criteria) |
| Where is the deferred external assistant integration described? | [MCP implementation and handoff](plans/mcp.md), [account boundary](reference/mcp-contract.md#account-boundary) and [security tests](reference/mcp-contract.md#acceptance-matrix) |
| How do we start with incomplete inputs? | [PLAN work packages](plans/preplanning.md) and [school pilot](plans/preplanning.md#school-and-heating-group-pilot) |
| How does the agent reason across plant functions and drawings? | [PLANT work packages](plans/plant-reasoning.md) and [context example](reference/plant-context.md#json-at-the-agent-boundary) |
| What still needs evidence? | [Automated verification](STATUS.md#automated-verification), [engineering inputs](STATUS.md#engineering-inputs) and [manual acceptance](STATUS.md#manual-acceptance) |
| Which trials need a provider or a reference computer? | [Live model evaluation](STATUS.md#live-model-evaluation) and [release measurements](STATUS.md#release-measurements) |
| How do client requirements reach workshop issue and commissioning? | [Engineering delivery and pilot criteria](plans/engineering-delivery.md) |
| When do we measure release performance? | [Final performance acceptance](plans/performance-acceptance.md) |
| How do we know the editor works end to end? | [Shared H01 acceptance scenario](reference/schematic-integration.md) |
| What do KXP, KXS and EWF own? | [Project membership](decisions/2026-12-10-project-like-a-solution.md), [KXS format](decisions/2026-12-10-kxs-schematic-format.md), [schema](reference/kxs.schema.json) and [EWF adapter](decisions/2026-12-11-ewf-is-an-adapter.md) |
| How are changes checked? | [Agent scripts](reference/agent-scripts.md), [rules](reference/fixed-rules.md) and [pipeline](reference/pipeline.md) |
| How do I reproduce a result? | [Test guide](guides/testing.md), [test data](guides/test-data.md) and [benchmark reports](benchmarks/) |
| What comes after schematics? | [Studio vision](reference/studio.md) and [deferred packages](plans/studio.md) |

## Maintaining documentation

Four kinds of knowledge, each with one place and one lifetime. Write in English.

| Kind | Question | Place | Lifetime |
|---|---|---|---|
| Log | What happened? | git history (commit messages) | written by every commit, never by hand |
| Decision | What holds, and why? | [`decisions/`](decisions/), one file per decision | fixed once accepted; replaced only by a newer decision |
| Plan | What are we building? | [`plans/`](plans/), one file per initiative | lives until done, then moves to [`archive/`](archive/) |
| Guide, reference | How do we work, how is it? | [`guides/`](guides/), [`reference/`](reference/), `CLAUDE.md` | maintained in place, never appended to |

[`STATUS.md`](STATUS.md) is generated from plan stages and the front matter of plans and decisions (`node kloxy/tools/docs.mjs
--write`). Never edit it by hand. `cargo xtask check` fails if it is out of date or if a rule below is broken.

Publish a new plan and its work package link on main before implementation starts. Regenerate the
status index in the same change. Keep local coordination notes free of requirements that exist nowhere
in the shared plans.

## Rules

1. **No logbooks.** No "Status 2026-12-05" sections, no appended progress notes. Measurements, findings and what a
   step did go into the commit message. A plan holds only goal, scope and a stage table with one line per stage.
2. **A decision is a new file**, never an edit of an old one. To change a decision, write a new one with
   `supersedes:` and set `superseded-by:` and `status: superseded` on the old one (the only allowed edit).
3. **Open questions are decisions with `status: open`**, not lists inside plans.
4. **Stage ids are global**: `<PLAN>-<stage>`, e.g. `ENG-E5`, `TEST-T4`. The prefix is the plan's `id`.
5. **One owner per plan.** A session writes only to its own plan (the one whose `branch:` it works on) and creates new
   decision files. Shared files (`CLAUDE.md`, guides) change only in small, separate commits.
6. **When a plan is done**, set `status: done` and `git mv` it to `archive/` in the merge to `main`.
7. **Code comments never point here.** No plan names, stage ids, rule numbers or dates in comments.
8. **The archive is history.** Agents do not read it unless a plan or decision links to it. Archived files keep their
   original language.

## Front matter

Plan (`plans/<name>.md`):

```yaml
---
id: ENG            # stage prefix, unique
title: kloxy engine
status: active     # active (someone works on it) | ready (next, nobody on it) | idea | done
branch: e5-format  # branch working on it, if any
---
```

Then `## Goal`, `## Stages` with a table `| Id | Stage | Done when | Status |` and optional notes.
Give each open stage a short plain-text action title. Put dependencies and evidence in **Done when**.
Use `open`, `active` or `unclear` with one tag, for example `open (code)`. Split mixed work into
separate rows so a pending pilot never reopens completed development.

| Tag | Remaining work |
|---|---|
| `code` | Product code, instrumentation or missing test automation |
| `check` | Run existing automated checks and compare results |
| `data` | Supply approved engineering inputs, sources or reference data |
| `review` | Obtain human review, field checks or external acceptance |
| `live` | Run authorised model comparisons |
| `hardware` | Measure a release on the agreed hardware |

Use `done` or `dropped` to close a row. Use `idea` for optional stages. Unrecognised or missing
tags on pending work appear under **Unclassified work**. Remove the branch and set the plan to
`ready` when work is unassigned. The index is regenerated from these rows.

Decision (`decisions/YYYY-MM-DD-<slug>.md`, date of the decision):

```yaml
---
title: One engine, two storage formats
status: accepted   # accepted | open | superseded | rejected
supersedes: 2026-11-17-catalog.md       # optional
superseded-by: 2026-12-02-own-symbols.md # required when superseded
---
```

Then `## Context`, `## Decision` (or `## Options` and `## Recommendation` while open) and `## Consequences`.
Keep it under a screen.

Archive (`archive/*.md`) starts with `status: archived` and a one-line English `summary:`.
