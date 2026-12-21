---
id: SDK
title: SDK for the built-in AI agents
status: archived
summary: Shared agent API, company definitions, script proposals, UI triggers and command recording.
---

## Goal

The built-in AI agents work on the same interface that the app uses: an interface in domain terms (sheet, path,
device, terminal, cable, article, symbol role, typical), never coordinates or EWF terms. Every change made through it is
a transaction, runs through the rules in one place, can be undone and can appear as a proposal. Nothing of it is offered
to customers or outside code for now ([SDK for the agents, none for customers](../decisions/2026-12-16-sdk-for-the-agents-not-for-customers.md)).

Target, top to bottom: clients (UI, built-in agents, their scripts) →
`kxsdk::api` (generated bindings for the agent scripts) → domain services → model and operations → ports
([master data](../archive/master-data.md), project stores).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| SDK-1 | Agent interface: `kxsdk::api` with domain types and functions, the rest of `kxsdk` private; a suite of example agent scripts that must keep running | `kloxy.d.ts` is generated only from `api`; the suite runs in the check | done |
| SDK-2 | The app as first client: UI commands, built-in agent tools and typicals call only `api` | a ratchet counts calls into `kxsdk` past `api` and reaches 0 | done |
| SDK-3 | Agents as declarations: instructions, tool subset, rights (read, draw, project-wide), typicals; built-in agents use the same format | a company agent defined in the company folder runs in the app without Rust code | done |
| SDK-4 | Automations: trigger (on command, on save, new sheet, before export) plus script; one transaction each, optionally as proposal | an automation in the company folder runs on its trigger and can be undone in one step | done |
| SDK-5 | Writing scripts: in any editor with the generated `kloxy.d.ts` placed next to a new extension, and the app reloads a script when its file changes; in the app an editor with completion from the same types, a trial run as a proposal, `console.log` output and errors with their line; an agent writes an automation from a sentence, runs it once as a proposal and saves it to the company folder after the user agrees; recording: the user starts a recording, works as usual, and the commands they ran become a script on the public interface with their typed arguments (free mouse drawing is recorded as coordinates and noted as such) | an automation written in VS Code and one written by the agent from a sentence both run on their trigger; a change to the file is live without a restart; a recorded sequence of commands replays to the same result | done |
| SDK-6 | Extensions per company: a package in the company folder with manifest (name, version, API version, rights) holding scripts, agents, automations, typicals, rules and symbols; switched on and off in the app; isolated (no file system or network unless granted) | a sample extension installs, runs, is refused a right it lacks, and is removed without leftovers | dropped |
| SDK-7 | Developer guide: reference generated from the registry, guide with examples, sample extension | a developer outside the team builds an automation from the guide alone | dropped |
| SDK-8 | Without a window: `kloxy run` (CLI) and an MCP server on the same `api` | a script and an external agent change a project without the app open; same result as in the app | dropped |

## Notes

- Builds on [ARCH](../archive/architecture.md): ARCH-3 (`kxsdk` by domain) before SDK-1, ARCH-4 (`kxagents` out of the core)
  before SDK-3.
- For most planners the agent is the way to automations; the editor in the app is for reading and small changes,
  the external editor for those who program.
- Saved macros (a selection kept as `.ewd` in the company folder) become typicals without placeholders in the format
  of [GEN](../reference/plant-context.md#equipment-selection); old macros can still be inserted.
- Python bindings come after SDK-8 and are generated from the same registry, like the TypeScript types.
- Sharing extensions between companies (catalogue, signatures) is out of scope; see the decision.
