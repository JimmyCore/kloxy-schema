---
id: ENG
title: kloxy engine
status: ready
---

## Goal

One engine, two storage formats (EWF and kloxy), one typed domain interface for the AI. Everything that draws (user,
AI, import) goes through the same operations. See the decisions
[one engine, two formats](../decisions/2026-12-04-one-engine-two-formats.md),
[model rules](../decisions/2026-12-04-model-rules.md) and
[AI interface and scripts](../decisions/2026-12-04-ai-sdk-and-scripts.md).

Target layers, top to bottom: UI, agents and scripts → domain interface (one command and tool registry) → operations
on the model (transactions, undo, proposal, stable ids, rules) → derived data (nets, cross references, lists, checks,
index) and stores (EWF, kloxy) → rendering (draw list, PDF, SVG, DXF).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| ENG-E0 | Foundation: git, `check.ps1`, `CLAUDE.md`, AI benchmark | every stage is a branch; baseline measured | done |
| ENG-E1 | Read the model: typed `kxmodel` per sheet; domain logic without raw EWF access | ratchet counts 0 raw accesses outside `msformat` | done |
| ENG-E2 | Operations and stable ids: transactions, undo as deltas, AI proposal as open transaction, rules in one place, conductors, devices and placements, grid index | undo, proposal and AI handles work on ids | done |
| ENG-E3 | Domain interface: tool and command registry, functions without coordinates (`connect`, place by path, typicals by role) | benchmark better than E0 in rounds and findings | done |
| ENG-E4 | Scripts: `kxscript` (QuickJS), `run_script`, generated type file, `open_page` | multi-step tasks in one round | done; benchmark run with task 9 open |
| ENG-E5 | Own format: `kxstore` with EWF and kloxy, choose on create, convert both ways, parity tests | same operations give the same model and picture in both formats | open (after DAY and ENG-E6) |
| ENG-E6 | Speed and crate cut: incremental derived data, parallel readers, `msrender` split, generated UI interface | performance budgets met | open |

## Parity tests

| Test | Claim |
|---|---|
| Corpus | reading and writing EWF unchanged gives the same bytes |
| Round trip | EWF → kloxy → EWF gives the same model |
| Parity | the same operations on an EWF and a kloxy project give the same model and draw list |
| Rules | every operation keeps the invariants, also for random sequences |
