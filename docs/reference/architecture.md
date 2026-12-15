# Architecture

Crates in `kloxy/` and how they depend on each other. Dependencies point down only; a crate never knows the
layers above it. Decisions behind this: [Tauri UI](../decisions/2026-11-25-tauri-ui.md),
[core thread owns state](../decisions/2026-11-25-core-thread-owns-state.md),
[one engine, two formats](../decisions/2026-12-04-one-engine-two-formats.md),
[model rules](../decisions/2026-12-04-model-rules.md). Where this is going: [archive/engine.md](../archive/engine.md) and [plans/tempo.md](../plans/tempo.md).

## Layers

| Layer | Crate | Job | Depends on |
|---|---|---|---|
| App | `desktop/` (`kxdesk`) | Tauri shell and React UI; draws sheets from the core's draw list | `kxcore`, `kxagents`, `kxdocs`, `kxplant`, `kxsdk`, `kxewf`, `kxplc`, `kxmodel` |
| Core | `kxcore` | workspace without UI: document, undo, tools as state machines, command registry, the agent loop and the tools it runs | all crates below |
| Features | `kxadapter` | foreign project formats behind one interface (read into a kloxy project with what was estimated, write with what the format cannot keep); the registry finds the adapter of a file; EWF is the first adapter | `kxsdk`, `kxewf`, `kxkxp`, `kxmodel` |
| Features | `kxagents` | AI agents without the workspace: agents and their store, tasks and their files, modes and cards, cost ledger, providers, voice settings | `kxsdk`, `kxcatalog`, `kxai` |
| Features | `kxdocs` | project documents without the workspace: lists, articles, revisions, versions, terms, cabinet, project data | `kxewf`, `kxmodel`, `kxproject`, `kxsdk`, `kxcatalog` |
| Features | `kxplant` | plant, structure, principle schematic and PLC drawing on a session: structure checks, reconciliation, unit chains, project lists, PLC overview, plugging and follow-up, EWF card pages | `kxsdk`, `kxewf`, `kxplc`, `kxcatalog`, `kxmodel` |
| Features | `kxrender` | the picture of a page for the UI (draw list with list pages, encoding) and PDF/DXF output with links, from a session | `kxewf`, `kxmodel` |
| Domain | `kxsdk` | domain logic without UI: layout, routing, field feeders, typicals, company standard, rules, agent tools | `kxewf`, `kxmodel`, `kxcatalog`, `kxplc` |
| Format and data | `kxewf` | EWF read and write (byte-exact), `Session` (editing, transactions, deltas), nets, cross references, lists | `kxmodel`, `kxprint` |
| Format and data | `kxplc` | PLC hardware data: modules, terminals, channels, station layout | `kxmodel` |
| Format and data | `kxproject` | the whole project beside its schematics: building structure, parties, plants, cabinets, offers, orders, documents, company attributes; references by id, operations, invariants; the field catalog every list, form and filter reads | `kxmodel` |
| Output | `kxprint` | output files of a draw list: PDF with links, DXF, SVG, PNG | `kxmodel` |
| Base | `kxmodel` | typed model of a schematic: sheets, devices and placements, conductors and nets, stable ids, operations, index, grid | nothing |
| Base | `kxcatalog` | company catalog: aggregate types, data point templates, products, article master | nothing |
| Base | `kxai` | provider-neutral LLM access, credentials, voice | nothing |
| Base | `kxscript` | TypeScript scripts for the AI in QuickJS, with limits | nothing |
| Test | `kxtest` | shared test helper (dev-dependency only) | nothing |

## Rules

- A crate depends only on crates in a lower layer, never on one in its own layer. `cargo xtask check` enforces this
  from `cargo metadata` (`kloxy/xtask/src/layers.rs`); a new crate gets a layer there first.
- One state owner: the core thread. The UI holds copies and sends commands; parallel work runs on read-only copies.
- Only the core and the app know `kxadapter`; a ratchet counts the crates that depend on `kxewf`
  (`kxewf/tests/it/architektur/dependants.rs`) and it may only fall. Today the core, `kxsdk`, `kxdocs` and `kxplant`
  still use the EWF symbol files and sheet documents of `kxewf`; the app does not.
- Domain logic reads the typed model, never raw EWF lines; EWF terms stay in `kxewf` (ratchet in
  `kxewf/tests/raw_access.rs`).
- Every change is a transaction with operations; rules are checked in one place for mouse and AI.
- Menu command, AI tool and script call the same function through one registry.
