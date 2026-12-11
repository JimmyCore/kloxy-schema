---
title: Device types from documents are estimated drafts, confirmed in the editor
status: accepted
---

## Context

Device types can now come from manufacturer data: an article's terminal picture, supply and signal (often filled
from its ETIM features through the company's assignment), or a data sheet PDF the AI reads. Both can be wrong: ETIM
rarely lists terminals, an AI misreads a table. The wiring rules treat estimated values as warnings and firm values as
errors.

## Options

- **Take the values as data sheet values:** the checks would raise errors on values nobody looked at.
- **Drafts with estimated values:** the type is a draft, every connection estimated; the user confirms each one or
  all at once in the device type editor, and any correction there confirms the connection.
- **Ask the user per value before saving:** many questions for a long terminal list, and the editor shows them
  better.

## Recommendation

Drafts with estimated values. The AI tool `draft_device_type` creates new types only and never changes an existing
one; "Aus Artikel" in the editor makes an unsaved draft the user saves.

## Consequences

- `kxcatalog::type_from` turns an article into a draft type and confirms connections.
- The editor shows "geschätzt" per connection with a button to confirm, and "Alle bestätigen".
- Whether the AI reads a real data sheet correctly is measured only with a real model (benchmark), not in the tests.
