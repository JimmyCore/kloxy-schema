---
title: Where the project settings of an EWF header and the symbols embedded in a project live on kloxy
status: accepted
---

## Context

With the switch (ADP-7) an EWF project opens as its kloxy twin. Two functions still need the EWF session because the
kloxy project has no record for what they read:

- The project settings dialog (`project_settings_set`, `proj_settings`): norm, numbering kind of the tags (the header
  `bmk`), highest sheet number, options (snap, grid, ...) and hidden items. They are the header of `main.ewm`; a kloxy
  project keeps only the path rule, the tag profile and the pattern.
- "Import symbols from the project" (`ImportSource::Projekt`): it reads the symbol files embedded in the EWF documents.
  A kloxy project keeps typed symbol definitions (`symbols.jsonl`), not symbol files.

## Options

1. Settings: a typed record `project settings` in `project.json` (norm, sheet limit, options, hidden items), read from and
   written to the EWF header by the adapter; the numbering kind stays the path rule. Symbols: the import reads the
   definitions of the project and writes them as a `.kloxysym` package.
2. Settings: the dialog shows only what a kloxy project has (path rule, pattern, tag profile) and the EWF header values
   stay untouched in the twin's loss list. Symbols: the import takes the definitions of the project only.
3. Both stay EWF only until the EWF session is gone, then they are dropped.

## Recommendation

Option 1 for the settings (the header values are real project data that must survive the switch and be editable), option
2 for the symbols (the typed definitions are the only source on kloxy).

## Consequences

Until decided, a twin shows the settings dialog empty and refuses to change it, and the import from the project finds
no symbols.

## Decision

Settings: the project settings go into the settings registry (the project layer of the registry owns the record; the adapter
maps the EWF header to and from it). The dialog is not part of the switch. Symbols: option 2, the import takes the
definitions of the project only.
