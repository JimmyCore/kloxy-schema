---
id: SDK
title: Public SDK for customer agents, automations and extensions
status: ready
---

## Goal

Customers build their own agents, automations and drawing functions on the same interface that kloxy itself uses.
The SDK is a product: a public, versioned interface in domain terms (sheet, path, device, terminal, cable, article,
symbol role, typical), never coordinates or EWF terms. The app is its first client: what the app can do, a customer
can do. Every change made through the SDK is a transaction, runs through the rules in one place, can be undone and can
appear as a proposal. See [public SDK, app first](../decisions/2026-12-08-public-sdk-app-first.md).

Target, top to bottom: clients (UI, built-in agents, customer agents, scripts, automations, later CLI and MCP) →
`kxsdk::api` (public, versioned, generated bindings) → domain services → model and operations → ports
([master data](master-data.md), project stores).

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| SDK-1 | Public interface: `kxsdk::api` with domain types and functions, the rest of `kxsdk` private; API version; compatibility suite of example scripts that must keep running | `kloxy.d.ts` is generated only from `api`; the suite runs in the check; a breaking change fails it unless the major version moves | open |
| SDK-2 | The app as first client: UI commands, built-in agent tools and typicals call only `api` | a ratchet counts calls into `kxsdk` past `api` and reaches 0 | open |
| SDK-3 | Agents as declarations: instructions, tool subset, rights (read, draw, project-wide), typicals; built-in agents use the same format | a company agent defined in the company folder runs in the app without Rust code | open |
| SDK-4 | Automations: trigger (on command, on save, new sheet, before export) plus script; one transaction each, optionally as proposal | an automation in the company folder runs on its trigger and can be undone in one step | open |
| SDK-5 | Writing scripts: in any editor with the generated `kloxy.d.ts` placed next to a new extension, and the app reloads a script when its file changes; in the app an editor with completion from the same types, a trial run as a proposal, `console.log` output and errors with their line; an agent writes an automation from a sentence, runs it once as a proposal and saves it to the company folder after the user agrees; recording: the user starts a recording, works as usual, and the commands they ran become a script on the public interface with their typed arguments (free mouse drawing is recorded as coordinates and noted as such) | an automation written in VS Code and one written by the agent from a sentence both run on their trigger; a change to the file is live without a restart; a recorded sequence of commands replays to the same result | open |
| SDK-6 | Extensions per company: a package in the company folder with manifest (name, version, API version, rights) holding scripts, agents, automations, typicals, rules and symbols; switched on and off in the app; isolated (no file system or network unless granted) | a sample extension installs, runs, is refused a right it lacks, and is removed without leftovers | open |
| SDK-7 | Developer guide: reference generated from the registry, guide with examples, sample extension | a developer outside the team builds an automation from the guide alone | open |
| SDK-8 | Without a window: `kloxy run` (CLI) and an MCP server on the same `api` | a script and an external agent change a project without the app open; same result as in the app | open |

## Notes

- Builds on [ARCH](../archive/architecture.md): ARCH-3 (`kxsdk` by domain) before SDK-1, ARCH-4 (`kxagents` out of the core)
  before SDK-3.
- For most planners the agent is the way to automations; the editor in the app is for reading and small changes,
  the external editor for those who program.
- Saved macros (a selection kept as `.ewd` in the company folder) become typicals without placeholders in the format
  of [GEN](generation.md); old macros can still be inserted.
- Python bindings come after SDK-8 and are generated from the same registry, like the TypeScript types.
- Sharing extensions between companies (catalogue, signatures) is out of scope; see the decision.
