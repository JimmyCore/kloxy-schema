---
title: One state owner: the core thread
status: accepted
---

## Context
Agents, helpers, voice, undo and saving all touch the same document. Two sources of truth (core and browser) would be
the largest source of bugs.

## Decision
The core thread owns all state (actor). Tauri commands send messages and wait for the answer. The frontend holds
copies only.

## Consequences
No shared mutable state across threads. Work that needs parallelism runs on read-only copies.
