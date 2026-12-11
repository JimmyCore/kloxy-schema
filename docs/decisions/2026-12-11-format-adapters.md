---
title: Foreign formats as adapters behind one interface, one crate each
status: superseded
superseded-by: 2026-12-11-format-adapters-ewf-first.md
---

## Context

kloxy is the working format and EWF an adapter ([EWF is an adapter](2026-12-11-ewf-is-an-adapter.md)). More formats
will follow: DXF/DWG, AutomationML, IFC, later imports from other CAE tools. Today several feature crates
(`kxrender`, `kxdocs`, `kxplant`, `kxsdk`) still depend on `kxewf`, and the EWF conversion sits in `kxsdk::convert`,
so a second format would leak into the domain the same way.

## Options

1. **One adapter interface:** read a file into a kloxy project with a report of what was estimated; write a project
   with a list of what the format cannot keep; a list of what the format can hold. One crate per format in the format
   layer. Only the app and the adapter registry know the format crates; a ratchet counts other dependencies on them
   and must reach zero.
2. Keep converting format by format where it is needed.

## Recommendation

Option 1. A new format is then one crate and one registration; the domain, the checks and the UI never change for it.

## Consequences

`kxsdk::convert` moves into the EWF adapter; ADP-7 also removes the dependencies of the feature crates on `kxewf`.
