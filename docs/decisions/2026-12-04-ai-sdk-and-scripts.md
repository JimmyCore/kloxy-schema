---
title: The AI works through a typed interface and TypeScript scripts
status: accepted
---

## Context
With single tools and coordinates the AI needed many rounds and made geometry mistakes.

## Decision
Tools are generated from one Rust registry with typed arguments. Functions work without coordinates (connect by name,
place by path). Agents can run short TypeScript scripts against the same tools: QuickJS via `rquickjs`, types stripped
with oxc, isolated, with time, memory and call limits; a script is one transaction. Boa was rejected (slower, no
memory limit).

## Consequences
The type file `docs/reference/kloxy.d.ts` is generated and kept in sync by a test.
