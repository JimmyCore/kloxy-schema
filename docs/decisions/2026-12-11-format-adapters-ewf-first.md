---
title: Foreign formats as adapters behind one interface; EWF is the only one for now
status: accepted
supersedes: 2026-12-11-format-adapters.md
---

## Context

The open decision [format adapters](2026-12-11-format-adapters.md) proposed one adapter interface and one crate per
foreign format. The user wants EWF and kloxy finished cleanly first and no other format now, but the software built
so that another format can be connected or converted easily.

## Decision

- One adapter interface: read a file into a kloxy project with a report of what was estimated, write a project with a
  list of what the format cannot keep, a list of what the format can hold.
- EWF is the first and, for now, only adapter: its own crate; the conversion leaves `kxsdk`.
- Only the app and the adapter registry know format crates; a ratchet counts other dependencies on them and must
  reach zero.
- No other format is built until the user asks for it.

## Consequences

A later format is one crate and one registration. The interface is shaped by EWF alone, so it is checked against a
second format when one comes, not before.
