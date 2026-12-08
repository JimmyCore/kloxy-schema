---
title: The engine is written in Rust
status: accepted
---

## Context
The core was already Rust; the question was whether to write the engine in Python.

## Decision
Rust. The compiler catches what AI-written code gets wrong, it is fast enough for large schematics, and it ships as
one binary.
