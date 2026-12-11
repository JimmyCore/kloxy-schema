---
title: Files from outside are untrusted: safe readers, limits, foreign native code out of process
status: open
---

## Context

kloxy reads files it did not write: EWF projects of customers, DXF, STEP shapes of manufacturers, IFC models,
product lists, extensions of companies. A broken or crafted file must not crash the app, hang it, or run code.

## Options

1. **Rules for every reader:** readers in safe Rust without `unsafe`; limits on size, depth, element count and time;
   fuzz tests in the check for every reader; a reader returns an error, never a panic; foreign native libraries (a
   CAD kernel for STEP, for example) only in a separate process with no rights but its input and output;
   extensions and scripts in their sandbox (no files, no network unless granted).
2. Handle problems as they come.

## Recommendation

Option 1, with fuzzing starting at the EWF and kloxy readers.

## Consequences

Each adapter crate carries its limits and fuzz targets; the check runs them briefly, the verification longer.
