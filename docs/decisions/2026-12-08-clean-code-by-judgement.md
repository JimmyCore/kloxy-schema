---
title: Clean code by judgement, no fixed size limits
status: accepted
---

## Context
The user wants clean architecture and clean code: «eine Datei mit 22 000 Zeilen ist schlicht zu lang und überhaupt
nicht wartbar». Today 92 Rust and 22 TypeScript source files exceed 400 lines, the longest has 1781; whole crates
are flat lists of modules. Fixed limits (400 lines per file, 50 per function, enforced by ratchets) were proposed.

## Decision
No fixed numbers. Clean code principles are applied with judgement: a module has one responsibility and a small
public interface, functions do one thing, names say what they mean, and a file is split when it mixes concerns, not
when it crosses a line count. Only the layer direction is enforced by a test.

## Consequences
Long files are split by responsibility when they are worked on, largest and most mixed first. A split that only
moves code into `part2.rs` is not a split.
