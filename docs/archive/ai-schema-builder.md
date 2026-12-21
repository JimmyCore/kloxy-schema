---
id: AGENT
title: Agent workspace and drawing to the company standard
status: archived
summary: Agent workspace and benchmarks. Drawing tasks continued under generation.
---

## Goal

Tasks persist and run side by side like in Claude Code; the AI decides what goes where, the company standard decides
how it looks. A schema plan is built by a builder and redrawn as a difference. Decided in
[AI agent workspace](../decisions/2026-11-26-ai-agent-workspace.md).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| AGENT-K1 | Tasks persist: several per agent, stored locally, task list in the AI column | a task survives restart and can be continued | done |
| AGENT-K2 | History and modes: collapsible steps, pinned plan, question and report cards, queue, Esc stops, four modes | modes switch with Shift+Tab | done |
| AGENT-K3 | Sub-tasks: `run_agent`, `wait_agents`, sub-tasks in the history and as own tasks | the lead delegates and waits | done |
| AGENT-K4 | Control center: task table at the bottom, waiting count, notifications, daily cost limit | many agents visible at once | done |
| AGENT-K5 | Parallel on sheets: snapshot per sheet, sheet reservation | two tasks on different sheets in parallel | dropped (agents change the model and the generator draws, see GEN-11 in [GEN](../reference/plant-context.md#equipment-selection)) |
| AGENT-Z0 | Company standard wired into tools and check gate | tools follow the standard | done |
| AGENT-Z1 | Commands as tools (`run_command`) with undo inside the proposal | tagger and standard use it | done |
| AGENT-Z2 | Electrical typicals: a group in one call (`build_typicals`) | heating group in one call | done |
| AGENT-Z3 | Sheet templates with paths: find free paths, wrap to a new sheet | the builder finds the next free path | dropped (continues as GEN-6 in [GEN](../reference/plant-context.md#equipment-selection), see [generation scope](../decisions/2026-12-09-generation-scope.md)) |
| AGENT-Z4 | Schema plan and builder: `make_schema_plan`, `build_schema`, second run draws only the difference | a prompt yields a plan and sheets | dropped (continues as GEN-7 and GEN-9 in [GEN](../reference/plant-context.md#equipment-selection), see [generation scope](../decisions/2026-12-09-generation-scope.md)) |
| AGENT-Z5 | Capture agent: plant list, data sheet PDF, principle diagram → schema plan | a list with three plants gives three plans | dropped (continues as GEN-11 in [GEN](../reference/plant-context.md#equipment-selection), see [generation scope](../decisions/2026-12-09-generation-scope.md)) |
| AGENT-Z6 | Evaluation: test prompts and builder tests on demand | report with hits, findings and cost per prompt | dropped (covered by the benchmark, new tasks are added there) |

## Notes

Details of the original concept: [archive/ki-agenten-konzept.md](../archive/ki-agenten-konzept.md).
