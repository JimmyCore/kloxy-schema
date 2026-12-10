---
status: archived
summary: Clean layers and small modules (ARCH): kloxy/ with kx crates, layer test, kxsdk by domain, crates cut out of the core, workspace parts with the field test kern::teile, mixed files and frontend split by responsibility; done.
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
| Format and data | `kxewf` (later `kxstore` beside it), `kxplc` | EWF read/write, session, transactions, deltas; PLC data |
| Base | `kxmodel`, `kxcatalog`, `kxai`, `kxscript` | typed model, stable ids, operations; catalog; LLM access; scripts |

Code rules (see [clean code by judgement](../decisions/2026-12-08-clean-code-by-judgement.md)):

- One responsibility per module and per function; names say what they mean. No fixed line limits: a file is split
  when it mixes concerns.
- A crate is a set of folders by domain; each folder exposes a small API in `mod.rs`, the rest is private.
- No object that holds everything: state is split by responsibility (document, selection, tool, AI, settings).
- Domain features live in feature crates and work on the session and paths, not on the workspace. Per feature the
  core keeps only the wiring: take the command, call the feature, book the result for undo and display. Success is
  measured by these boundaries, not by line counts.
- Dependencies point down only; the allowed edges are a table in a test.

Today: `kxcore` holds most domain features as `impl Workspace` blocks and depends on every other crate, so a
feature cannot be tested or used from the SDK without the whole core.

## Stages

| Id | Stage | Done when | Status |
|---|---|---|---|
| ARCH-1 | Rename: `macschema-rs/` → `kloxy/` (junction `kloxy-rs` removed), crates to `kx…` per [kx names](../decisions/2026-12-08-kx-names-one-folder.md), all paths in scripts, ratchets, `CLAUDE.md`, docs and tests | no `macschema-rs`, `kloxy-rs` or `ms…` crate name outside `docs/archive/`; deep check green; running branches merged first and every session branched off again | done |
| ARCH-2 | Guard rail: a test for layer direction (allowed crate edges as a table, read from `cargo metadata`) | the test runs in the check and fails on an upward edge | done |
| ARCH-3 | `kxsdk` by domain: folders for wiring, symbols and library, principle schematic, PLC, forms and standard, agent tools, rules; each with a small API | no flat module list in `src/` | done |
| ARCH-4a | `kxagents` out of the core: agents, tasks, modes and cards, cost ledger, providers, voice settings; the core keeps the agent loop and the tools on the workspace | `kxagents` has no dependency on `kxcore`; layer test passes | done |
| ARCH-4b | `kxdocs` out of the core: lists, articles, revisions, versions, terms, cabinet, output on the session instead of the workspace | the docs logic takes a session and paths, the core only wires commands | done |
| ARCH-4c | `kxplant` out of the core: plant, structure, principle and PLC drawing | as ARCH-4b for plant and PLC | done |
| ARCH-4d | `kxrender` out of the core: draw list, overlays, PDF/SVG/DXF output | the core hands a session to the renderer | done |
| ARCH-5 | Split the workspace into parts by responsibility | no field of the workspace is used by more than one feature area without an accessor | done |
| ARCH-6 | Mixed files: split files that mix concerns by responsibility, largest and most mixed first | each module has one responsibility; files that mix concerns are split by responsibility, not by size | done |
| ARCH-7 | Frontend by feature: `desktop/src` with the same rules (`Chat.tsx`, `controller.ts`, catalog panels, symbol explorer) | folders by feature with small entry modules | done |

## Notes

- ARCH-1 waits for the running branches (engine, tests, CI gate) and runs in one step; the paths to update are
  listed in the decision. Data folder, keychain and sidecar files keep their `schemagpt` names.
- The crate cut of ENG-E6 moves here (ARCH-4); ENG-E6 keeps speed (incremental derived data, parallel readers).
- ARCH-4b leaves in the core what is only wiring: the terminal and cable commands (`terms`, the logic is in
  `kxewf::session`), macros (company folder and saving the selection) and the AI path guard. PDF/DXF output moves
  with ARCH-4d.
- ARCH-4c leaves in the core what is only wiring: the commands (arguments, undo step, sidecar save, answers), the
  context menu and the inspector of the selection, the tool states (typical, pipe, PLC placing), the follow-up
  worker and the company page templates. `kxplant` takes the session, the sidecar data, the catalogs and the company
  folder as arguments.
- The EWF renderer (draw list, PDF/SVG/DXF writers in `kxewf`) stays in the format layer: `kxewf` itself and `kxsdk`
  need it (text widths, symbol geometry, previews when saving). `kxrender` takes what the core holds of rendering:
  the picture of a page for the UI, its encoding, and PDF/DXF output with links.
- Each stage is a refactoring without new behaviour: tests stay green at every commit, and no stage changes the
  EWF bytes (corpus tests).
- The program is already called `kloxy.exe` ([program name](../decisions/2026-12-08-program-named-kloxy.md)).
- ARCH-5: the open AI proposal and its guards are part of the document (`workspace::ProposalSlot`), rolling back a
  failed step is document-side (`Document::rollback`), and the methods that need only the document live on
  `Document`. What stays on `Workspace` is wiring: commands that answer with the view's flags, selection and tool.
  The test `kxcore` `kern::teile` keeps the fields of view, tool and AI inside their own area.
- ARCH-5 follows [the document part visible in the core](../decisions/2026-12-09-document-part-visible-in-core.md); ARCH-7 splits large components
  [logic first](../decisions/2026-12-09-frontend-logic-before-components.md); comments of the public interfaces
  follow [English public docs first](../decisions/2026-12-09-english-public-docs-first.md).
