# Architecture

Crates in `macschema-rs/` and how they depend on each other. Dependencies point down only; a crate never knows the
layers above it. Decisions behind this: [Tauri UI](../decisions/2026-11-25-tauri-ui.md),
[core thread owns state](../decisions/2026-11-25-core-thread-owns-state.md),
[one engine, two formats](../decisions/2026-12-04-one-engine-two-formats.md),
[model rules](../decisions/2026-12-04-model-rules.md). Where this is going: [plans/engine.md](../plans/engine.md).

## Layers

| Layer | Crate | Job | Depends on |
|---|---|---|---|
| App | `desktop/` (`msdesk`) | Tauri shell and React UI; draws sheets from the core's draw list | `mscore`, `msproject`, `msformat`, `msplc`, `kxmodel` |
| Core | `mscore` | workspace without UI: document, undo, tools as state machines, command registry, AI agents and their tool registry | all crates below |
| Domain | `msproject` | domain logic without UI: layout, routing, field feeders, typicals, company standard, rules, agent tools | `msformat`, `kxmodel`, `mscatalog`, `msplc` |
| Format | `msformat` | EWF read and write (byte-exact), `Session` (editing, transactions, deltas), nets, cross references, lists, PDF/DXF/SVG | `kxmodel` |
| Model | `kxmodel` | typed model of a schematic: sheets, devices and placements, conductors and nets, stable ids, operations, index, grid | nothing |
| Leaf | `msplc` | PLC hardware data: modules, terminals, channels, station layout | `kxmodel` |
| Leaf | `mscatalog` | company catalog: aggregate types, data point templates, products, article master | nothing |
| Leaf | `msai` | provider-neutral LLM access, credentials, voice | nothing |
| Leaf | `kxscript` | TypeScript scripts for the AI in QuickJS, with limits | nothing |
| Test | `kxtest` | shared test helper (dev-dependency only) | nothing |

## Rules

- One state owner: the core thread. The UI holds copies and sends commands; parallel work runs on read-only copies.
- Domain logic reads the typed model, never raw EWF lines; EWF terms stay in `msformat` (ratchet in
  `msformat/tests/raw_access.rs`).
- Every change is a transaction with operations; rules are checked in one place for mouse and AI.
- Menu command, AI tool and script call the same function through one registry.
