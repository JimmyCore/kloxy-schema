---
title: Drawing tools are state machines in the core
status: accepted
---

## Decision
Tools live in the core. Input: pointer and keys in sheet coordinates, one packet per frame. Output: change and/or
overlay (preview, snap points, hint, cursor).

## Consequences
Routing, snapping, dragging wires along and auto-connect stay in Rust and are shared by mouse and AI.
