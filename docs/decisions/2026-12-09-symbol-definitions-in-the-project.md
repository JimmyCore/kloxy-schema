---
title: The project keeps the definitions of the symbols it uses
status: accepted
---

## Context

Placing a device as an operation (`Edit::Place`) needs a symbol identity that every store understands. Symbols come
from libraries, from the company folder, or are built by the program (PLC cards, typicals, channel rows). EWF already
copies each used symbol definition into the sheet, so an EWF project reads without its libraries.

## Decision

- `Edit::Place` names its symbol as `Symbol::Named` (name, looked up in the libraries the store knows) or brings it
  along as `Symbol::Defined` (name, optional library, body in the format it was made in).
- Every project keeps the definitions of the symbols it uses, like EWF does. A project stays readable and printable
  without the libraries it came from.
- Callers that already hold a symbol file place it with its definition (`kxsdk::ops::place`); the body is the EWF
  symbol file until the kloxy format has its own symbol body.

## Consequences

Library changes do not change placed devices; updating a placed symbol from its library is an explicit step. Built
symbols need no library entry. The kloxy format stores symbol definitions next to the sheets.
