---
title: Sheet operations on both stores
status: accepted
---

## Context

Builders and "Neues Projekt" need to add, copy and delete sheets and set their head data (title, plant, place,
revision index) on an EWF and a kloxy project alike. Today only the EWF session can, through its own page functions.
Every operation of the model (`kxmodel::edit::Edit`) names the sheet it changes; adding a sheet has none yet.

A new sheet gets its form (frame, title block, data fields) from a form file. EWF then fills the data fields of every
sheet from the book: number, previous, next and last sheet, title, plant, place, index, created date and the project
texts. Adding or deleting a sheet changes fields on other sheets too. The kloxy format stores the field texts as they
are, but not the facts they come from (sheet title, index, created date, project texts).

## Decision

- A second kind of operation for the book, `kxmodel::edit::SheetEdit` (add with a form, copy, delete, set head data),
  and an interface `Book` next to `Store` that lists the sheets (id, number, title) and applies a `SheetEdit`. Both
  stores implement it; undo covers it on both. More `Edit` variants were rejected: `Edit::sheet()` and every store's
  dispatch assume an existing sheet.
- A form is a definition like a symbol: `Form { name, body }` with an EWF body, read by the layer that knows the
  format and handed to the kloxy store as the symbol reader is.
- The text of a form field is a domain rule on the model: one function in `kxmodel` gives it from the facts of the
  book; both stores fill the fields with it after a change of the book. The EWF bytes stay as they are.
- The kloxy format keeps the facts: title, index and created date in the sheet head, the project texts in
  `project.json`, all optional so older files read and keep their bytes. The converter takes them from EWF.

Agreed with the owner of the kloxy format.

## Consequences

- Builders and the AI add sheets through `Book`, the same on both stores.
- Undo of the kloxy store covers the list of sheets and the project texts.
- Projects written before read with the facts estimated from the field texts.
