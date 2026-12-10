---
title: Lists, tables and forms are views of the model and write only through its operations
status: accepted
---

## Context

Lists become definitions the company changes, and every list can be edited like a spreadsheet. A spreadsheet invites
data that lives only in a cell. Then the list and the sheet disagree, and nothing tells which one is right. Data
consistency must never break, however much is configurable.

## Decision

- A list holds no data of its own. It is a query on the model (source, filter, group, sort, columns); a cell is one
  attribute of one object, a derived value or a computed value.
- Writing a cell is the same operation as changing the object on the sheet: one transaction, checked by
  `kxsdk::rules::check`, one undo step shared with the sheet. A rejected step changes nothing.
- Derived values (tag from sheet and path, cross references, targets, counts) are read-only in every table; they
  change only through their source, and the table leads to it.
- A free column is an attribute defined on the object kind, so it travels with the object.
- Forms and title blocks hold field keys, not copied text; settings that touch existing data apply as a proposal.
- A definition (list, form, profile) that names an unknown field or setting is flagged, never silently cut.

## Consequences

- The field catalog says per field whether it is writable and which operation writes it; lists, forms, filters
  and the SDK use only the catalog.
- Some cells a planner expects to type into stay read-only; the grid shows why and where to change them.
- Adding or deleting rows is possible only where the object can exist without a drawing.
