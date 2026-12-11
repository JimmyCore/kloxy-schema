---
title: Company attributes live in the company folder and every project follows them without losing values
status: accepted
---

## Context

A company wants its own fields on the project and on its objects (`Garantie bis` on plants, `Wartungsvertrag` on the
project) in every project, the same everywhere, and usable in lists. A value belongs to one project. Definitions change
over time, and a project may have been started with older ones.

## Decision

The company keeps its attribute definitions as `merkmale.json` in the company folder (key, label, what it is set on,
type, required). Each project holds a copy in its project file, matched by object kind and key. When a project opens
and whenever the company changes a definition, the project follows: a new definition is added and a changed label,
type or flag is taken. A type the project's values do not fit is not taken and the message names the attribute. A
definition the company removes stays in the projects that have it, with their values. Following is no undo step: the
company folder is the source, as with the address book.

Values are typed as the user reads them (Swiss dates and amounts, `ja`/`nein`, the name of a referenced object) and
set one undo step at a time with the project file. Lists read them as `attr.<key>`.

## Consequences

- A project shows the attributes of the company folder it was last opened with; a project moved to another company
  keeps its own and gains the new company's.
- Renaming a key is a new attribute; the old one stays in projects with its values.
