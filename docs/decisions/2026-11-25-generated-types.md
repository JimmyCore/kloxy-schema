---
title: Generate TypeScript types from Rust
status: accepted
---

## Decision
Types shared by core and UI are generated from Rust (tauri-specta, fallback ts-rs), not written twice.

## Consequences
Not done for the IPC layer yet. AI tool schemas and `docs/reference/kloxy.d.ts` are already generated.
