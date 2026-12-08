---
id: ARCH
title: Clean layers and small modules
status: active
branch: arch-1
---

## Goal

A codebase that a new developer (or agent) can find their way in and extend without fear: one code folder, `kx`
crate names, layers that only depend downward, crates cut by responsibility, modules by domain with a small public
interface, and clean code applied with judgement. The layer direction is enforced by a test.

Target layers (top to bottom), building on the engine's target in [plans/engine.md](engine.md):

| Layer | Crates | Job |
|---|---|---|
| App | `kxdesk` (program `kloxy.exe`), `desktop/src` | Tauri shell and React UI, translation only |
| Core | `kxcore` | workspace, command registry, tool state machines; no rendering, lists or AI runtime of its own |
| Features | `kxrender`, `kxdocs`, `kxagents`, `kxplant` | draw list and PDF/SVG/DXF; lists, articles, revisions; AI runtime; plant, structure and PLC drawing |
| Domain | `kxsdk` | domain interface and logic: rules, connect, typicals, company standard, agent tools |
| Format | `kxewf` (later `kxstore` beside it) | EWF read/write, session, transactions, deltas |
| Model | `kxmodel` | typed model, stable ids, operations |
| Leaf | `kxplc`, `kxcatalog`, `kxai`, `kxscript` | PLC data, catalog, LLM access, scripts |

Code rules (see [clean code by judgement](../decisions/2026-12-08-clean-code-by-judgement.md)):

- One responsibility per module and per function; names say what they mean. No fixed line limits: a file is split
  when it mixes concerns.
- A crate is a set of folders by domain; each folder exposes a small API in `mod.rs`, the rest is private.
- No object that holds everything: state is split by responsibility (document, selection, tool, AI, settings).
- Dependencies point down only; the allowed edges are a table in a test.

Today: 92 Rust and 22 TypeScript source files over 400 lines (27 and 5 over 800), the biggest 1781 lines;
`kxsdk` is 65 files of which 61 are flat in `src/`; `kxcore` (44k lines) depends on every other crate.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| ARCH-1 | Rename: `macschema-rs/` â†’ `kloxy/` (junction `kloxy-rs` removed), crates to `kxâ€¦` per [kx names](../decisions/2026-12-08-kx-names-one-folder.md), all paths in scripts, ratchets, `CLAUDE.md`, docs and tests | no `macschema-rs`, `kloxy-rs` or `msâ€¦` crate name outside `docs/archive/`; deep check green; running branches merged first and every session branched off again | active |
| ARCH-2 | Guard rail: a test for layer direction (allowed crate edges as a table, read from `cargo metadata`) | the test runs in the check and fails on an upward edge | open |
| ARCH-3 | `kxsdk` by domain: folders for wiring, symbols and library, principle schematic, PLC, forms and standard, agent tools, rules; each with a small API | no flat module list in `src/` | open |
| ARCH-4 | Cut `kxcore`: `kxrender`, `kxdocs`, `kxagents`, `kxplant` out of the core; `kxcore` keeps workspace and registry | layer test passes with the new edges; core under 15k lines | open |
| ARCH-5 | Split the workspace into parts by responsibility | no field of the workspace is used by more than one feature area without an accessor | open |
| ARCH-6 | Mixed files: split files that mix concerns by responsibility, largest and most mixed first | each module has one responsibility; none of today's files over 800 lines is left unsplit without a reason | open |
| ARCH-7 | Frontend by feature: `desktop/src` with the same rules (`Chat.tsx`, `controller.ts`, catalog panels, symbol explorer) | folders by feature with small entry modules | open |

## Notes

- ARCH-1 waits for the running branches (engine, tests, CI gate) and runs in one step; the paths to update are
  listed in the decision. Data folder, keychain and sidecar files keep their `schemagpt` names.
- The crate cut of ENG-E6 moves here (ARCH-4); ENG-E6 keeps speed (incremental derived data, parallel readers).
- Each stage is a refactoring without new behaviour: tests stay green at every commit, and no stage changes the
  EWF bytes (corpus tests).
- The program is already called `kloxy.exe` ([program name](../decisions/2026-12-08-program-named-kloxy.md)).
