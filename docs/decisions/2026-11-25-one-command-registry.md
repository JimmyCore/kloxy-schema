---
title: One command registry
status: accepted
---

## Decision
Every function is a command in the core registry (id, name, shortcut, alias, arguments, availability). Ribbon,
context menu, command palette, command line, keys and AI call the same commands. Where a command appears is up to the
frontend.

## Consequences
Menu command, agent tool and typical call the same code. A test compares the registry with `registry.ts`.
