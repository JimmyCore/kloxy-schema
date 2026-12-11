---
title: kloxy is the working format, EWF is an adapter that reads and writes MacSchema projects
status: accepted
supersedes: 2026-12-10-workspace-over-either-store.md
---

## Context

The workspace holds either an EWF session or a kloxy project, so every command is built and tested twice. Most
commands now run through the shared operations and `Document` on both stores. The user wants kloxy as the main format;
a schematic must stay editable in MacSchema at any time. MacSchema has simple template pages and no macros.

No open standard holds a whole schematic (drawing and logic): EPLAN, WSCAD and MacSchema each keep their own project
format. Standards cover parts: AutomationML (IEC 62714) for engineering and PLC data, DXF/DWG and PDF for drawings,
ECLASS/ETIM/BMEcat for articles, IFC for buildings, IEC 81346/61355/60617/61082 for designations, documents, symbols
and presentation.

## Decision

- **The app works on the kloxy model only.** Opening an `.ewf` converts it; saving writes the kloxy project and writes
  the `.ewf` back, sheet by sheet: a sheet nothing changed keeps its bytes.
- **Edits made in MacSchema are read again** on the next opening; what only kloxy keeps (attributes, plant model,
  typicals) stays with the elements it belongs to. What EWF cannot keep is listed when writing it.
- **The company library is kept in the kloxy format:** sheet templates, macros, own nets, typicals. Old `.ewd` files
  are read. Sheet templates can be exported as MacSchema template pages; macros need no export.
- **kloxy stays its own format** (built for history, undo and the AI). Standards enter as adapters next to EWF:
  AutomationML for PLC and device data, IFC for the building; designations follow IEC 81346.

## Consequences

- A feature is built once, on the model. The EWF session leaves `kxcore`; `kxewf` reads and writes the format.
- Commands that still need EWF are rebuilt on the model only, not twice.
- Copying between an EWF and a kloxy schematic and ids renewed by EWF undo stop being questions: both are kloxy in the
  app.
