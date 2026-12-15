---
title: The company standard is versioned with a change log, and a project follows one version of it
status: accepted
---

## Context

The company folder holds the standard a firm works by: the values and locks of the company layer, the company profile,
forms, sheet templates, list definitions and the check pipeline. Until now a change replaced the old state. Nobody could
see what changed, when and by whom, a project silently read whatever the folder held on the day it was opened, and a
second company could be set up only by copying a folder by hand.

## Options

1. Version only the values and locks (`standard.json`); the files stay as they are.
2. Version everything the company holds, including symbols, catalog, SPS and macros.
3. Version the values, the locks and the files that define how a sheet looks and is checked; leave data that has its
   own versioning or is a library out.

## Decision

Option 3.

- **What belongs.** `standard.json` (values, locks), `kloxy-firma.json` (profile), `pipeline.json`, the logo named by the
  profile, and the folders `Formulare/`, `Vorlagen/` and `listen/`. Not part: symbol libraries, the article catalog,
  SPS and macro files (own stores, own rules), and `merkmale.json`, which projects already follow by their own rule
  (decision of 2026-12-11).
- **Version.** `Standard.version` counts every change of the company layer: a value, a lock, a change of the profile when
  a standard exists, an import. Each version appends a log entry with date, note, author and the typed changes (`value`,
  `lock`, `file`: key, old, new). The author is the user setting `paths.manager_name`; the AI neither imports a standard nor sets up a company.
  Files the program did not write (changed by hand) are noticed by their fingerprints (`Standard.files`, FNV-1a 64) the
  next time the standard is read and logged as one version; an older standard gets its baseline without a log entry.
- **Projects follow a version.** The project file keeps a pin under its own setting key `company.standard`: the values,
  locks and profile of the version it follows and the fingerprints of the files. `Cx::of(doc)` resolves the company layer
  from the pin, `Cx::live()` from the folder. A project without a pin reads the folder and says it follows no version
  until its owner holds one. The pin is part of the undo history of the project (`kxkxp` history tracks settings by key).
- **Updates.** When the folder is newer the project says so (`Firmenstandard 7 verfügbar (Projekt folgt 5)`) and shows
  the differences setting by setting and file by file, with the project's own values that override and the values the
  company fixed since. Taking the version over is one undo step (new pin, letter profile, tags through the effect
  machinery of the settings window); the person may also keep the old version, and is not asked again until a newer one
  appears.
- **Export and import.** One file (`.kxstd`): magic, a typed manifest (format, version, company, standard version,
  author, date, files with size and hash, unknown fields refused), then the files compressed. An import is checked
  completely before anything is written (format, paths on a whitelist, sizes, hashes, a readable standard), is refused
  with a German message when it is broken or foreign, never deletes company files, and becomes a new version with the
  note "importiert aus <company>, Version <v> vom <date>". Only a person who maintains the standard imports.
- **Assistant.** Few questions (name, address, optional logo, who maintains it, table of letters, conductor colours
  Switzerland or EN 60204-1, paper) make a company folder with forms for the paper, the three sheet templates, list
  definitions, the pipeline profile `iec-basis` and a first version of the standard.

## Consequences

- Program level reads of the firm's settings that take no document (`STANDARD_SYMBOL_ROLES`, `SHEETS_FORM`, the rail
  sets, text styles, label templates, channel codes, principle templates) still read the folder; a project follows
  them only where the code asks `value_in(doc)`. They move over one by one.
- The files themselves are logged, diffed and exported but not pinned: a project reads the form and templates of the
  folder as they are now.
- A project does not take a pin when it is created or opened, so opening never marks it as changed.
- The language of a company (de-CH) is not a setting; the assistant does not ask for it.
