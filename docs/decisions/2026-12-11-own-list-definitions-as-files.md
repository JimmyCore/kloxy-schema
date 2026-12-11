---
title: Own list definitions are files in the company and the project folder
status: accepted
---

## Context

Companies and projects make their own lists and change the shipped ones. The definitions need a place that travels
with the company standard and with the project, can be versioned as text and copied between offices.

## Decision

A definition is one JSON file per list: `<company folder>/listen/<id>.json` for the company,
`<folder of the schematic>/listen/<id>.json` for the project. The file name is the id. The project sees the shipped
lists, then the company's, then its own; a definition with the id of one before it replaces that one in its place.
A definition with a field the catalog does not know, or a file that cannot be read, is listed with its problems and
never left out. Removing a file brings back what it replaced.

Computed columns are a closed set of typed values: field, first, fields, join, count, count if, sum, if-then-else,
lookup table, fixed text and position. No free expressions.

## Consequences

- The list editor saves for the company or the project; shipped lists stay read-only and are replaced by saving one
  with the same id.
- Grid, CSV, Excel and the AI read a list by the definition the project sees. EWF list objects and table sheets keep
  the shipped definitions until list output reads definitions too.
