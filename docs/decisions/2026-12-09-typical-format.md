---
title: Format of a typical
status: superseded
superseded-by: 2026-12-10-typicals-are-drawings-bound-to-catalog-fields.md
---

## Context

A typical turns one aggregate (or plant, or cabinet part) of the engineering model into drawn objects. Today there
are four kinds, each with its own format: kits under the rails (Rust constants), field feeders (library devices),
electrical typicals for `build_typicals` (JSON with parts), principle typicals (Rust functions) and unit chains
(code). Companies must be able to make their own without a developer, and the generator must stay deterministic.

## Options

- **Code (TypeScript scripts in `kxscript`):** everything is possible, but every company needs a programmer, results
  are hard to check, and a typical cannot be edited by drawing.
- **Declarative data built in a form:** parts, slots and conditions in JSON, edited in a dialog. Checkable, but far
  from how electricians think, and every circuit idea needs a new field in the format.
- **Captured drawing with bindings:** the typical is a drawn group (as a macro is today) plus data: placeholders bound
  to model fields (`{aks}`, `{name}`, `{power_kw}`, `{channel}`), parts that appear only for a parameter value
  (`drive = fu`, `connection = modbus`), connection points to rails, I/O channel, terminal line and bus in and out,
  and the aggregate type and variant it serves.

## Recommendation

Captured drawing with bindings as the one format; the built-in kits, field feeders, typicals and chains move into it.
A script hook per typical is allowed for the rare case data cannot express (sizing tables, computed counts), runs in
`kxscript` with limits and must be deterministic.

## Consequences

- "Als Baustein speichern" on a selection is the main way a company builds its library.
- A typical has a version; projects record which version drew which object, so a newer typical can be offered as a
  change.
- Typicals are company master data behind the repository ports.
