---
title: kloxy keeps its own symbol definitions; foreign symbol files are read by their adapter
status: accepted
---

## Context

A kloxy project keeps the symbols it uses, but a library symbol is still an EWF symbol file, read by `kxsdk`
([kloxy in the app](2026-12-10-kloxy-in-the-app.md): "no neutral symbol format until kloxy draws symbols EWF cannot").
With kloxy as the working format, other formats to import and 3D views of devices, the symbol is part of the core.

## Options

1. **Own symbol definitions now:** a typed definition (drawing, pins with names and places, fields, role, family,
   slots for contacts) in the model; the company library is kept in it; EWF symbol files are read and written by
   the EWF adapter.
2. Wait until a symbol needs something EWF cannot draw.

## Recommendation

Option 1, together with the company library in the kloxy format (ADP-5). It supersedes the symbol part of the
decision [kloxy in the app](2026-12-10-kloxy-in-the-app.md) once accepted.

## Consequences

The symbol editor writes kloxy definitions; an import from another tool maps its symbols to them; the symbol of a 3D
device view hangs off the same definition.
